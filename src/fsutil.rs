//! Funções de sistema de arquivos usadas pelo gerenciador: listagem, formatação,
//! lixeira, abrir com o app padrão, espaço livre etc. Tudo multiplataforma.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_link: bool,
    pub link_target: Option<String>,
    pub is_exec: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub mode: u32,
    pub is_parent: bool,
    /// Atributo "oculto" do Windows (nos outros SOs só o ponto no nome vale).
    pub hidden: bool,
    /// Tamanho calculado de uma pasta (Ctrl+Espaço).
    pub dir_size: Option<u64>,
}

impl Entry {
    pub fn parent(path: &Path) -> Entry {
        let modified = fs::metadata(path).ok().and_then(|m| m.modified().ok());
        Entry {
            name: "..".into(),
            path: path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| path.to_path_buf()),
            is_dir: true,
            is_link: false,
            link_target: None,
            is_exec: false,
            size: 0,
            modified,
            mode: 0,
            is_parent: true,
            hidden: false,
            dir_size: None,
        }
    }

    pub fn from_path(path: &Path) -> Option<Entry> {
        let lmeta = fs::symlink_metadata(path).ok()?;
        let is_link = lmeta.file_type().is_symlink();
        let meta = if is_link { fs::metadata(path).unwrap_or(lmeta.clone()) } else { lmeta.clone() };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        let link_target = if is_link {
            fs::read_link(path).ok().map(|t| t.to_string_lossy().to_string())
        } else {
            None
        };
        let mode = file_mode(&lmeta);
        let is_dir = meta.is_dir();
        let is_exec = !is_dir && is_executable(&meta, &name);
        Some(Entry {
            name,
            path: path.to_path_buf(),
            is_dir,
            is_link,
            link_target,
            is_exec,
            size: if is_dir { 0 } else { meta.len() },
            modified: meta.modified().ok(),
            mode,
            is_parent: false,
            hidden: has_hidden_attr(&lmeta),
            dir_size: None,
        })
    }

    pub fn ext(&self) -> String {
        if self.is_dir {
            return String::new();
        }
        match self.name.rfind('.') {
            Some(i) if i > 0 => self.name[i + 1..].to_lowercase(),
            _ => String::new(),
        }
    }

    pub fn is_hidden(&self) -> bool {
        (self.hidden || self.name.starts_with('.')) && !self.is_parent
    }

    /// Prefixo no estilo clássico: / pasta, * executável, @ link, ~ link para pasta.
    pub fn prefix(&self) -> &'static str {
        if self.is_parent {
            "/"
        } else if self.is_link && self.is_dir {
            "~"
        } else if self.is_link {
            "@"
        } else if self.is_dir {
            "/"
        } else if self.is_exec {
            "*"
        } else {
            " "
        }
    }
}

#[cfg(windows)]
pub fn has_hidden_attr(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x2 != 0 // FILE_ATTRIBUTE_HIDDEN
}
#[cfg(not(windows))]
pub fn has_hidden_attr(_meta: &fs::Metadata) -> bool {
    false
}

#[cfg(unix)]
fn file_mode(meta: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode()
}
#[cfg(not(unix))]
fn file_mode(meta: &fs::Metadata) -> u32 {
    if meta.permissions().readonly() { 0o444 } else { 0o644 }
}

#[cfg(unix)]
fn is_executable(meta: &fs::Metadata, _name: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}
#[cfg(not(unix))]
fn is_executable(_meta: &fs::Metadata, name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".exe") || l.ends_with(".bat") || l.ends_with(".cmd") || l.ends_with(".com")
}

pub fn read_dir(path: &Path) -> std::io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    for item in fs::read_dir(path)? {
        let Ok(item) = item else { continue };
        if let Some(e) = Entry::from_path(&item.path()) {
            out.push(e);
        }
    }
    Ok(out)
}

pub fn human_size(size: u64) -> String {
    const UNITS: [&str; 6] = ["B", "K", "M", "G", "T", "P"];
    if size < 1024 * 1000 {
        return size.to_string();
    }
    let mut v = size as f64;
    let mut u = 0;
    while v >= 1000.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if v < 10.0 {
        format!("{:.1}{}", v, UNITS[u])
    } else {
        format!("{:.0}{}", v, UNITS[u])
    }
}

