//! Tarefas em segundo plano: copiar, mover, apagar, buscar arquivos, calcular
//! tamanhos de pastas e executar comandos. A interface acompanha o progresso.

use crate::fsutil;
use eframe::egui;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Overwrite {
    Ask,
    All,
    Skip,
    IfNewer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConflictAnswer {
    Yes,
    YesAll,
    No,
    NoAll,
    NewerAll,
    Cancel,
}

pub struct Conflict {
    pub src: PathBuf,
    pub dst: PathBuf,
    pub src_size: u64,
    pub dst_size: u64,
    pub src_time: String,
    pub dst_time: String,
    pub reply: Sender<ConflictAnswer>,
}

#[derive(Default)]
pub struct Progress {
    pub title: String,
    pub current: String,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub done_files: u64,
    pub total_files: u64,
    pub finished: bool,
    pub errors: Vec<String>,
    pub conflict: Option<Conflict>,
    /// Destino do arquivo atual.
    pub dest: String,
    /// Progresso do arquivo atual.
    pub file_done: u64,
    pub file_total: u64,
    /// Ainda contando os arquivos antes de começar.
    pub counting: bool,
    pub skipped: u64,
}

/// O que a operação permite controlar enquanto roda.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    /// Pausa e pula o arquivo atual.
    Files,
    /// SCP: pausa e pula só entre os itens selecionados.
    Items,
    /// Sem pausa nem pular (apagar).
    Fixed,
    /// `tar` externo: sem pausa, pular nem progresso.
    Opaque,
}

pub struct Job {
    pub control: Control,
    pub progress: Arc<Mutex<Progress>>,
    pub cancel: Arc<AtomicBool>,
    pub pause: Arc<AtomicBool>,
    pub skip: Arc<AtomicBool>,
    pub started: std::time::Instant,
    /// Tempo parado em pausa (descontado da velocidade).
    pub paused_for: std::time::Duration,
    pub paused_at: Option<std::time::Instant>,
}

impl Job {
    fn new(title: &str) -> (Job, Arc<Mutex<Progress>>, Arc<AtomicBool>) {
        let progress = Arc::new(Mutex::new(Progress { title: title.into(), counting: true, ..Default::default() }));
        let cancel = Arc::new(AtomicBool::new(false));
        (
            Job {
                control: Control::Files,
                progress: progress.clone(),
                cancel: cancel.clone(),
                pause: Arc::new(AtomicBool::new(false)),
                skip: Arc::new(AtomicBool::new(false)),
                started: std::time::Instant::now(),
                paused_for: std::time::Duration::ZERO,
                paused_at: None,
            },
            progress,
            cancel,
        )
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.pause.store(paused, Ordering::Relaxed);
        if paused {
            self.paused_at.get_or_insert(std::time::Instant::now());
        } else if let Some(t) = self.paused_at.take() {
            self.paused_for += t.elapsed();
        }
    }

    pub fn is_paused(&self) -> bool {
        self.pause.load(Ordering::Relaxed)
    }

