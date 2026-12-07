//! Visualizador de arquivos (F3): modo texto com quebra de linha opcional e
//! modo hexadecimal, com busca.

use std::path::PathBuf;

const MAX_BYTES: usize = 32 * 1024 * 1024;

pub struct Viewer {
    pub path: PathBuf,
    pub data: Vec<u8>,
    pub file_size: u64,
    pub truncated: bool,
    pub hex: bool,
    pub wrap: bool,
    pub lines: Vec<String>,
    pub top: usize,
    pub left: usize,
    pub search: String,
    pub search_open: bool,
    pub search_focus: bool,
    pub match_line: Option<usize>,
    pub match_byte: Option<usize>,
    pub message: Option<String>,
    pub goto_open: bool,
    pub goto_text: String,
    wrap_cache: Option<(usize, Vec<(usize, usize)>)>,
}

impl Viewer {
    pub fn open(path: PathBuf) -> Result<Viewer, String> {
        use std::io::Read;
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        let f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
        let mut data = Vec::new();
        f.take(MAX_BYTES as u64).read_to_end(&mut data).map_err(|e| e.to_string())?;
        let truncated = (meta.len() as usize) > data.len();
        Ok(Self::from_bytes(path, data, meta.len(), truncated))
    }

    pub fn from_bytes(path: PathBuf, data: Vec<u8>, file_size: u64, truncated: bool) -> Viewer {
        let sample = &data[..data.len().min(8192)];
        let binary = sample.contains(&0);
        let text = String::from_utf8_lossy(&data);
        let lines = text
            .split('\n')
            .map(|l| expand_tabs(l.strip_suffix('\r').unwrap_or(l)))
            .collect();
        Viewer {
            path,
            file_size,
            data,
            truncated,
            hex: binary,
            wrap: true,
            lines,
            top: 0,
            left: 0,
            search: String::new(),
            search_open: false,
            search_focus: false,
            match_line: None,
            match_byte: None,
            message: None,
            goto_open: false,
            goto_text: String::new(),
            wrap_cache: None,
        }
    }

    pub fn hex_rows(&self) -> usize {
        self.data.len().div_ceil(16).max(1)
    }

    /// Linhas exibidas no modo texto: (índice da linha, início em caracteres).
    pub fn display_lines(&mut self, cols: usize) -> &[(usize, usize)] {
        let cols = cols.max(10);
        let need = match &self.wrap_cache {
            Some((c, _)) => *c != cols,
            None => true,
        };
        if need {
            let mut v = Vec::with_capacity(self.lines.len());
            for (i, l) in self.lines.iter().enumerate() {
                let n = l.chars().count();
                if !self.wrap || n <= cols {
                    v.push((i, 0));
                } else {
                    let mut s = 0;
                    while s < n {
                        v.push((i, s));
                        s += cols;
                    }
                }
            }
            self.wrap_cache = Some((cols, v));
        }
        &self.wrap_cache.as_ref().unwrap().1
    }

    pub fn set_wrap(&mut self, wrap: bool) {
        self.wrap = wrap;
        self.wrap_cache = None;
        self.top = 0;
        self.left = 0;
    }

    pub fn total_rows(&mut self, cols: usize) -> usize {
        if self.hex { self.hex_rows() } else { self.display_lines(cols).len() }
    }

    /// Busca a próxima ocorrência; retorna true se achou.
    pub fn find_next(&mut self, cols: usize, rows: usize) -> bool {
        if self.search.is_empty() {
            return false;
        }
        if self.hex {
            let needle = parse_hex_or_text(&self.search);
            let start = self.match_byte.map(|b| b + 1).unwrap_or(self.top * 16);
            let found = find_bytes(&self.data[start.min(self.data.len())..], &needle).map(|i| i + start);
            if let Some(b) = found {
                self.match_byte = Some(b);
                let row = b / 16;
                if row < self.top || row >= self.top + rows {
                    self.top = row.saturating_sub(rows / 3);
                }
                self.message = None;
                return true;
            }
        } else {
            let needle = self.search.to_lowercase();
            let start = self.match_line.map(|l| l + 1).unwrap_or_else(|| {
                let top = self.top;
                let dl = self.display_lines(cols);
                dl.get(top).map(|d| d.0).unwrap_or(0)
            });
            let found = (start..self.lines.len()).find(|&i| self.lines[i].to_lowercase().contains(&needle));
            if let Some(li) = found {
                self.match_line = Some(li);
                let dl = self.display_lines(cols);
                let row = dl.iter().position(|d| d.0 == li).unwrap_or(0);
                if row < self.top || row >= self.top + rows {
                    self.top = row.saturating_sub(rows / 3);
                }
                // rolagem horizontal até o trecho achado
                if !self.wrap {
                    let col = self.lines[li].to_lowercase().find(&needle).unwrap_or(0);
                    let col = self.lines[li][..col.min(self.lines[li].len())].chars().count();
                    if col < self.left || col >= self.left + cols {
                        self.left = col.saturating_sub(10);
                    }
                }
                self.message = None;
                return true;
            }
        }
        self.message = Some(format!("\"{}\" não encontrado", self.search));
        self.match_line = None;
        self.match_byte = None;
        false
    }
}

fn expand_tabs(s: &str) -> String {
    if !s.contains('\t') && !s.chars().any(|c| c.is_control()) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 8);
    let mut col = 0;
    for c in s.chars() {
        if c == '\t' {
            let n = 8 - col % 8;
            out.extend(std::iter::repeat_n(' ', n));
            col += n;
        } else if c.is_control() {
            out.push('.');
            col += 1;
        } else {
            out.push(c);
            col += 1;
        }
    }
    out
}

fn parse_hex_or_text(s: &str) -> Vec<u8> {
    // "0x41 42 43" ou texto comum
    let t = s.trim();
    if let Some(rest) = t.strip_prefix("0x") {
        let clean: String = rest.chars().filter(|c| c.is_ascii_hexdigit()).collect();
        let mut out = vec![];
        let b = clean.as_bytes();
        let mut i = 0;
        while i + 1 < b.len() {
            if let Ok(v) = u8::from_str_radix(&clean[i..i + 2], 16) {
                out.push(v);
            }
            i += 2;
        }
        if !out.is_empty() {
            return out;
        }
    }
    s.as_bytes().to_vec()
}

fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w.eq_ignore_ascii_case(needle))
}

pub fn hex_line(data: &[u8], row: usize) -> String {
    let start = row * 16;
    let end = (start + 16).min(data.len());
    let mut s = format!("{:08X}  ", start);
    for i in start..start + 16 {
        if i < end {
            s.push_str(&format!("{:02X} ", data[i]));
        } else {
            s.push_str("   ");
        }
        if i == start + 7 {
            s.push(' ');
        }
    }
    s.push(' ');
    for &b in data.iter().take(end).skip(start) {
        s.push(if (0x20..0x7f).contains(&b) { b as char } else { '.' });
    }
    s
}