pub fn pretty_bytes(size: u64) -> String {
    // 1234567 -> "1.234.567"
    let s = size.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

pub fn format_time(t: Option<SystemTime>) -> String {
    match t {
        Some(t) => {
            let dt: chrono::DateTime<chrono::Local> = t.into();
            let now = chrono::Local::now();
            let age = now.signed_duration_since(dt);
            use chrono::Datelike;
            const MESES: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
            let mes = MESES[dt.month0() as usize];
            if age.num_days().abs() < 180 {
                format!("{} {} {}", dt.format("%d"), mes, dt.format("%H:%M"))
            } else {
                format!("{} {}  {}", dt.format("%d"), mes, dt.format("%Y"))
            }
        }
        None => "?".into(),
    }
}

pub fn format_time_full(t: Option<SystemTime>) -> String {
    match t {
        Some(t) => {
            let dt: chrono::DateTime<chrono::Local> = t.into();
            dt.format("%d/%m/%Y %H:%M:%S").to_string()
        }
        None => "?".into(),
    }
}

pub fn perm_string(e: &Entry) -> String {
    let m = e.mode;
    let t = if e.is_link {
        'l'
    } else if e.is_dir {
        'd'
    } else {
        '-'
    };
    let mut s = String::new();
    s.push(t);
    for shift in [6, 3, 0] {
        let b = (m >> shift) & 7;
        s.push(if b & 4 != 0 { 'r' } else { '-' });
        s.push(if b & 2 != 0 { 'w' } else { '-' });
        s.push(if b & 1 != 0 { 'x' } else { '-' });
    }
    s
}

/// Encurta o caminho trocando a pasta pessoal por "~".
pub fn tilde(path: &Path) -> String {
    let p = path.to_string_lossy().to_string();
    if let Some(home) = home_dir() {
        let h = home.to_string_lossy().to_string();
        if !h.is_empty() && p.starts_with(&h) {
            return format!("~{}", &p[h.len()..]);
        }
    }
    p
}

pub fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE").map(PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        home_dir()
            .unwrap_or_default()
            .join("Library/Application Support/Midnight Rust Commander")
    }
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("Midnight Rust Commander")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().unwrap_or_default().join(".config"))
            .join("midnight-rust-commander")
    }
}

pub fn legacy_config_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        home_dir().unwrap_or_default().join("Library/Application Support/mc-gui")
    }
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("mc-gui")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().unwrap_or_default().join(".config"))
            .join("mc-gui")
    }
}

pub fn user_name() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "usuario".into())
}

pub fn host_name() -> String {
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = Command::new("scutil").args(["--get", "LocalHostName"]).output() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if out.status.success() && !s.is_empty() {
                return s;
            }
        }
    }
    #[cfg(unix)]
    {
        let mut buf = [0u8; 256];
        let r = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
        if r == 0 {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            let s = String::from_utf8_lossy(&buf[..end]).to_string();
            if s.chars().all(|c| c.is_ascii_digit() || c == '.') {
                return s;
            }
            return s.split('.').next().unwrap_or("").to_string();
        }
        "host".into()
    }
    #[cfg(not(unix))]
    {
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "host".into())
    }
}

/// (livre, total) em bytes.
pub fn disk_space(path: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let c = CString::new(path.as_os_str().as_bytes()).ok()?;
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        let r = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
        if r != 0 {
            return None;
        }
        let frsize = st.f_frsize as u64;
        Some((st.f_bavail as u64 * frsize, st.f_blocks as u64 * frsize))
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let (p, mut free, mut total) = (wide(path.as_os_str()), 0u64, 0u64);
        let ok = unsafe { GetDiskFreeSpaceExW(p.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
        (ok != 0).then_some((free, total))
    }
}

/// UTF-16 terminado em zero, para as APIs do Windows.
#[cfg(windows)]
fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain(Some(0)).collect()
}

/// Letras das unidades existentes (barato: não toca nos discos).
#[cfg(windows)]
pub fn drives() -> Vec<char> {
    let m = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    (0..26u8).filter(|i| m & (1 << i) != 0).map(|i| (b'A' + i) as char).collect()
}

/// `Command` que não abre janela de console no Windows.
pub fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