    /// Tempo efetivo trabalhando (sem pausas).
    pub fn active_time(&self) -> std::time::Duration {
        let mut d = self.started.elapsed().saturating_sub(self.paused_for);
        if let Some(t) = self.paused_at {
            d = d.saturating_sub(t.elapsed());
        }
        d
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    Copy,
    Move,
}

/// Copiar ou mover itens para `dest`. Se houver mais de um item, ou `dest` for uma
/// pasta existente, os itens vão para dentro dela; senão `dest` é o novo nome.
pub fn start_copy_move(kind: OpKind, sources: Vec<PathBuf>, dest: PathBuf, mode: Overwrite, ctx: egui::Context) -> Job {
    let title = if kind == OpKind::Copy { "Copiando" } else { "Movendo" };
    let (job, progress, cancel) = Job::new(title);
    let (pause, skip) = (job.pause.clone(), job.skip.clone());
    std::thread::spawn(move || {
        // conta o total
        let mut total_bytes = 0;
        let mut total_files = 0;
        for s in &sources {
            count(s, &mut total_bytes, &mut total_files);
        }
        {
            let mut p = progress.lock().unwrap();
            p.total_bytes = total_bytes;
            p.total_files = total_files;
            p.counting = false;
        }
        let into_dir = sources.len() > 1 || dest.is_dir();
        if sources.len() > 1 && !dest.is_dir() {
            if let Err(e) = fs::create_dir_all(&dest) {
                let mut p = progress.lock().unwrap();
                p.errors.push(format!("{}: {}", dest.display(), e));
                p.finished = true;
                ctx.request_repaint();
                return;
            }
        }
        let mut w = Worker { progress: progress.clone(), cancel: cancel.clone(), pause, skip, mode, ctx: ctx.clone() };
        for s in &sources {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let target = if into_dir {
                dest.join(s.file_name().unwrap_or_default())
            } else {
                dest.clone()
            };
            // canonicalize: "a.txt" e "A.txt" são o mesmo arquivo no Windows/macOS
            let real = |p: &Path| fs::canonicalize(p).ok();
            if target == *s || (real(&target).is_some() && real(&target) == real(s)) {
                // mover mudando só maiúsculas/minúsculas é um renomear
                if kind == OpKind::Move && is_case_rename(s, &target) {
                    if let Err(e) = fs::rename(s, &target) {
                        w.err(format!("{}: {}", s.display(), e));
                    }
                } else {
                    w.err(format!("{}: origem e destino são o mesmo", s.display()));
                }
                continue;
            }
            let inside = target.starts_with(s)
                || matches!((real(&dest), real(s)), (Some(d), Some(o)) if d.starts_with(&o));
            if s.is_dir() && inside {
                w.err(format!("{}: não é possível copiar uma pasta para dentro dela mesma", s.display()));
                continue;
            }
            match kind {
                OpKind::Copy => {
                    w.copy_any(s, &target);
                }
                OpKind::Move => {
                    w.move_any(s, &target);
                }
            }
        }
        progress.lock().unwrap().finished = true;
        ctx.request_repaint();
    });
    job
}

/// Os dois caminhos diferem só em maiúsculas/minúsculas (e o SO ignora a diferença)?
pub fn is_case_rename(a: &Path, b: &Path) -> bool {
    cfg!(any(windows, target_os = "macos")) && a != b && a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// Apaga um arquivo ou link. No Windows, link para pasta e junction só saem com `remove_dir`.
fn remove_link_or_file(p: &Path) -> std::io::Result<()> {
    fs::remove_file(p).or_else(|e| {
        let link = fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink());
        if link { fs::remove_dir(p) } else { Err(e) }
    })
}

fn count(p: &Path, bytes: &mut u64, files: &mut u64) {
    let Ok(m) = fs::symlink_metadata(p) else { return };
    if m.is_dir() {
        if let Ok(rd) = fs::read_dir(p) {
            for it in rd.flatten() {
                count(&it.path(), bytes, files);
            }
        }
    } else {
        *bytes += m.len();
        *files += 1;
    }
}

struct Worker {
    progress: Arc<Mutex<Progress>>,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    skip: Arc<AtomicBool>,
    mode: Overwrite,
    ctx: egui::Context,
}

impl Worker {
    fn err(&mut self, s: String) {
        self.progress.lock().unwrap().errors.push(s);
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Espera enquanto estiver em pausa.
    fn wait_pause(&self) {
        while self.pause.load(Ordering::Relaxed) && !self.cancelled() {
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
    }

    /// Copia um fluxo com progresso, pausa, pular e cancelar. Ok(false) = pulado/cancelado.
    fn pump(&mut self, input: &mut dyn Read, output: &mut dyn Write, label_err: &Path) -> Result<bool, String> {
        let mut buf = vec![0u8; 1 << 20];
        loop {
            self.wait_pause();
            if self.cancelled() {
                return Ok(false);
            }
            if self.skip.swap(false, Ordering::Relaxed) {
                let mut p = self.progress.lock().unwrap();
                let rest = p.file_total.saturating_sub(p.file_done);
                p.done_bytes += rest;
                p.skipped += 1;
                return Ok(false);
            }
            let n = match input.read(&mut buf) {
                Ok(0) => return Ok(true),
                Ok(n) => n,
                Err(e) => return Err(format!("{}: {}", label_err.display(), e)),
            };
            output.write_all(&buf[..n]).map_err(|e| format!("{}: {}", label_err.display(), e))?;
            {
                let mut p = self.progress.lock().unwrap();
                p.done_bytes += n as u64;
                p.file_done += n as u64;
            }
            self.ctx.request_repaint();
        }
    }

    /// Decide se deve escrever por cima de `dst`. Retorna false para pular.
    fn may_overwrite(&mut self, src: &Path, dst: &Path) -> bool {
        if fs::symlink_metadata(dst).is_err() {
            return true;
        }
        let sm = fs::metadata(src).ok();
        let dm = fs::metadata(dst).ok();
        let newer = || {
            let a = sm.as_ref().and_then(|m| m.modified().ok());
            let b = dm.as_ref().and_then(|m| m.modified().ok());
            a > b
        };
        match self.mode {
            Overwrite::All => return true,
            Overwrite::Skip => return false,
            Overwrite::IfNewer => return newer(),
            Overwrite::Ask => {}
        }
        let (tx, rx): (Sender<ConflictAnswer>, Receiver<ConflictAnswer>) = channel();
        {
            let mut p = self.progress.lock().unwrap();
            p.conflict = Some(Conflict {
                src: src.to_path_buf(),
                dst: dst.to_path_buf(),
                src_size: sm.as_ref().map(|m| m.len()).unwrap_or(0),
                dst_size: dm.as_ref().map(|m| m.len()).unwrap_or(0),
                src_time: fsutil::format_time_full(sm.as_ref().and_then(|m| m.modified().ok())),
                dst_time: fsutil::format_time_full(dm.as_ref().and_then(|m| m.modified().ok())),
                reply: tx,
            });
        }
        self.ctx.request_repaint();
        let ans = rx.recv().unwrap_or(ConflictAnswer::Cancel);
        match ans {
            ConflictAnswer::Yes => true,
            ConflictAnswer::YesAll => {
                self.mode = Overwrite::All;
                true
            }
            ConflictAnswer::No => false,
            ConflictAnswer::NoAll => {
                self.mode = Overwrite::Skip;
                false
            }
            ConflictAnswer::NewerAll => {
                self.mode = Overwrite::IfNewer;
                newer()
            }
            ConflictAnswer::Cancel => {
                self.cancel.store(true, Ordering::Relaxed);
                false
            }
        }
    }

    fn copy_any(&mut self, src: &Path, dst: &Path) -> bool {
        if self.cancelled() {
            return false;
        }
        let Ok(m) = fs::symlink_metadata(src) else {
            self.err(format!("{}: não encontrado", src.display()));
            return false;
        };
        if m.file_type().is_symlink() {
            return self.copy_link(src, dst);
        }
        if m.is_dir() {
            if let Err(e) = fs::create_dir_all(dst) {
                self.err(format!("{}: {}", dst.display(), e));
                return false;
            }
            let mut ok = true;
            match fs::read_dir(src) {
                Ok(rd) => {
                    for it in rd.flatten() {
                        let p = it.path();
                        ok &= self.copy_any(&p, &dst.join(it.file_name()));
                    }
                }
                Err(e) => {
                    self.err(format!("{}: {}", src.display(), e));
                    ok = false;
                }
            }
            let _ = fs::set_permissions(dst, m.permissions());
            return ok;
        }
        if !self.may_overwrite(src, dst) {
            let mut p = self.progress.lock().unwrap();
            p.done_bytes += m.len();
            p.done_files += 1;
            return false;
        }
        self.copy_file(src, dst, &m)
    }

    fn copy_link(&mut self, src: &Path, dst: &Path) -> bool {
        let Ok(target) = fs::read_link(src) else { return false };
        if !self.may_overwrite(src, dst) {
            return false;
        }
        let _ = remove_link_or_file(dst);
        #[cfg(unix)]
        let r = std::os::unix::fs::symlink(&target, dst);
        #[cfg(windows)]
        let r = if src.is_dir() {
            std::os::windows::fs::symlink_dir(&target, dst)
        } else {
            std::os::windows::fs::symlink_file(&target, dst)
        };
        if let Err(e) = r {
            self.err(format!("{}: {}", dst.display(), e));
            return false;
        }
        self.progress.lock().unwrap().done_files += 1;
        true
    }

    fn copy_file(&mut self, src: &Path, dst: &Path, meta: &fs::Metadata) -> bool {
        {
            let mut p = self.progress.lock().unwrap();
            p.current = src.display().to_string();
            p.dest = dst.display().to_string();
            p.file_done = 0;
            p.file_total = meta.len();
        }
        self.ctx.request_repaint();
        let mut input = match fs::File::open(src) {
            Ok(f) => f,
            Err(e) => {
                self.err(format!("{}: {}", src.display(), e));
                return false;
            }
        };
        let mut output = match fs::File::create(dst) {
            Ok(f) => f,
            Err(e) => {
                self.err(format!("{}: {}", dst.display(), e));
                return false;
            }
        };
        match self.pump(&mut input, &mut output, src) {
            Ok(true) => {}
            Ok(false) => {
                drop(output);
                let _ = fs::remove_file(dst);
                return false;
            }
            Err(e) => {
                drop(output);
                let _ = fs::remove_file(dst);
                self.err(e);
                return false;
            }
        }
        let _ = fs::set_permissions(dst, meta.permissions());
        if let Ok(t) = meta.modified() {
            let _ = output.set_modified(t);
        }
        self.progress.lock().unwrap().done_files += 1;
        true
    }

    fn move_any(&mut self, src: &Path, dst: &Path) {
        if self.cancelled() {
            return;
        }
        if let Ok(dmeta) = fs::symlink_metadata(dst) {
            let src_dir = fs::symlink_metadata(src).map(|m| m.is_dir()).unwrap_or(false);
            let dst_dir = dmeta.is_dir();
            if src_dir && dst_dir {
                // mescla: copia e depois apaga a origem
                if self.copy_any(src, dst) {
                    let _ = fs::remove_dir_all(src);
                }
                return;
            }
            if src_dir != dst_dir {
                // nunca substitui uma pasta por um arquivo (nem o contrário)
                self.err(format!(
                    "{}: já existe {} com esse nome no destino",
                    dst.display(),
                    if dst_dir { "uma pasta" } else { "um arquivo" }
                ));
                return;
            }
            if !self.may_overwrite(src, dst) {
                return;
            }
            if let Err(e) = fs::remove_file(dst) {
                self.err(format!("{}: {}", dst.display(), e));
                return;
            }
        }
        let mut bytes = 0;
        let mut files = 0;
        count(src, &mut bytes, &mut files);
        self.progress.lock().unwrap().current = src.display().to_string();
        match fs::rename(src, dst) {
            Ok(_) => {
                let mut p = self.progress.lock().unwrap();
                p.done_bytes += bytes;
                p.done_files += files;
            }
            Err(_) => {
                // outro disco: copia e apaga
                let saved = self.mode;
                self.mode = Overwrite::All;
                let ok = self.copy_any(src, dst);
                self.mode = saved;
                if ok && !self.cancelled() {
                    let r = if src.is_dir() && !fs::symlink_metadata(src).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
                        fs::remove_dir_all(src)
                    } else {
                        remove_link_or_file(src)
                    };
                    if let Err(e) = r {
                        self.err(format!("{}: {}", src.display(), e));
                    }
                }
            }
        }
        self.ctx.request_repaint();
    }
}

pub fn start_delete(sources: Vec<PathBuf>, to_trash: bool, ctx: egui::Context) -> Job {
    let (mut job, progress, cancel) = Job::new(if to_trash { "Enviando para a Lixeira" } else { "Apagando" });
    job.control = Control::Fixed;
    std::thread::spawn(move || {
        {
            let mut p = progress.lock().unwrap();
            p.total_files = sources.len() as u64;
            p.counting = false;
        }
        for s in sources {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            progress.lock().unwrap().current = s.display().to_string();
            ctx.request_repaint();
            let r = if to_trash {
                fsutil::move_to_trash(&s)
            } else {
                let is_real_dir = fs::symlink_metadata(&s).map(|m| m.is_dir()).unwrap_or(false);
                if is_real_dir { fs::remove_dir_all(&s) } else { remove_link_or_file(&s) }.map_err(|e| e.to_string())
            };
            let mut p = progress.lock().unwrap();
            if let Err(e) = r {
                p.errors.push(format!("{}: {}", s.display(), e));
            }
            p.done_files += 1;
        }
        progress.lock().unwrap().finished = true;
        ctx.request_repaint();
    });
    job
}

// ---------------------------------------------------------------------------
// Buscar arquivos

#[derive(Default)]
pub struct FindState {
    pub results: Vec<PathBuf>,
    pub scanned: u64,
    pub current_dir: String,
    pub finished: bool,
}

pub struct FindJob {
    pub state: Arc<Mutex<FindState>>,
    pub cancel: Arc<AtomicBool>,
}

pub fn start_find(start: PathBuf, pattern: String, content: String, case_sensitive: bool, hidden: bool, ctx: egui::Context) -> FindJob {
    let state = Arc::new(Mutex::new(FindState::default()));
    let cancel = Arc::new(AtomicBool::new(false));
    let st = state.clone();
    let cn = cancel.clone();
    std::thread::spawn(move || {
        let needle = if case_sensitive { content.clone() } else { content.to_lowercase() };
        let mut stack = vec![start];
        let mut last_repaint = std::time::Instant::now();
        while let Some(dir) = stack.pop() {
            if cn.load(Ordering::Relaxed) {
                break;
            }
            st.lock().unwrap().current_dir = dir.display().to_string();
            let Ok(rd) = fs::read_dir(&dir) else { continue };
            let mut subdirs = vec![];
            for it in rd.flatten() {
                let p = it.path();
                let name = it.file_name().to_string_lossy().to_string();
                let Ok(m) = fs::symlink_metadata(&p) else { continue };
                if !hidden && (name.starts_with('.') || fsutil::has_hidden_attr(&m)) {
                    continue;
                }
                st.lock().unwrap().scanned += 1;
                if m.is_dir() {
                    subdirs.push(p.clone());
                }
                if !fsutil::glob_match(&pattern, &name, case_sensitive) {
                    continue;
                }
                if !content.is_empty() {
                    if m.is_dir() || m.len() > 64 * 1024 * 1024 {
                        continue;
                    }
                    let Ok(bytes) = fs::read(&p) else { continue };
                    let text = String::from_utf8_lossy(&bytes);
                    let hit = if case_sensitive { text.contains(&needle) } else { text.to_lowercase().contains(&needle) };
                    if !hit {
                        continue;
                    }
                }
                st.lock().unwrap().results.push(p);
            }
            subdirs.sort();
            subdirs.reverse();
            stack.extend(subdirs);
            if last_repaint.elapsed().as_millis() > 100 {
                ctx.request_repaint();
                last_repaint = std::time::Instant::now();
            }
        }
        st.lock().unwrap().finished = true;
        ctx.request_repaint();
    });
    FindJob { state, cancel }
}

// ---------------------------------------------------------------------------
// Tamanho de pastas

pub fn start_dir_sizes(paths: Vec<PathBuf>, ctx: egui::Context) -> (Arc<Mutex<Vec<(PathBuf, u64)>>>, Arc<AtomicBool>) {
    let out = Arc::new(Mutex::new(Vec::new()));
    let cancel = Arc::new(AtomicBool::new(false));
    let o = out.clone();
    let c = cancel.clone();
    std::thread::spawn(move || {
        for p in paths {
            let s = fsutil::dir_size(&p, &c);
            o.lock().unwrap().push((p, s));
            ctx.request_repaint();
        }
    });
    (out, cancel)
}

// ---------------------------------------------------------------------------
// Executar comando de shell

pub struct CmdJob {
    pub output: Arc<Mutex<Option<(String, Option<i32>)>>>,
    pub command: String,
}

pub fn start_command(cmd: String, dir: PathBuf, ctx: egui::Context) -> CmdJob {
    let output = Arc::new(Mutex::new(None));
    let o = output.clone();
    let c = cmd.clone();
    std::thread::spawn(move || {
        #[cfg(windows)]
        if c.trim_start().to_lowercase().starts_with("start ") {
            use std::process::Stdio;
            let r = fsutil::shell_command(&c)
                .current_dir(&dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            *o.lock().unwrap() = Some(match r {
                Ok(s) => (String::new(), s.code()),
                Err(e) => (format!("Erro ao executar: {e}\n"), None),
            });
            ctx.request_repaint();
            return;
        }
        let res = fsutil::shell_command(&c)
            .current_dir(&dir)
            .env("TERM", "dumb")
            .env("CLICOLOR", "0")
            .stdin(std::process::Stdio::null())
            .output();
        let r = match res {
            Ok(out) => {
                let mut s = String::from_utf8_lossy(&out.stdout).to_string();
                let e = String::from_utf8_lossy(&out.stderr);
                if !e.is_empty() {
                    s.push_str(&e);
                }
                (s, out.status.code())
            }
            Err(e) => (format!("Erro ao executar: {e}\n"), None),
        };
        *o.lock().unwrap() = Some(r);
        ctx.request_repaint();
    });
    CmdJob { output, command: cmd }
}

// ---------------------------------------------------------------------------
// Compactar / extrair

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArchiveFormat {
    Zip,
    TarGz,
}

impl ArchiveFormat {
    pub fn ext(self) -> &'static str {
        match self {
            ArchiveFormat::Zip => ".zip",
            ArchiveFormat::TarGz => ".tar.gz",
        }
    }
}

/// Tipo de arquivo compactado que sabemos extrair.
pub fn archive_kind(name: &str) -> Option<&'static str> {
    let l = name.to_lowercase();
    if l.ends_with(".zip") || l.ends_with(".jar") {
        Some("zip")
    } else if [".tar", ".tar.gz", ".tgz", ".tar.bz2", ".tbz", ".tbz2", ".tar.xz", ".txz"].iter().any(|e| l.ends_with(e)) {
        Some("tar")
    } else {
        None
    }
}

/// Nome sem as extensões de arquivo compactado.
pub fn archive_stem(name: &str) -> String {
    let l = name.to_lowercase();
    for e in [".tar.gz", ".tar.bz2", ".tar.xz", ".tgz", ".tbz2", ".tbz", ".txz", ".tar", ".zip", ".jar"] {
        if l.ends_with(e) {
            return name[..name.len() - e.len()].to_string();
        }
    }
    name.to_string()
}

fn zip_name(rel: &Path) -> String {
    rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/")
}

pub fn start_compress(sources: Vec<PathBuf>, archive: PathBuf, format: ArchiveFormat, ctx: egui::Context) -> Job {
    let (mut job, progress, cancel) = Job::new("Compactando");
    if format == ArchiveFormat::TarGz {
        job.control = Control::Opaque;
    }
    let (pause, skip) = (job.pause.clone(), job.skip.clone());
    std::thread::spawn(move || {
        let base = sources.first().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default();
        let mut total_bytes = 0;
        let mut total_files = 0;
        for s in &sources {
            count(s, &mut total_bytes, &mut total_files);
        }
        {
            let mut p = progress.lock().unwrap();
            p.total_bytes = total_bytes;
            p.total_files = total_files;
            p.counting = false;
            p.dest = archive.display().to_string();
        }
        let mut w = Worker { progress: progress.clone(), cancel: cancel.clone(), pause, skip, mode: Overwrite::All, ctx: ctx.clone() };
        let result = match format {
            ArchiveFormat::Zip => zip_write(&mut w, &sources, &base, &archive),
            ArchiveFormat::TarGz => {
                let mut c = fsutil::command("tar");
                c.arg("-czf").arg(&archive).arg("-C").arg(&base);
                for s in &sources {
                    c.arg(s.file_name().unwrap_or_default());
                }
                match c.output() {
                    Ok(o) if o.status.success() => {
                        let mut p = progress.lock().unwrap();
                        p.done_bytes = p.total_bytes;
                        p.done_files = p.total_files;
                        Ok(())
                    }
                    Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
                    Err(e) => Err(format!("não foi possível executar tar: {e}")),
                }
            }
        };
        if let Err(e) = result {
            w.err(e);
        }
        if cancel.load(Ordering::Relaxed) {
            let _ = fs::remove_file(&archive);
        }
        progress.lock().unwrap().finished = true;
        ctx.request_repaint();
    });
    job
}

fn zip_write(w: &mut Worker, sources: &[PathBuf], base: &Path, archive: &Path) -> Result<(), String> {
    let file = fs::File::create(archive).map_err(|e| format!("{}: {}", archive.display(), e))?;
    let mut zw = zip::ZipWriter::new(file);
    let mut stack: Vec<PathBuf> = sources.iter().rev().cloned().collect();
    while let Some(path) = stack.pop() {
        if w.cancelled() {
            break;
        }
        if path == archive {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        let rel = path.strip_prefix(base).unwrap_or(&path).to_path_buf();
        let name = zip_name(&rel);
        #[allow(unused_mut)]
        let mut opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(meta.len() > u32::MAX as u64);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            opts = opts.unix_permissions(meta.permissions().mode() & 0o7777);
        }
        if meta.file_type().is_symlink() {
            if let Ok(target) = fs::read_link(&path) {
                zw.add_symlink(name, target.to_string_lossy(), opts).map_err(|e| e.to_string())?;
            }
            w.progress.lock().unwrap().done_files += 1;
            continue;
        }
        if meta.is_dir() {
            zw.add_directory(format!("{name}/"), opts).map_err(|e| e.to_string())?;
            if let Ok(rd) = fs::read_dir(&path) {
                let mut kids: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
                kids.sort();
                stack.extend(kids.into_iter().rev());
            }
            continue;
        }
        {
            let mut p = w.progress.lock().unwrap();
            p.current = path.display().to_string();
            p.file_done = 0;
            p.file_total = meta.len();
        }
        let mut input = match fs::File::open(&path) {
            Ok(f) => f,
            Err(e) => {
                w.err(format!("{}: {}", path.display(), e));
                continue;
            }
        };
        zw.start_file(name, opts).map_err(|e| e.to_string())?;
        match w.pump(&mut input, &mut zw, &path) {
            Ok(true) => {}
            // pulado: não deixa uma entrada truncada no zip
            Ok(false) => zw.abort_file().map_err(|e| e.to_string())?,
            Err(e) => w.err(e),
        }
        w.progress.lock().unwrap().done_files += 1;
    }
    zw.finish().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn start_extract(archive: PathBuf, dest: PathBuf, mode: Overwrite, ctx: egui::Context) -> Job {
    let (mut job, progress, cancel) = Job::new("Extraindo");
    if archive_kind(&archive.file_name().unwrap_or_default().to_string_lossy()) != Some("zip") {
        job.control = Control::Opaque;
    }
    let (pause, skip) = (job.pause.clone(), job.skip.clone());
    std::thread::spawn(move || {
        let mut w = Worker { progress: progress.clone(), cancel: cancel.clone(), pause, skip, mode, ctx: ctx.clone() };
        if let Err(e) = fs::create_dir_all(&dest) {
            w.err(format!("{}: {}", dest.display(), e));
        } else {
            let name = archive.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let r = if archive_kind(&name) == Some("zip") {
                zip_extract(&mut w, &archive, &dest)
            } else {
                {
                    let mut p = progress.lock().unwrap();
                    p.counting = false;
                    p.current = archive.display().to_string();
                    p.dest = dest.display().to_string();
                }
                match fsutil::command("tar").arg("-xf").arg(&archive).arg("-C").arg(&dest).output() {
                    Ok(o) if o.status.success() => Ok(()),
                    Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
                    Err(e) => Err(format!("não foi possível executar tar: {e}")),
                }
            };
            if let Err(e) = r {
                w.err(e);
            }
        }
        progress.lock().unwrap().finished = true;
        ctx.request_repaint();
    });
    job
}

fn zip_extract(w: &mut Worker, archive: &Path, dest: &Path) -> Result<(), String> {
    let f = fs::File::open(archive).map_err(|e| format!("{}: {}", archive.display(), e))?;
    let mut ar = zip::ZipArchive::new(f).map_err(|e| format!("{}: {}", archive.display(), e))?;
    {
        let mut total = 0u64;
        for i in 0..ar.len() {
            if let Ok(e) = ar.by_index(i) {
                total += e.size();
            }
        }
        let mut p = w.progress.lock().unwrap();
        p.total_bytes = total;
        p.total_files = ar.len() as u64;
        p.counting = false;
    }
    for i in 0..ar.len() {
        if w.cancelled() {
            break;
        }
        let mut entry = ar.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name() else {
            w.err(format!("{}: caminho inválido, ignorado", entry.name().unwrap_or_default()));
            continue;
        };
        let out = dest.join(rel);
        if entry.is_dir() {
            let _ = fs::create_dir_all(&out);
            w.progress.lock().unwrap().done_files += 1;
            continue;
        }
        if let Some(parent) = out.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::symlink_metadata(&out).is_ok() && !w.may_overwrite(archive, &out) {
            let mut p = w.progress.lock().unwrap();
            p.done_bytes += entry.size();
            p.done_files += 1;
            continue;
        }
        {
            let mut p = w.progress.lock().unwrap();
            p.current = entry.name().unwrap_or_default().to_string();
            p.dest = out.display().to_string();
            p.file_done = 0;
            p.file_total = entry.size();
        }
        let mut output = match fs::File::create(&out) {
            Ok(f) => f,
            Err(e) => {
                w.err(format!("{}: {}", out.display(), e));
                continue;
            }
        };
        match w.pump(&mut entry, &mut output, &out) {
            Ok(true) => {}
            Ok(false) => {
                drop(output);
                let _ = fs::remove_file(&out);
                continue;
            }
            Err(e) => {
                w.err(e);
                continue;
            }
        }
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&out, fs::Permissions::from_mode(mode & 0o7777));
        }
        w.progress.lock().unwrap().done_files += 1;
    }
    Ok(())
}


