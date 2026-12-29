//! Estado de um painel de arquivos: pasta, lista, cursor, marcação, ordenação.

use crate::archive::{self, Archive};
use crate::fsutil::{self, Entry};
use crate::ssh::{self, SshSession};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum SortBy {
    Name,
    Ext,
    Size,
    Modified,
    Unsorted,
}

impl SortBy {
    pub fn label(self) -> &'static str {
        match self {
            SortBy::Name => "Nome",
            SortBy::Ext => "Extensão",
            SortBy::Size => "Tamanho",
            SortBy::Modified => "Data de modificação",
            SortBy::Unsorted => "Sem ordem",
        }
    }
    pub const ALL: [SortBy; 5] = [SortBy::Name, SortBy::Ext, SortBy::Size, SortBy::Modified, SortBy::Unsorted];
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum ListMode {
    Full,
    Brief,
    Long,
    Info,
    QuickView,
}

impl ListMode {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            ListMode::Full => "Lista completa",
            ListMode::Brief => "Lista resumida",
            ListMode::Long => "Lista longa (permissões)",
            ListMode::Info => "Informações",
            ListMode::QuickView => "Visualização rápida",
        }
    }
}

pub struct Panel {
    pub path: PathBuf,
    pub entries: Vec<Entry>,
    pub cursor: usize,
    pub top: usize,
    pub marked: HashSet<String>,
    pub sort: SortBy,
    pub reverse: bool,
    pub show_hidden: bool,
    pub filter: String,
    pub mode: ListMode,
    pub error: Option<String>,
    pub history: Vec<PathBuf>,
    pub hist_pos: usize,
    pub quick_search: Option<String>,
    pub space: Option<(u64, u64)>,
    pub ssh: Option<Arc<SshSession>>,
    pub local_fallback: PathBuf,
    /// ZIP/RAR aberto como pasta; `path` fica sendo "arquivo.zip/subpasta".
    pub archive: Option<Arc<Archive>>,
}

impl Panel {
    pub fn new(path: PathBuf) -> Panel {
        let mut p = Panel {
            path: path.clone(),
            entries: vec![],
            cursor: 0,
            top: 0,
            marked: HashSet::new(),
            sort: SortBy::Name,
            reverse: false,
            show_hidden: false,
            filter: String::new(),
            mode: ListMode::Full,
            error: None,
            history: vec![path.clone()],
            hist_pos: 0,
            quick_search: None,
            space: None,
            ssh: None,
            local_fallback: path,
            archive: None,
        };
        p.reload();
        p
    }

    pub fn is_remote(&self) -> bool {
        self.ssh.is_some()
    }

    /// Pasta real do disco (a do arquivo compactado, quando dentro de um).
    pub fn real_dir(&self) -> PathBuf {
        match &self.archive {
            Some(a) => a.file.parent().map(Path::to_path_buf).unwrap_or_else(|| a.file.clone()),
            None => self.path.clone(),
        }
    }

    pub fn display_path(&self) -> String {
        if let Some(s) = &self.ssh {
            s.header_path(&self.path)
        } else {
            self.path.to_string_lossy().to_string()
        }
    }

    pub fn activate_ssh(&mut self, sess: Arc<SshSession>, canon: String, raw_entries: Vec<Entry>, space: Option<(u64, u64)>) {
        if self.ssh.is_none() {
            self.local_fallback = self.real_dir();
        }
        self.archive = None;
        self.ssh = Some(sess);
        let p = PathBuf::from(&canon);
        self.path = p.clone();
        self.marked.clear();
        self.top = 0;
        self.quick_search = None;
        self.error = None;
        self.space = space;
        self.apply_loaded_list(raw_entries, None);
        self.history = vec![p];
        self.hist_pos = 0;
    }

    pub fn disconnect_ssh(&mut self) {
        if self.ssh.take().is_some() {
            let local = self.local_fallback.clone();
            self.marked.clear();
            self.top = 0;
            self.quick_search = None;
            self.error = None;
            self.path = local.clone();
            self.history = vec![local];
            self.hist_pos = 0;
            self.reload();
        }
    }

    pub fn reload(&mut self) {
        let keep = self.current().map(|e| e.name.clone());
        self.load(keep.as_deref());
    }