#[cfg(unix)]
pub fn owner_name(path: &Path) -> String {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = fs::symlink_metadata(path) else { return "?".into() };
    let uid = meta.uid();
    let gid = meta.gid();
    let user = unsafe {
        let pw = libc::getpwuid(uid);
        if pw.is_null() {
            uid.to_string()
        } else {
            std::ffi::CStr::from_ptr((*pw).pw_name).to_string_lossy().to_string()
        }
    };
    let group = unsafe {
        let gr = libc::getgrgid(gid);
        if gr.is_null() {
            gid.to_string()
        } else {
            std::ffi::CStr::from_ptr((*gr).gr_name).to_string_lossy().to_string()
        }
    };
    format!("{user}/{group}")
}
#[cfg(not(unix))]
pub fn owner_name(_path: &Path) -> String {
    user_name()
}

/// Casa nomes com padrões estilo shell: `*`, `?`. Vários padrões separados por `;` ou `,`.
pub fn glob_match(pattern: &str, name: &str, case_sensitive: bool) -> bool {
    let pats: Vec<&str> = pattern.split([';', ',']).map(|p| p.trim()).filter(|p| !p.is_empty()).collect();
    if pats.is_empty() {
        return true;
    }
    pats.iter().any(|p| {
        if case_sensitive {
            wildcard(p.as_bytes(), name.as_bytes())
        } else {
            wildcard(p.to_lowercase().as_bytes(), name.to_lowercase().as_bytes())
        }
    })
}

fn wildcard(p: &[u8], s: &[u8]) -> bool {
    let (mut pi, mut si) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    while si < s.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi] == s[si]) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star = Some(pi);
            mark = si;
            pi += 1;
        } else if let Some(st) = star {
            pi = st + 1;
            mark += 1;
            si = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

/// Abre o arquivo com o aplicativo padrão do sistema.
pub fn open_default(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(path).spawn().map(|_| ())
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let file = wide(path.as_os_str());
        let dir = path.parent().filter(|p| p.is_dir()).map(|p| wide(p.as_os_str()));
        let dir = dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr());
        let r = unsafe {
            ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), file.as_ptr(), std::ptr::null(), dir, SW_SHOWNORMAL)
        } as isize;
        if r > 32 { Ok(()) } else { Err(std::io::Error::other(format!("o Windows não conseguiu abrir (código {r})"))) }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(path).spawn().map(|_| ())
    }
}

/// Abre o arquivo num editor de texto externo.
pub fn open_text_editor(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg("-t").arg(path).spawn().map(|_| ())
    }
    #[cfg(windows)]
    {
        Command::new("notepad").arg(path).spawn().map(|_| ())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let editor = std::env::var("VISUAL").or_else(|_| std::env::var("EDITOR"));
        match editor {
            Ok(e) if !e.is_empty() => Command::new(e).arg(path).spawn().map(|_| ()),
            _ => Command::new("xdg-open").arg(path).spawn().map(|_| ()),
        }
    }
}

/// Abre um terminal do sistema na pasta indicada.
pub fn open_terminal(dir: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open").args(["-a", "Terminal"]).arg(dir).spawn().map(|_| ())
    }
    #[cfg(windows)]
    {
        command("cmd").args(["/C", "start", "cmd"]).current_dir(dir).spawn().map(|_| ())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        for t in ["x-terminal-emulator", "gnome-terminal", "konsole", "xfce4-terminal", "xterm"] {
            if Command::new(t).current_dir(dir).spawn().is_ok() {
                return Ok(());
            }
        }
        Err(std::io::Error::other("nenhum terminal encontrado"))
    }
}

/// Monta o comando de shell do sistema.
pub fn shell_command(cmd: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = command("cmd");
        // o cmd de dentro já nasce com a página de código UTF-8 (acentos na saída)
        c.raw_arg(format!("/D /S /C \"chcp 65001>nul&cmd /D /S /C \"{cmd}\"\""));
        c
    }
    #[cfg(not(windows))]
    {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        let mut c = Command::new(shell);
        c.args(["-c", cmd]);
        c
    }
}

