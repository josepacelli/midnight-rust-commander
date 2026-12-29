//! ZIP e RAR abertos como pastas, somente leitura (como no Midnight Commander).
//! Só o índice é carregado; o conteúdo sai um membro por vez, sem temporários.

use crate::fsutil::{self, Entry};
use crate::jobs::{FindJob, FindState};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// Limite do visualizador (F3/Enter).
pub const VIEW_MAX: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub struct Member {
    pub is_dir: bool,
    /// Link simbólico ou físico: aparece na lista, mas não é lido nem extraído.
    pub is_link: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub mode: u32,
    /// Posição no ZIP.
    index: usize,
    /// Nome gravado no RAR, usado para pedir o membro à ferramenta externa.
    raw: String,
}

#[derive(Debug)]
enum Backend {
    Zip,
    Unrar(PathBuf),
    SevenZip(PathBuf),
}

#[derive(Debug)]
pub struct Archive {
    pub file: PathBuf,
    /// Caminho interno normalizado ("pasta/arquivo") → membro.
    pub members: BTreeMap<String, Member>,
    backend: Backend,
    stamp: (u64, Option<SystemTime>),
}

/// Extensões navegáveis.
pub fn is_archive_name(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip") || e.eq_ignore_ascii_case("rar"))
}

/// Arquivo compactado que é o próprio caminho ou um dos seus ancestrais.
pub fn containing_file(path: &Path) -> Option<&Path> {
    path.ancestors().find(|a| is_archive_name(a) && a.is_file())
}

/// O caminho aponta para dentro de um arquivo compactado (não pode ser destino).
pub fn is_inside(path: &Path) -> bool {
    path.ancestors().skip(1).any(|a| is_archive_name(a) && a.is_file())
}

fn stamp(file: &Path) -> (u64, Option<SystemTime>) {
    std::fs::metadata(file).map(|m| (m.len(), m.modified().ok())).unwrap_or_default()
}

