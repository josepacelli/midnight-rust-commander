//! Arquivos compactados abertos como pastas, somente leitura.
//! O painel guarda o índice. A leitura do conteúdo é feita por fluxo.
mod codecs;

use crate::fsutil::{self, Entry};
use crate::jobs::{FindJob, FindState};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// Limite do visualizador (F3/Enter).
pub const VIEW_MAX: u64 = 16 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArchiveFormat {
    Zip, Rar, SevenZip, Tar, TarGz, TarXz, TarBz2, Gzip,
}

impl ArchiveFormat {
    pub const WRITABLE: [Self; 7] = [Self::Zip, Self::SevenZip, Self::Tar, Self::TarGz, Self::TarXz, Self::TarBz2, Self::Gzip];

    pub fn ext(self) -> &'static str {
        match self {
            Self::Zip => ".zip",
            Self::Rar => ".rar",
            Self::SevenZip => ".7z",
            Self::Tar => ".tar",
            Self::TarGz => ".tar.gz",
            Self::TarXz => ".tar.xz",
            Self::TarBz2 => ".tar.bz2",
            Self::Gzip => ".gz",
        }
    }
}

fn split_name(name: &str) -> Option<(&str, ArchiveFormat)> {
    use ArchiveFormat::*;
    let lower = name.to_ascii_lowercase();
    // As extensões compostas precisam vir antes de .gz e .gzip.
    for (suffix, format) in [
        (".tar.gzip", TarGz), (".tar.gz", TarGz), (".tgz", TarGz), (".tar", Tar),
        (".tar.xz", TarXz), (".txz", TarXz), (".tar.bz2", TarBz2), (".tbz", TarBz2), (".tbz2", TarBz2),
        (".zip", Zip), (".jar", Zip), (".rar", Rar), (".7z", SevenZip), (".gz", Gzip), (".gzip", Gzip),
    ] {
        if let Some(stem) = lower.strip_suffix(suffix) {
            return Some((&name[..stem.len()], format));
        }
    }
    None
}

pub fn archive_kind(name: &str) -> Option<ArchiveFormat> {
    split_name(name).map(|(_, format)| format)
}

pub fn archive_stem(name: &str) -> String {
    match split_name(name) {
        Some(("" | "." | "..", _)) => "arquivo".into(),
        Some((stem, _)) => stem.into(),
        None => name.into(),
    }
}

#[derive(Clone, Debug, Default)]
pub struct Member {
    pub is_dir: bool,
    /// Links simbólicos e físicos aparecem na lista, mas não são extraídos.
    pub is_link: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub mode: u32,
    pub index: usize,
}

#[derive(Debug)]
pub struct Archive {
    pub file: PathBuf,
    pub members: BTreeMap<String, Member>,
    pub rejected: usize,
    format: ArchiveFormat,
    stamp: (u64, Option<SystemTime>),
}

pub fn is_archive_name(path: &Path) -> bool {
    path.file_name().is_some_and(|n| matches!(archive_kind(&n.to_string_lossy()), Some(f) if f != ArchiveFormat::Gzip))
}

pub fn containing_file(path: &Path) -> Option<&Path> {
    path.ancestors().find(|a| is_archive_name(a) && a.is_file())
}

pub fn is_inside(path: &Path) -> bool {
    path.ancestors().skip(1).any(|a| is_archive_name(a) && a.is_file())
}

fn stamp(file: &Path) -> (u64, Option<SystemTime>) {
    std::fs::metadata(file).map(|m| (m.len(), m.modified().ok())).unwrap_or_default()
}

/// Recusa caminhos absolutos, travessia e nomes que o sistema não representa com segurança.
pub fn safe_name(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    if name.starts_with('/') || name.chars().any(|c| c.is_control()) || name.as_bytes().get(1) == Some(&b':') {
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
        Self::open_checked(file, &|| Ok(()))
    }

    pub fn open_checked(file: &Path, check: &dyn Fn() -> std::io::Result<()>) -> Result<Archive, String> {
        let stamp = stamp(file);
        let format = archive_kind(&file.file_name().unwrap_or_default().to_string_lossy()).ok_or("Formato desconhecido")?;
        let mut members: BTreeMap<String, Member> = BTreeMap::new();
        let mut rejected = 0;
        codecs::list(file, format, check, |name, member| {
            let Some(name) = safe_name(&name) else {
                // O TAR pode conter a própria raiz como entrada "./".
                if !member.is_dir || !matches!(name.as_str(), "." | "./") { rejected += 1; }
                return;
            };
            for (i, _) in name.match_indices('/') {
                let dir = members.entry(name[..i].to_string()).or_default();
                dir.is_dir = true;
                dir.is_link = false;
            }
            match members.get_mut(&name) {
                Some(old) if old.is_dir => old.modified = member.modified.filter(|_| member.is_dir).or(old.modified),
                _ => { members.insert(name, member); }
            }
        }).map_err(|e| format!("{}: {e}", file.display()))?;
        Ok(Archive { file: file.to_path_buf(), members, rejected, format, stamp })
    }

    pub fn is_stale(&self) -> bool {
        stamp(&self.file) != self.stamp
    }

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

    pub fn list(&self, dir: &str) -> Vec<Entry> {
        let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        self.members.range(prefix.clone()..)
            .take_while(|(k, _)| k.starts_with(&prefix))
            .filter(|(k, _)| !k[prefix.len()..].contains('/'))
            .map(|(k, m)| Entry {
                name: k[prefix.len()..].to_string(), path: self.virtual_path(k),
                is_dir: m.is_dir, is_link: m.is_link, link_target: None,
                is_exec: !m.is_dir && m.mode & 0o111 != 0,
                size: if m.is_dir { 0 } else { m.size }, modified: m.modified, mode: m.mode,
                is_parent: false, hidden: false, dir_size: None,
            }).collect()
    }

    pub fn find(&self, start: &Path, pattern: &str, case: bool, hidden: bool) -> FindJob {
        let base = self.inner(start).unwrap_or_default();
        let prefix = if base.is_empty() { String::new() } else { format!("{base}/") };
        let mut state = FindState { finished: true, ..Default::default() };
        for name in self.members.keys().filter_map(|k| k.strip_prefix(&prefix)) {
            if !hidden && name.split('/').any(|p| p.starts_with('.')) { continue; }
            state.scanned += 1;
            if fsutil::glob_match(pattern, name.rsplit('/').next().unwrap_or(name), case) {
                state.results.push(self.virtual_path(&format!("{prefix}{name}")));
            }
        }
        FindJob { state: Arc::new(Mutex::new(state)), cancel: Arc::new(AtomicBool::new(false)) }
    }
}