pub fn shell_quote(s: &str) -> String {
    #[cfg(windows)]
    {
        format!("\"{}\"", s)
    }
    #[cfg(not(windows))]
    {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Envia para a Lixeira / Reciclagem.
pub fn move_to_trash(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = home_dir() {
            let trash = home.join(".Trash");
            if trash.is_dir() {
                let target = unique_name(&trash, path);
                if fs::rename(path, &target).is_ok() {
                    return Ok(());
                }
            }
        }
        let script = format!(
            "tell application \"Finder\" to delete (POSIX file \"{}\")",
            path.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"")
        );
        let out = Command::new("osascript").args(["-e", &script]).output().map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::*;
        let mut from = wide(path.as_os_str());
        from.push(0); // a lista termina com dois zeros
        let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
        op.wFunc = FO_DELETE;
        op.pFrom = from.as_ptr();
        // WANTNUKEWARNING: avisa quando não há Lixeira (rede, pendrive) e a exclusão seria definitiva
        op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING) as u16;
        let r = unsafe { SHFileOperationW(&mut op) };
        if r != 0 {
            Err(format!("não foi possível enviar para a Lixeira (código 0x{r:X})"))
        } else if op.fAnyOperationsAborted != 0 {
            Err("cancelado".into())
        } else {
            Ok(())
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().unwrap_or_default().join(".local/share"))
            .join("Trash");
        let files = base.join("files");
        let info = base.join("info");
        let _ = fs::create_dir_all(&files);
        let _ = fs::create_dir_all(&info);
        let target = unique_name(&files, path);
        let name = target.file_name().unwrap().to_string_lossy().to_string();
        let abs = fs::canonicalize(path).unwrap_or(path.to_path_buf());
        let infotext = format!(
            "[Trash Info]\nPath={}\nDeletionDate={}\n",
            abs.to_string_lossy(),
            chrono::Local::now().format("%Y-%m-%dT%H:%M:%S")
        );
        if fs::rename(path, &target).is_ok() {
            let _ = fs::write(info.join(format!("{name}.trashinfo")), infotext);
            return Ok(());
        }
        let out = Command::new("gio").args(["trash"]).arg(path).output().map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
}

#[allow(dead_code)]
fn unique_name(dir: &Path, src: &Path) -> PathBuf {
    let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "item".into());
    let mut target = dir.join(&name);
    let mut n = 1;
    while target.exists() || fs::symlink_metadata(&target).is_ok() {
        let (stem, ext) = match name.rfind('.') {
            Some(i) if i > 0 => (&name[..i], &name[i..]),
            _ => (name.as_str(), ""),
        };
        target = dir.join(format!("{stem} {n}{ext}"));
        n += 1;
    }
    target
}

pub fn file_kind(e: &Entry) -> FileKind {
    if e.is_parent || e.is_dir {
        return FileKind::Dir;
    }
    if e.is_link {
        return FileKind::Link;
    }
    if e.is_exec {
        return FileKind::Exec;
    }
    let ext = e.ext();
    match ext.as_str() {
        "zip" | "jar" | "tar" | "gz" | "gzip" | "tgz" | "bz2" | "tbz" | "tbz2" | "xz" | "txz" | "7z" | "rar" | "zst" | "dmg" | "pkg" | "deb" | "rpm"
        | "iso" => FileKind::Archive,
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "tiff" | "webp" | "heic" | "svg" | "ico" | "mp3" | "wav"
        | "flac" | "aac" | "ogg" | "m4a" | "mp4" | "mov" | "mkv" | "avi" | "webm" => FileKind::Media,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "rtf" | "pages"
        | "numbers" | "key" => FileKind::Doc,
        "bak" | "tmp" | "swp" | "log" | "old" => FileKind::Temp,
        "rs" | "c" | "h" | "cpp" | "hpp" | "py" | "js" | "ts" | "swift" | "go" | "java" | "kt" | "rb"
        | "sh" | "toml" | "json" | "yaml" | "yml" | "md" | "html" | "css" | "xml" => FileKind::Source,
        _ if e.name.ends_with('~') => FileKind::Temp,
        _ => FileKind::Normal,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Dir,
    Link,
    Exec,
    Archive,
    Media,
    Doc,
    Temp,
    Source,
    Normal,
}

/// Soma recursiva do tamanho de uma pasta.
pub fn dir_size(path: &Path, cancel: &std::sync::atomic::AtomicBool) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(p) = stack.pop() {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        let Ok(rd) = fs::read_dir(&p) else { continue };
        for it in rd.flatten() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) { return total; }
            let Ok(m) = fs::symlink_metadata(it.path()) else { continue };
            if m.is_dir() {
                stack.push(it.path());
            } else {
                total += m.len();
            }
        }
    }
    total
}