    fn load(&mut self, select: Option<&str>) {
        if let Some(sess) = self.ssh.clone() {
            let target = ssh::to_posix_str(&self.path);
            match sess.list_dir(&target) {
                Ok((canon, list, space)) => {
                    self.error = None;
                    self.path = PathBuf::from(canon);
                    self.space = space;
                    self.apply_loaded_list(list, select);
                }
                Err(e) => {
                    self.error = Some(e);
                    self.entries.clear();
                    if self.path != Path::new("/") {
                        self.entries.push(Entry::parent(&self.path));
                    }
                    self.cursor = 0;
                }
            }
            return;
        }
        if let Some(mut arc) = self.archive.clone() {
            if arc.is_stale() {
                match Archive::open(&arc.file) {
                    Ok(new) => arc = Arc::new(new),
                    Err(e) => {
                        // o arquivo sumiu ou deixou de ser válido: volta para a pasta real
                        self.path = self.real_dir();
                        self.archive = None;
                        self.marked.clear();
                        self.load(None);
                        self.error = Some(e);
                        return;
                    }
                }
                self.archive = Some(arc.clone());
            }
            let mut inner = arc.inner(&self.path).unwrap_or_default();
            if !arc.is_dir(&inner) {
                inner.clear();
                self.path = arc.file.clone();
            }
            self.error = None;
            self.space = fsutil::disk_space(&self.real_dir());
            self.apply_loaded_list(arc.list(&inner), select);
            return;
        }
        let list = match fsutil::read_dir(&self.path) {
            Ok(l) => {
                self.error = None;
                l
            }
            Err(e) => {
                self.error = Some(e.to_string());
                vec![]
            }
        };
        self.space = fsutil::disk_space(&self.path);
        self.apply_loaded_list(list, select);
    }

    fn apply_loaded_list(&mut self, mut list: Vec<Entry>, select: Option<&str>) {
        if !self.show_hidden {
            list.retain(|e| !e.is_hidden());
        }
        if !self.filter.trim().is_empty() {
            let f = self.filter.clone();
            list.retain(|e| e.is_dir || fsutil::glob_match(&f, &e.name, false));
        }
        let old_sizes: std::collections::HashMap<String, u64> = self
            .entries
            .iter()
            .filter_map(|e| e.dir_size.map(|s| (e.name.clone(), s)))
            .collect();
        for e in list.iter_mut() {
            if let Some(s) = old_sizes.get(&e.name) {
                e.dir_size = Some(*s);
            }
        }
        self.sort_list(&mut list);
        let has_parent = if self.ssh.is_some() {
            ssh::to_posix_str(&self.path) != "/"
        } else {
            self.path.parent().is_some()
        };
        if has_parent {
            let mut par = Entry::parent(&self.path);
            if self.ssh.is_some() {
                let s = ssh::to_posix_str(&self.path);
                let up = match s.trim_end_matches('/').rfind('/') {
                    Some(0) | None => "/".to_string(),
                    Some(i) => s[..i].to_string(),
                };
                par.path = PathBuf::from(up);
                par.modified = None;
            }
            list.insert(0, par);
        }
        let names: HashSet<String> = list.iter().map(|e| e.name.clone()).collect();
        self.marked.retain(|m| names.contains(m));
        self.entries = list;
        self.cursor = select
            .and_then(|n| self.entries.iter().position(|e| e.name == n))
            .unwrap_or(0)
            .min(self.entries.len().saturating_sub(1));
    }

    fn sort_list(&self, list: &mut [Entry]) {
        let sort = self.sort;
        let rev = self.reverse;
        list.sort_by(|a, b| {
            // pastas sempre primeiro
            let d = b.is_dir.cmp(&a.is_dir);
            if d != std::cmp::Ordering::Equal {
                return d;
            }
            let o = match sort {
                SortBy::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortBy::Ext => a.ext().cmp(&b.ext()).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                SortBy::Size => {
                    let sa = a.dir_size.unwrap_or(a.size);
                    let sb = b.dir_size.unwrap_or(b.size);
                    sb.cmp(&sa).then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                }
                SortBy::Modified => b.modified.cmp(&a.modified).then(a.name.cmp(&b.name)),
                SortBy::Unsorted => std::cmp::Ordering::Equal,
            };
            if rev { o.reverse() } else { o }
        });
    }

    pub fn resort(&mut self) {
        let keep = self.current().map(|e| e.name.clone());
        let has_parent = self.entries.first().map(|e| e.is_parent).unwrap_or(false);
        let mut list: Vec<Entry> = self.entries.iter().filter(|e| !e.is_parent).cloned().collect();
        self.sort_list(&mut list);
        if has_parent {
            list.insert(0, self.entries[0].clone());
        }
        self.entries = list;
        if let Some(k) = keep {
            self.select_name(&k);
        }
    }