/// Recusa caminhos absolutos, travessia e nomes que o sistema não representa com segurança.
pub fn safe_name(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    if name.starts_with('/') || name.chars().any(|c| c.is_control()) {
        return None;
    }
    let mut parts = vec![];
    for part in name.split('/') {
        match part {
            "" | "." => continue,
            ".." => return None,
            _ => {}
        }
        if cfg!(windows) {
            let stem = part.split('.').next().unwrap_or_default().to_ascii_uppercase();
            let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
            if device || part.contains([':', '*', '?', '"', '<', '>', '|']) || part.ends_with(['.', ' ']) {
                return None;
            }
        }
        parts.push(part);
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

impl Archive {
    pub fn open(file: &Path) -> Result<Archive, String> {
        let stamp = stamp(file);
        let is_rar = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("rar"));
        let (backend, raw) = if is_rar { list_rar(file)? } else { (Backend::Zip, list_zip(file)?) };
        let mut members: BTreeMap<String, Member> = BTreeMap::new();
        for (name, member) in raw {
            let Some(name) = safe_name(&name) else { continue };
            // pastas que só existem implícitas no nome dos arquivos
            for (i, _) in name.match_indices('/') {
                let dir = members.entry(name[..i].to_string()).or_default();
                dir.is_dir = true;
                dir.is_link = false;
            }
            match members.get_mut(&name) {
                Some(old) if old.is_dir => old.modified = member.modified.filter(|_| member.is_dir).or(old.modified),
                _ => {
                    members.insert(name, member);
                }
            }
        }
        Ok(Archive { file: file.to_path_buf(), members, backend, stamp })
    }

    /// O arquivo mudou no disco desde a leitura do índice?
    pub fn is_stale(&self) -> bool {
        stamp(&self.file) != self.stamp
    }

    /// Caminho interno de um caminho virtual ("" é a raiz).
    pub fn inner(&self, path: &Path) -> Option<String> {
        let rest = path.strip_prefix(&self.file).ok()?;
        let parts: Vec<_> = rest.components().filter(|c| matches!(c, Component::Normal(_))).collect();
        Some(parts.iter().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))
    }

    pub fn is_dir(&self, inner: &str) -> bool {
        inner.is_empty() || self.members.get(inner).is_some_and(|m| m.is_dir)
    }

    pub fn virtual_path(&self, inner: &str) -> PathBuf {
        let mut p = self.file.clone();
        p.extend(inner.split('/').filter(|s| !s.is_empty()));
        p
    }

    /// Itens de uma pasta interna.
    pub fn list(&self, dir: &str) -> Vec<Entry> {
        let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        self.members
            .range(prefix.clone()..)
            .take_while(|(k, _)| k.starts_with(&prefix))
            .filter(|(k, _)| !k[prefix.len()..].contains('/'))
            .map(|(k, m)| Entry {
                name: k[prefix.len()..].to_string(),
                path: self.virtual_path(k),
                is_dir: m.is_dir,
                is_link: m.is_link,
                link_target: None,
                is_exec: !m.is_dir && m.mode & 0o111 != 0,
                size: if m.is_dir { 0 } else { m.size },
                modified: m.modified,
                mode: m.mode,
                is_parent: false,
                hidden: false,
                dir_size: None,
            })
            .collect()
    }

    /// Busca por nome no índice, a partir de `start`.
    pub fn find(&self, start: &Path, pattern: &str, case: bool, hidden: bool) -> FindJob {
        let base = self.inner(start).unwrap_or_default();
        let prefix = if base.is_empty() { String::new() } else { format!("{base}/") };
        let mut state = FindState { finished: true, ..Default::default() };
        for name in self.members.keys().filter_map(|k| k.strip_prefix(&prefix)) {
            if !hidden && name.split('/').any(|p| p.starts_with('.')) {
                continue;
            }
            state.scanned += 1;
            if fsutil::glob_match(pattern, name.rsplit('/').next().unwrap_or(name), case) {
                state.results.push(self.virtual_path(&format!("{prefix}{name}")));
            }
        }
        FindJob { state: Arc::new(Mutex::new(state)), cancel: Arc::new(AtomicBool::new(false)) }
    }

    /// Entrega o conteúdo de um membro a `f`. Se `f` ler até o fim, erros da
    /// ferramenta externa (senha, CRC) são devolvidos.
    pub fn with_reader<T>(&self, inner: &str, f: impl FnOnce(&mut dyn Read) -> Result<T, String>) -> Result<T, String> {
        let m = self.members.get(inner).ok_or("Item não encontrado no arquivo compactado")?;
        if m.is_dir || m.is_link {
            return Err("Pastas e links não podem ser lidos".into());
        }
        let mut cmd = match &self.backend {
            Backend::Zip => {
                let file = std::fs::File::open(&self.file).map_err(|e| e.to_string())?;
                let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
                let mut entry = zip.by_index(m.index).map_err(|e| e.to_string())?;
                return f(&mut entry);
            }
            Backend::Unrar(bin) => {
                // o unrar trata * e ? como máscara e poderia juntar vários membros
                if m.raw.contains(['*', '?']) {
                    return Err("Nomes com * ou ? dentro de RAR não são suportados".into());
                }
                let mut c = tool(bin);
                c.args(["p", "-inul", "-p-", "-cfg-", "-@", "--"]);
                c
            }
            Backend::SevenZip(bin) => {
                let mut c = tool(bin);
                c.args(["x", "-so", "-bd", "-p-", "-spd", "--"]);
                c
            }
        };
        cmd.arg(&self.file).arg(&m.raw).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|e| format!("Falha ao executar o extrator de RAR: {e}"))?;
        let mut out = child.stdout.take().ok_or("Sem saída do extrator de RAR")?;
        let result = f(&mut out);
        if result.is_ok() && matches!(out.read(&mut [0]), Ok(0)) {
            let status = child.wait().map_err(|e| e.to_string())?;
            if !status.success() {
                return Err(format!("O extrator de RAR falhou (arquivo protegido por senha ou corrompido?): {status}"));
            }
        } else {
            let _ = child.kill();
            let _ = child.wait();
        }
        result
    }

    /// Começo do membro, para o visualizador.
    pub fn read_head(&self, inner: &str, max: u64) -> Result<Vec<u8>, String> {
        self.with_reader(inner, |r| {
            let mut data = Vec::new();
            r.take(max).read_to_end(&mut data).map_err(|e| e.to_string())?;
            Ok(data)
        })
    }
}

fn list_zip(path: &Path) -> Result<Vec<(String, Member)>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("ZIP inválido: {e}"))?;
    let mut out = Vec::with_capacity(zip.len());
    for index in 0..zip.len() {
        let e = zip.by_index_raw(index).map_err(|e| e.to_string())?;
        let name = e.name().map_err(|e| e.to_string())?.into_owned();
        let modified = e.last_modified().and_then(|d| {
            local_time(&format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", d.year(), d.month(), d.day(), d.hour(), d.minute(), d.second()))
        });
        let member = Member {
            is_dir: e.is_dir(),
            is_link: e.is_symlink(),
            size: e.size(),
            modified,
            mode: e.unix_mode().unwrap_or(0) & 0o7777,
            index,
            raw: String::new(),
        };
        out.push((name, member));
    }
    Ok(out)
}