// ---------------------------------------------------------------------------
// Transferências e exclusões remotas via SCP / SSH

pub fn start_scp_transfer(
    kind: OpKind,
    sources: Vec<PathBuf>,
    src_ssh: Option<Arc<crate::ssh::SshSession>>,
    dest: String,
    dst_ssh: Option<Arc<crate::ssh::SshSession>>,
    ctx: egui::Context,
) -> Job {
    let title = match (&src_ssh, &dst_ssh, kind) {
        (None, Some(_), OpKind::Copy) => "Enviando via SCP",
        (None, Some(_), OpKind::Move) => "Movendo para servidor SCP",
        (Some(_), None, OpKind::Copy) => "Baixando via SCP",
        (Some(_), None, OpKind::Move) => "Movendo do servidor SCP",
        _ if kind == OpKind::Copy => "Copiando via SSH/SCP",
        _ => "Movendo via SSH/SCP",
    };
    let (mut job, progress, cancel) = Job::new(title);
    job.control = Control::Items;
    let (pause, skip) = (job.pause.clone(), job.skip.clone());
    let dest = if cfg!(windows) && dst_ssh.is_some() { dest.replace('\\', "/") } else { dest };

    std::thread::spawn(move || {
        let total_files = sources.len() as u64;
        let mut total_bytes = 0u64;
        if src_ssh.is_none() {
            for s in &sources {
                let mut f_cnt = 0u64;
                count(s, &mut total_bytes, &mut f_cnt);
            }
        }
        {
            let mut p = progress.lock().unwrap();
            p.total_files = total_files.max(1);
            p.total_bytes = total_bytes;
            p.counting = false;
        }
        ctx.request_repaint();

        for (idx, src) in sources.iter().enumerate() {
            while pause.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if skip.swap(false, Ordering::Relaxed) {
                progress.lock().unwrap().skipped += 1;
                continue;
            }

            let src_name = src
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| src.to_string_lossy().to_string());
            let item_bytes = if src_ssh.is_none() {
                fs::metadata(src).map(|m| m.len()).unwrap_or(0)
            } else {
                0
            };

            {
                let mut p = progress.lock().unwrap();
                p.current = src_name.clone();
                p.dest = dest.clone();
                p.file_done = 0;
                p.file_total = item_bytes;
            }
            ctx.request_repaint();

            let res = match (&src_ssh, &dst_ssh) {
                (None, Some(remote_dst)) => {
                    let r = remote_dst.scp_upload(src, &dest);
                    if r.is_ok() && kind == OpKind::Move {
                        let _ = if src.is_dir() { fs::remove_dir_all(src) } else { fs::remove_file(src) };
                    }
                    r
                }
                (Some(remote_src), None) => {
                    let local_target = crate::app::expand_tilde(&dest);
                    let _ = fs::create_dir_all(&local_target);
                    let r = remote_src.scp_download(src, &local_target);
                    if r.is_ok() && kind == OpKind::Move {
                        let _ = remote_src.delete_many(std::slice::from_ref(src));
                    }
                    r
                }
                (Some(rs), Some(rd)) => {
                    if rs.profile == rd.profile {
                        let from_s = crate::ssh::to_posix_str(src);
                        let cmd = if kind == OpKind::Copy {
                            format!(
                                "cp -Rp -- {} {}",
                                crate::ssh::posix_quote(&from_s),
                                crate::ssh::posix_quote(&dest)
                            )
                        } else {
                            format!(
                                "mv -f -- {} {}",
                                crate::ssh::posix_quote(&from_s),
                                crate::ssh::posix_quote(&dest)
                            )
                        };
                        rs.exec_remote(&cmd, None).map(|_| ())
                    } else {
                        let stage = std::env::temp_dir().join(format!("mrc-scp-relay-{}-{idx}", std::process::id()));
                        let _ = fs::create_dir_all(&stage);
                        let r = rs.scp_download(src, &stage).and_then(|_| {
                            let staged_item = stage.join(&src_name);
                            rd.scp_upload(&staged_item, &dest)
                        });
                        if r.is_ok() && kind == OpKind::Move {
                            let _ = rs.delete_many(std::slice::from_ref(src));
                        }
                        let _ = fs::remove_dir_all(&stage);
                        r
                    }
                }
                (None, None) => Ok(()),
            };

            let mut p = progress.lock().unwrap();
            if let Err(e) = res {
                p.errors.push(format!("{src_name}: {e}"));
            } else {
                p.done_files = (idx + 1) as u64;
                p.done_bytes = p.done_bytes.saturating_add(item_bytes);
                p.file_done = item_bytes;
            }
            drop(p);
            ctx.request_repaint();
        }

        progress.lock().unwrap().finished = true;
        ctx.request_repaint();
    });

    job
}

pub fn start_remote_delete(
    sess: Arc<crate::ssh::SshSession>,
    items: Vec<PathBuf>,
    ctx: egui::Context,
) -> Job {
    let (mut job, progress, cancel) = Job::new("Apagando no servidor SSH");
    job.control = Control::Fixed;
    std::thread::spawn(move || {
        {
            let mut p = progress.lock().unwrap();
            p.total_files = items.len() as u64;
            p.counting = false;
        }
        ctx.request_repaint();
        for (i, item) in items.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let nm = item
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| item.to_string_lossy().to_string());
            {
                let mut p = progress.lock().unwrap();
                p.current = nm.clone();
            }
            ctx.request_repaint();
            if let Err(e) = sess.delete_many(std::slice::from_ref(item)) {
                progress.lock().unwrap().errors.push(format!("{nm}: {e}"));
            } else {
                progress.lock().unwrap().done_files = (i + 1) as u64;
            }
            ctx.request_repaint();
        }
        progress.lock().unwrap().finished = true;
        ctx.request_repaint();
    });
    job
}