    pub fn current(&self) -> Option<&Entry> {
        self.entries.get(self.cursor)
    }

    pub fn select_name(&mut self, name: &str) {
        if let Some(i) = self.entries.iter().position(|e| e.name == name) {
            self.cursor = i;
        }
    }

    pub fn chdir(&mut self, path: PathBuf) -> bool {
        if let Some(sess) = self.ssh.clone() {
            let raw = path.to_string_lossy().replace('\\', "/");
            let target = if raw.starts_with('/') || raw == "~" || raw.starts_with("~/") {
                raw
            } else {
                ssh::join_remote(&ssh::to_posix_str(&self.path), &raw)
            };
            match sess.list_dir(&target) {
                Ok((canon, list, space)) => {
                    let new_path = PathBuf::from(&canon);
                    let came_from = self.path.file_name().map(|n| n.to_string_lossy().to_string());
                    let going_up = self.path.starts_with(&new_path) && new_path != self.path;
                    self.path = new_path.clone();
                    self.marked.clear();
                    self.top = 0;
                    self.quick_search = None;
                    self.error = None;
                    self.space = space;
                    self.apply_loaded_list(list, if going_up { came_from.as_deref() } else { None });
                    self.history.truncate(self.hist_pos + 1);
                    if self.history.last() != Some(&new_path) {
                        self.history.push(new_path);
                    }
                    if self.history.len() > 60 {
                        self.history.remove(0);
                    }
                    self.hist_pos = self.history.len() - 1;
                    return true;
                }
                Err(e) => {
                    self.error = Some(e);
                    return false;
                }
            }
        }
        // "D:" sozinho significa a raiz da unidade, não a pasta atual dela
        let s = path.to_string_lossy();
        let path = if cfg!(windows) && s.len() == 2 && s.ends_with(':') { PathBuf::from(format!("{s}\\")) } else { path };
        let path = if path.is_absolute() { path } else { self.path.join(path) };
        let path = normalize(&path);
        let archive = if path.is_dir() {
            if let Err(e) = std::fs::read_dir(&path) {
                self.error = Some(format!("Sem acesso a {}: {}", path.display(), e));
                return false;
            }
            None
        } else {
            match self.open_archive(&path) {
                Ok(a) => Some(a),
                Err(e) => {
                    self.error = Some(e);
                    return false;
                }
            }
        };
        let came_from = self.path.file_name().map(|n| n.to_string_lossy().to_string());
        let going_up = self.path.starts_with(&path) && path != self.path;
        self.path = path.clone();
        self.archive = archive;
        self.marked.clear();
        self.top = 0;
        self.quick_search = None;
        self.entries.clear();
        self.load(if going_up { came_from.as_deref() } else { None });
        // histórico
        self.history.truncate(self.hist_pos + 1);
        if self.history.last() != Some(&path) {
            self.history.push(path);
        }
        if self.history.len() > 60 {
            self.history.remove(0);
        }
        self.hist_pos = self.history.len() - 1;
        true
    }

    fn open_archive(&self, path: &Path) -> Result<Arc<Archive>, String> {
        let not_dir = || format!("Não é uma pasta: {}", path.display());
        let file = archive::containing_file(path).ok_or_else(not_dir)?;
        let arc = match &self.archive {
            Some(a) if a.file == file && !a.is_stale() => a.clone(),
            _ => Arc::new(Archive::open(file).map_err(|e| format!("{}: {e}", file.display()))?),
        };
        if arc.inner(path).is_some_and(|i| arc.is_dir(&i)) { Ok(arc) } else { Err(not_dir()) }
    }

    pub fn go_parent(&mut self) {
        if let Some(p) = self.path.parent() {
            let p = p.to_path_buf();
            self.chdir(p);
        }
    }

    pub fn history_back(&mut self) {
        if self.hist_pos > 0 {
            self.hist_pos -= 1;
            let p = self.history[self.hist_pos].clone();
            let pos = self.hist_pos;
            let hist = self.history.clone();
            self.chdir(p);
            self.history = hist;
            self.hist_pos = pos;
        }
    }

    pub fn history_forward(&mut self) {
        if self.hist_pos + 1 < self.history.len() {
            self.hist_pos += 1;
            let p = self.history[self.hist_pos].clone();
            let pos = self.hist_pos;
            let hist = self.history.clone();
            self.chdir(p);
            self.history = hist;
            self.hist_pos = pos;
        }
    }