fn local_time(s: &str) -> Option<SystemTime> {
    let t = chrono::NaiveDateTime::parse_from_str(s.get(..19)?, "%Y-%m-%d %H:%M:%S").ok()?;
    t.and_local_timezone(chrono::Local).earliest().map(SystemTime::from)
}

fn tool(bin: &Path) -> std::process::Command {
    #[allow(unused_mut)]
    let mut c = fsutil::command(&bin.to_string_lossy());
    // apps abertos pela interface gráfica podem não ter locale; sem ele os acentos se perdem
    #[cfg(unix)]
    c.env("LC_ALL", if cfg!(target_os = "macos") { "en_US.UTF-8" } else { "C.UTF-8" });
    c
}

/// Procura no PATH e nas pastas usuais (apps gráficos costumam ter um PATH curto).
fn find_tool(name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let extra: &[&str] = if cfg!(windows) {
        &["C:\\Program Files\\7-Zip", "C:\\Program Files\\WinRAR"]
    } else {
        &["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"]
    };
    dirs.extend(extra.iter().map(PathBuf::from));
    dirs.into_iter().filter(|d| d.is_absolute()).map(|d| d.join(&file)).find(|p| p.is_file())
}

fn list_rar(file: &Path) -> Result<(Backend, Vec<(String, Member)>), String> {
    let mut errors = vec![];
    let tools = ["unrar", "7zz", "7z"].into_iter().filter_map(|name| find_tool(name).map(|bin| (name, bin)));
    #[cfg(any(target_os = "macos", windows))]
    let tools = std::env::current_exe().ok().and_then(|exe| {
        let bin = exe.parent()?.join(if cfg!(windows) { "7z.exe" } else { "7zz" });
        bin.is_file().then_some(("7z", bin))
    }).into_iter().chain(tools);
    for (name, bin) in tools {
        let mut cmd = tool(&bin);
        if name == "unrar" {
            cmd.args(["lt", "-p-", "-c-", "-cfg-", "-scfr", "-@", "--"]);
        } else {
            cmd.args(["l", "-slt", "-p-", "-sccUTF-8", "--"]);
        }
        let out = cmd.arg(file).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            errors.push(format!("{name}: {}", out.status));
            continue;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        return Ok(if name == "unrar" {
            (Backend::Unrar(bin), parse_unrar(&text))
        } else {
            (Backend::SevenZip(bin), parse_7z(&text))
        });
    }
    if errors.is_empty() {
        Err("Para abrir RAR, instale o unrar ou o 7-Zip (7z/7zz). No macOS: brew install --cask rar".into())
    } else {
        Err(format!("Não foi possível listar o RAR (senha, arquivo corrompido ou formato sem suporte). {}", errors.join("; ")))
    }
}

/// Saída de `unrar lt`: blocos "Chave: valor" iniciados por "Name:".
pub fn parse_unrar(text: &str) -> Vec<(String, Member)> {
    let mut out: Vec<(String, Member)> = vec![];
    for line in text.lines() {
        let line = line.trim_start();
        if let Some(name) = line.strip_prefix("Name: ") {
            out.push((name.to_string(), Member { raw: name.to_string(), ..Default::default() }));
            continue;
        }
        let Some((_, m)) = out.last_mut() else { continue };
        let Some((key, value)) = line.split_once(": ") else { continue };
        match key {
            "Type" => {
                m.is_dir = value == "Directory";
                m.is_link = !matches!(value, "File" | "Directory");
            }
            "Size" => m.size = value.trim().parse().unwrap_or(0),
            "mtime" => m.modified = local_time(value),
            _ => {}
        }
    }
    out
}

/// Saída de `7z l -slt`: blocos "Chave = valor" depois da linha de traços.
pub fn parse_7z(text: &str) -> Vec<(String, Member)> {
    let mut out: Vec<(String, Member)> = vec![];
    for line in text.lines().skip_while(|l| !l.starts_with("----------")) {
        if let Some(name) = line.strip_prefix("Path = ") {
            out.push((name.to_string(), Member { raw: name.to_string(), ..Default::default() }));
            continue;
        }
        let Some((_, m)) = out.last_mut() else { continue };
        let Some((key, value)) = line.split_once(" = ") else { continue };
        match key {
            "Folder" => m.is_dir |= value == "+",
            "Attributes" => {
                m.is_dir |= value.starts_with('D');
                m.is_link |= value.contains(" l");
            }
            "Symbolic Link" | "Hard Link" => m.is_link |= !value.is_empty(),
            "Size" => m.size = value.parse().unwrap_or(0),
            "Modified" => m.modified = local_time(value),
            _ => {}
        }
    }
    out
}