    pub fn move_cursor(&mut self, delta: isize) {
        if self.entries.is_empty() {
            return;
        }
        let n = self.entries.len() as isize;
        let c = (self.cursor as isize + delta).clamp(0, n - 1);
        self.cursor = c as usize;
    }

    pub fn toggle_mark_current(&mut self) {
        if let Some(e) = self.current() {
            if e.is_parent {
                return;
            }
            let n = e.name.clone();
            if !self.marked.remove(&n) {
                self.marked.insert(n);
            }
        }
    }

    /// Seleciona/desmarca o arquivo ou pasta sob o cursor e avança uma linha.
    /// Se o cursor estiver em "..", posiciona primeiro no primeiro item da pasta.
    pub fn insert_mark_step(&mut self) {
        if self.entries.first().map(|e| e.is_parent).unwrap_or(false)
            && self.cursor == 0
            && self.entries.len() > 1
        {
            self.cursor = 1;
        }
        self.toggle_mark_current();
        self.move_cursor(1);
    }

    pub fn mark_pattern(&mut self, pattern: &str, mark: bool, include_dirs: bool) {
        for e in &self.entries {
            if e.is_parent || (e.is_dir && !include_dirs) {
                continue;
            }
            if fsutil::glob_match(pattern, &e.name, false) {
                if mark {
                    self.marked.insert(e.name.clone());
                } else {
                    self.marked.remove(&e.name);
                }
            }
        }
    }

    pub fn invert_marks(&mut self) {
        for e in &self.entries {
            if e.is_parent {
                continue;
            }
            if !self.marked.remove(&e.name) {
                self.marked.insert(e.name.clone());
            }
        }
    }

    /// Marca tudo (arquivos e pastas).
    pub fn mark_all(&mut self) {
        for e in &self.entries {
            if !e.is_parent {
                self.marked.insert(e.name.clone());
            }
        }
    }

    /// Marca (ou desmarca) o intervalo entre dois índices, inclusive.
    pub fn mark_range(&mut self, a: usize, b: usize, mark: bool) {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        for i in lo..=hi.min(self.entries.len().saturating_sub(1)) {
            let e = &self.entries[i];
            if e.is_parent {
                continue;
            }
            if mark {
                self.marked.insert(e.name.clone());
            } else {
                self.marked.remove(&e.name);
            }
        }
    }

    /// Itens selecionados; se nada marcado, o item sob o cursor.
    pub fn selection(&self) -> Vec<Entry> {
        if !self.marked.is_empty() {
            self.entries.iter().filter(|e| self.marked.contains(&e.name)).cloned().collect()
        } else {
            match self.current() {
                Some(e) if !e.is_parent => vec![e.clone()],
                _ => vec![],
            }
        }
    }

    pub fn marked_summary(&self) -> Option<(u64, usize)> {
        if self.marked.is_empty() {
            return None;
        }
        let mut total = 0;
        let mut n = 0;
        for e in &self.entries {
            if self.marked.contains(&e.name) {
                total += e.dir_size.unwrap_or(e.size);
                n += 1;
            }
        }
        Some((total, n))
    }

    pub fn quick_search_find(&mut self, from_next: bool) {
        let Some(q) = self.quick_search.clone() else { return };
        if q.is_empty() {
            return;
        }
        let ql = q.to_lowercase();
        let n = self.entries.len();
        let start = if from_next { self.cursor + 1 } else { self.cursor };
        for k in 0..n {
            let i = (start + k) % n;
            let name = self.entries[i].name.to_lowercase();
            let hit = if ql.contains('*') || ql.contains('?') {
                fsutil::glob_match(&format!("{ql}*"), &name, false)
            } else {
                name.starts_with(&ql)
            };
            if hit {
                self.cursor = i;
                return;
            }
        }
    }

    /// Garante que o cursor está visível dado o número de linhas.
    pub fn ensure_visible(&mut self, rows: usize) {
        let rows = rows.max(1);
        if self.cursor < self.top {
            self.top = self.cursor;
        }
        if self.cursor >= self.top + rows {
            self.top = self.cursor + 1 - rows;
        }
        let max_top = self.entries.len().saturating_sub(rows);
        if self.top > max_top {
            self.top = max_top;
        }
    }
}

pub fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() { p.to_path_buf() } else { out }
}
