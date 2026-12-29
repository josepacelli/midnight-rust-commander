//! Estado principal do aplicativo, teclado e ações.

use crate::archive::{self, VIEW_MAX};
use crate::config::{Config, UserMenuItem};
use crate::fsutil::{self, Entry};
use crate::jobs::{self, CmdJob, FindJob, Job, OpKind, Overwrite};
use crate::panel::{ListMode, Panel, SortBy};
use crate::theme::{Theme, ThemeKind};
use crate::viewer::Viewer;
use eframe::egui::{self, Key, Modifiers};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Action {
    OpenPlace(usize, PathBuf),
    Help,
    UserMenu,
    View,
    Edit,
    Copy,
    Move,
    Mkdir,
    Delete,
    PullDown,
    Quit,
    NewFile,
    RenameHere,
    Chmod,
    Symlink,
    OpenDefault,
    SelectGroup,
    UnselectGroup,
    InvertSelection,
    FindFile,
    QuickCd,
    Hotlist,
    AddHotlist(usize),
    DirHistory,
    CmdHistory,
    Compare,
    Swap,
    SameDir,
    Reload,
    ToggleHidden,
    ShowOutput,
    DirSizes,
    OpenTerminal,
    CopyPath,
    Config,
    SaveSetup,
    About,
    CheckUpdates,
    SetMode(usize, ListMode),
    SortDialog(usize),
    Filter(usize),
    Rescan(usize),
    SetTheme(ThemeKind),
    ToggleMark,
    SelectAll,
    UnselectAll,
    Compress,
    Extract,
    Reveal,
    Duplicate,
    ShowInfo,
    Open,
    SshConnect(usize),
    SshDisconnect(usize),
}

/// Arrastar arquivos entre painéis.
pub struct DragState {
    pub from: usize,
    pub items: Vec<PathBuf>,
    pub label: String,
}

/// Geometria de um painel no último quadro (para cliques, arrastar e soltar).
#[derive(Clone, Copy)]
pub struct PanelGeom {
    pub rect: egui::Rect,
    pub list: egui::Rect,
    pub row_h: f32,
    pub rows: usize,
    pub cols: usize,
}

impl Default for PanelGeom {
    fn default() -> Self {
        PanelGeom { rect: egui::Rect::NOTHING, list: egui::Rect::NOTHING, row_h: 20.0, rows: 0, cols: 1 }
    }
}

pub enum Screen {
    Panels,
    Viewer(Box<Viewer>),
    Editor(Box<Editor>),
    Output,
}

pub struct Editor {
    pub path: PathBuf,
    pub ssh: Option<Arc<crate::ssh::SshSession>>,
    pub text: String,
    pub original: String,
    pub status: Option<String>,
    pub search: String,
    pub search_open: bool,
    pub search_focus: bool,
    pub confirm_quit: bool,
    pub line: usize,
    pub col: usize,
    pub pending_select: Option<(usize, usize)>,
}

impl Editor {
    pub fn modified(&self) -> bool {
        self.text != self.original
    }
}

pub struct FindDialog {
    pub start: String,
    pub pattern: String,
    pub content: String,
    pub case: bool,
    pub hidden: bool,
    pub job: Option<FindJob>,
    pub sel: Option<usize>,
}

pub struct SshConnectDialog {
    pub side: usize,
    pub selected: Option<usize>,
    pub profile: crate::ssh::SshProfile,
    pub port_text: String,
    pub password: String,
    pub discovered: Vec<crate::ssh::SshProfile>,
    pub error: Option<String>,
    pub connecting: Option<
        Arc<
            Mutex<
                Option<
                    Result<
                        (
                            crate::ssh::SshSession,
                            String,
                            Vec<Entry>,
                            Option<(u64, u64)>,
                        ),
                        String,
                    >,
                >,
            >,
        >,
    >,
}

pub enum ArchiveResult {
    Folder(usize, PathBuf, Arc<archive::Archive>),
    Preview(PathBuf, Vec<u8>, u64),
}

pub enum Modal {
    None,
    Help,
    About,
    Update { tag: String, url: String },
    Message { title: String, text: String, error: bool },
    ConfirmDelete { items: Vec<PathBuf>, to_trash: bool },
    ConfirmQuit,
    CopyMove {
        kind: OpKind,
        items: Vec<PathBuf>,
        src_ssh: Option<Arc<crate::ssh::SshSession>>,
        dest: String,
        dst_ssh: Option<Arc<crate::ssh::SshSession>>,
        mode: Overwrite,
    },
    Mkdir { name: String },
    NewFile { name: String },
    Rename { from: PathBuf, name: String },
    Pattern { select: bool, pattern: String, dirs: bool },
    Find(Box<FindDialog>),
    Hotlist { sel: usize },
    DirHistory { sel: usize },
    CmdHistory { sel: usize },
    Chmod { items: Vec<PathBuf>, mode: u32, readonly: bool },
    Symlink { target: String, link: String },
    UserMenu { sel: usize, editing: Option<(Option<usize>, UserMenuItem)> },
    Sort { side: usize, sort: SortBy, reverse: bool },
    Filter { side: usize, pattern: String },
    QuickCd { path: String },
    Config,
    Compress { items: Vec<PathBuf>, name: String, dest: String, format: jobs::ArchiveFormat },
    Extract { archive: PathBuf, dest: String, mode: Overwrite },
    ArchiveLoad { rx: std::sync::mpsc::Receiver<Result<ArchiveResult, String>>, cancel: Arc<AtomicBool> },
    SshConnect(Box<SshConnectDialog>),
}

impl Modal {
    pub fn is_none(&self) -> bool {
        matches!(self, Modal::None)
    }
}

pub struct DirSizeJob {
    pub side: usize,
    pub results: Arc<Mutex<Vec<(PathBuf, u64)>>>,
    pub cancel: Arc<AtomicBool>,
    pub expected: usize,
}

impl Drop for DirSizeJob {
    fn drop(&mut self) {
        self.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

pub struct App {
    pub cfg: Config,
    pub theme: Theme,
    pub panels: [Panel; 2],
    pub active: usize,
    pub screen: Screen,
    pub modal: Modal,
    pub modal_new: bool,
    pub cmdline: String,
    pub output_log: String,
    pub output_scroll_to_end: bool,
    pub cmd_job: Option<CmdJob>,
    pub hist_nav: Option<usize>,
    pub job: Option<Job>,
    pub job_bg: bool,
    /// Opção "iniciar em segundo plano" do diálogo aberto.
    pub start_bg: bool,
    /// Aguardando confirmação para cancelar a operação.
    pub confirm_cancel: bool,
    /// Destino do conflito cujo botão "Pular" já recebeu o foco.
    pub conflict_focus: Option<PathBuf>,
    pub drag: Option<DragState>,
    pub geom: [PanelGeom; 2],
    pub job_from: Option<usize>,
    pub dirsize: Option<DirSizeJob>,
    pub menu: Option<(usize, usize)>,
    pub menu_opened_frame: u64,
    pub pending_esc: bool,
    pub pending_ctrl_x: bool,
    pub page_rows: [usize; 2],
    pub view_dims: (usize, usize),
    pub last_title: String,
    pub qv_cache: Option<(PathBuf, Vec<String>)>,
    pub hint_index: usize,
    pub hint_time: f64,
    pub screenshot: Option<PathBuf>,
    /// Verificação de versão em andamento; o `bool` indica se foi pedida pelo usuário.
    pub update_rx: Option<(std::sync::mpsc::Receiver<Result<crate::updates::ReleaseInfo, String>>, bool)>,
    pub frame: u64,
    pub shot_requested: bool,
    pub flash: Option<(String, f64)>,
    #[cfg_attr(windows, allow(dead_code))] // o prompt do Windows é só o caminho
    pub user: String,
    #[cfg_attr(windows, allow(dead_code))] // o prompt do Windows é só o caminho
    pub host: String,
    pub side_search: String,
    /// Posição x de cada título de menu (temas gráficos), para alinhar o menu suspenso.
    pub menu_x: [f32; 5],
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>) -> App {
        #[cfg(windows)]
        {
            use eframe::egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
            let dir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
            if let Ok(bytes) = std::fs::read(dir.join("Fonts\\segoeui.ttf")) {
                cc.egui_ctx.add_font(FontInsert::new(
                    "Segoe UI",
                    egui::FontData::from_owned(bytes),
                    vec![InsertFontFamily { family: egui::FontFamily::Proportional, priority: FontPriority::Highest }],
                ));
            }
        }
        let mut app = App::with_ctx(&cc.egui_ctx, screenshot);
        if app.screenshot.is_none() && app.cfg.check_updates {
            app.start_update_check(false);
        }
        app
    }

    pub fn with_ctx(egui_ctx: &egui::Context, screenshot: Option<PathBuf>) -> App {
        let cfg = if screenshot.is_some() { Config::default() } else { Config::load() };
        let home = fsutil::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let cwd = std::env::current_dir().ok().filter(|p| p != Path::new("/"));
        let pick = |p: &Option<PathBuf>, dflt: PathBuf| -> PathBuf {
            match p {
                Some(p) if p.is_dir() => p.clone(),
                _ => dflt,
            }
        };
        let (left_path, right_path) = if screenshot.is_some() {
            #[cfg(target_os = "macos")]
            let right = PathBuf::from("/Applications");
            #[cfg(windows)]
            let right = PathBuf::from("C:\\");
            #[cfg(all(unix, not(target_os = "macos")))]
            let right = PathBuf::from("/usr");
            (home.clone(), right)
        } else {
            (pick(&cfg.left.path, cwd.clone().unwrap_or(home.clone())), pick(&cfg.right.path, home.clone()))
        };
        let mk = |path: PathBuf, pc: &crate::config::PanelConfig| {
            let mut p = Panel::new(path);
            p.sort = pc.sort;
            p.reverse = pc.reverse;
            p.mode = if matches!(pc.mode, ListMode::Info | ListMode::QuickView) { ListMode::Full } else { pc.mode };
            p.show_hidden = cfg.show_hidden;
            p.reload();
            p
        };
        let left = mk(left_path, &cfg.left);
        let right = mk(right_path, &cfg.right);
        let theme = Theme::get(cfg.theme);
        theme.apply(egui_ctx, cfg.theme);
        let mut app = App {
            theme,
            panels: [left, right],
            active: 0,
            screen: Screen::Panels,
            modal: Modal::None,
            modal_new: false,
            cmdline: String::new(),
            output_log: String::new(),
            output_scroll_to_end: false,
            cmd_job: None,
            hist_nav: None,
            job: None,
            job_from: None,
            job_bg: false,
            start_bg: false,
            confirm_cancel: false,
            conflict_focus: None,
            drag: None,
            geom: [PanelGeom::default(); 2],
            dirsize: None,
            menu: None,
            menu_opened_frame: 0,
            pending_esc: false,
            pending_ctrl_x: false,
            page_rows: [20, 20],
            view_dims: (80, 30),
            last_title: String::new(),
            qv_cache: None,
            hint_index: 0,
            hint_time: 0.0,
            screenshot,
            update_rx: None,
            frame: 0,
            shot_requested: false,
            flash: None,
            user: fsutil::user_name(),
            host: fsutil::host_name(),
            side_search: String::new(),
            menu_x: [0.0; 5],
            cfg,
        };
        app.apply_font_size(egui_ctx);
        app
    }

    pub fn apply_font_size(&mut self, ctx: &egui::Context) {
        let fs = self.cfg.font_size.clamp(10.0, 24.0);
        let modern = self.cfg.theme.is_graphical();
        ctx.all_styles_mut(|s| {
            let body = if modern { egui::FontId::proportional(fs) } else { egui::FontId::monospace(fs) };
            s.text_styles.insert(egui::TextStyle::Body, body.clone());
            s.text_styles.insert(egui::TextStyle::Button, body);
            s.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(if modern { fs - 1.0 } else { fs }));
            s.text_styles.insert(
                egui::TextStyle::Heading,
                if modern { egui::FontId::proportional(fs + 5.0) } else { egui::FontId::monospace(fs + 2.0) },
            );
        });
    }

    pub fn set_theme(&mut self, ctx: &egui::Context, kind: ThemeKind) {
        self.cfg.theme = kind;
        self.theme = Theme::get(kind);
        self.theme.apply(ctx, kind);
        self.apply_font_size(ctx);
    }

    pub fn other(&self) -> usize {
        1 - self.active
    }

    pub fn act(&mut self) -> &mut Panel {
        &mut self.panels[self.active]
    }

    pub fn open_modal(&mut self, m: Modal) {
        self.modal = m;
        self.modal_new = true;
        self.start_bg = false;
        self.menu = None;
    }

    pub fn message(&mut self, title: &str, text: impl Into<String>, error: bool) {
        self.open_modal(Modal::Message { title: title.into(), text: text.into(), error });
    }

    pub fn flash(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        let t = ctx.input(|i| i.time);
        self.flash = Some((text.into(), t + 3.0));
    }

    pub fn reload_both(&mut self) {
        self.panels[0].reload();
        self.panels[1].reload();
    }

    // -----------------------------------------------------------------------
    // Ações

    pub fn run_action(&mut self, ctx: &egui::Context, a: Action) {
        self.menu = None;
        let writes = matches!(
            a,
            Action::Edit | Action::Move | Action::Mkdir | Action::NewFile | Action::Delete | Action::RenameHere
                | Action::Chmod | Action::Symlink | Action::Duplicate | Action::Compress | Action::Extract
                | Action::OpenDefault | Action::Reveal | Action::DirSizes
        );
        if writes && self.panels[self.active].archive.is_some() {
            self.read_only_message();
            return;
        }
        match a {
            Action::OpenPlace(side, path) => self.open_place(side, path),
            Action::Help => self.open_modal(Modal::Help),
            Action::About => self.open_modal(Modal::About),
            Action::CheckUpdates => self.start_update_check(true),
            Action::UserMenu => self.open_modal(Modal::UserMenu { sel: 0, editing: None }),
            Action::View => self.do_view(),
            Action::Edit => self.do_edit(),
            Action::Copy | Action::Move => {
                let items: Vec<PathBuf> = self.panels[self.active].selection().into_iter().map(|e| e.path).collect();
                if items.is_empty() {
                    return;
                }
                let other = self.other();
                let src_ssh = self.panels[self.active].ssh.clone();
                let dst_ssh = self.panels[other].ssh.clone();
                let from_archive = self.panels[self.active].archive.is_some();
                if self.panels[other].archive.is_some() && !from_archive {
                    self.read_only_message();
                    return;
                }
                if from_archive && dst_ssh.is_some() {
                    self.message("Somente leitura", "Extraia primeiro para uma pasta local e depois envie ao servidor.", true);
                    return;
                }
                // de um compactado para outro: sugere a pasta real
                let dest = if from_archive { self.panels[other].real_dir() } else { self.panels[other].path.clone() };
                let dest = dest.to_string_lossy().to_string();
                let kind = if a == Action::Copy { OpKind::Copy } else { OpKind::Move };
                let mode = if self.cfg.confirm_overwrite { Overwrite::Ask } else { Overwrite::All };
                self.open_modal(Modal::CopyMove { kind, items, src_ssh, dest, dst_ssh, mode });
            }
            Action::RenameHere => {
                if let Some(e) = self.panels[self.active].current().cloned() {
                    if !e.is_parent {
                        self.open_modal(Modal::Rename { from: e.path.clone(), name: e.name.clone() });
                    }
                }
            }
            Action::Mkdir => self.open_modal(Modal::Mkdir { name: String::new() }),
            Action::NewFile => self.open_modal(Modal::NewFile { name: String::new() }),
            Action::Delete => {
                let items: Vec<PathBuf> = self.panels[self.active].selection().into_iter().map(|e| e.path).collect();
                if items.is_empty() {
                    return;
                }
                if self.cfg.confirm_delete {
                    self.open_modal(Modal::ConfirmDelete { items, to_trash: self.cfg.use_trash });
                } else {
                    self.start_delete(ctx, items, self.cfg.use_trash);
                }
            }
            Action::PullDown => {
                self.menu = Some((if self.active == 0 { 0 } else { 4 }, 0));
                self.menu_opened_frame = self.frame;
            }
            Action::Quit => {
                if self.cfg.confirm_exit {
                    self.open_modal(Modal::ConfirmQuit);
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Action::Chmod => {
                let sel = self.panels[self.active].selection();
                if let Some(first) = sel.first() {
                    let readonly = if self.panels[self.active].is_remote() {
                        false
                    } else {
                        std::fs::metadata(&first.path).map(|m| m.permissions().readonly()).unwrap_or(false)
                    };
                    let mode = first.mode & 0o7777;
                    self.open_modal(Modal::Chmod { items: sel.iter().map(|e| e.path.clone()).collect(), mode, readonly });
                }
            }
            Action::Symlink => {
                if let Some(e) = self.panels[self.active].current().cloned() {
                    if !e.is_parent {
                        let link = self.panels[self.other()].path.join(&e.name);
                        self.open_modal(Modal::Symlink {
                            target: e.path.to_string_lossy().to_string(),
                            link: link.to_string_lossy().to_string(),
                        });
                    }
                }
            }
            Action::OpenDefault => {
                if let Some(e) = self.panels[self.active].current().cloned() {
                    if let Err(err) = fsutil::open_default(&e.path) {
                        self.message("Erro", format!("Não foi possível abrir: {err}"), true);
                    }
                }
            }
            Action::SelectGroup => self.open_modal(Modal::Pattern { select: true, pattern: "*".into(), dirs: true }),
            Action::UnselectGroup => self.open_modal(Modal::Pattern { select: false, pattern: "*".into(), dirs: true }),
            Action::InvertSelection => self.act().invert_marks(),
            Action::FindFile => {
                let start = self.panels[self.active].path.to_string_lossy().to_string();
                self.open_modal(Modal::Find(Box::new(FindDialog {
                    start,
                    pattern: "*".into(),
                    content: String::new(),
                    case: false,
                    hidden: false,
                    job: None,
                    sel: None,
                })));
            }
            Action::QuickCd => self.open_modal(Modal::QuickCd { path: String::new() }),
            Action::Hotlist => self.open_modal(Modal::Hotlist { sel: 0 }),
            Action::AddHotlist(side) => {
                let p = self.panels[side].real_dir();
                if !self.cfg.hotlist.contains(&p) {
                    self.cfg.hotlist.push(p.clone());
                }
                self.flash(ctx, format!("Adicionado aos favoritos: {}", fsutil::tilde(&p)));
            }
            Action::DirHistory => {
                let sel = self.panels[self.active].hist_pos;
                self.open_modal(Modal::DirHistory { sel });
            }
            Action::CmdHistory => {
                let n = self.cfg.cmd_history.len();
                self.open_modal(Modal::CmdHistory { sel: n.saturating_sub(1) });
            }
            Action::Compare => self.compare_dirs(),
            Action::Swap => {
                self.panels.swap(0, 1);
                self.active = self.other();
            }
            Action::SameDir => {
                let p = self.panels[self.active].path.clone();
                let o = self.other();
                self.panels[o].chdir(p);
            }
            Action::Reload => {
                self.reload_both();
                self.flash(ctx, "Painéis atualizados");
            }
            Action::ToggleHidden => {
                self.cfg.show_hidden = !self.cfg.show_hidden;
                for p in self.panels.iter_mut() {
                    p.show_hidden = self.cfg.show_hidden;
                    p.reload();
                }
                let msg = if self.cfg.show_hidden { "Mostrando arquivos ocultos" } else { "Ocultando arquivos ocultos" };
                self.flash(ctx, msg);
            }
            Action::ShowOutput => {
                self.screen = match self.screen {
                    Screen::Output => Screen::Panels,
                    _ => {
                        self.output_scroll_to_end = true;
                        Screen::Output
                    }
                }
            }
            Action::DirSizes => self.start_dir_sizes(ctx),
            Action::OpenTerminal => {
                let p = self.panels[self.active].real_dir();
                if let Err(e) = fsutil::open_terminal(&p) {
                    self.message("Erro", format!("Não foi possível abrir o terminal: {e}"), true);
                }
            }
            Action::CopyPath => {
                let sel = self.panels[self.active].selection();
                let text = if sel.is_empty() {
                    self.panels[self.active].path.to_string_lossy().to_string()
                } else {
                    sel.iter().map(|e| e.path.to_string_lossy().to_string()).collect::<Vec<_>>().join("\n")
                };
                ctx.copy_text(text);
                self.flash(ctx, "Caminho copiado para a área de transferência");
            }
            Action::Config => self.open_modal(Modal::Config),
            Action::SaveSetup => {
                self.store_panel_config();
                match self.cfg.save() {
                    Ok(_) => self.flash(ctx, "Configuração salva"),
                    Err(e) => self.message("Erro", format!("Não foi possível salvar: {e}"), true),
                }
            }
            Action::SetMode(side, mode) => {
                self.panels[side].mode = mode;
                if matches!(mode, ListMode::Info | ListMode::QuickView) {
                    self.active = 1 - side;
                    if matches!(self.panels[self.active].mode, ListMode::Info | ListMode::QuickView) {
                        self.panels[self.active].mode = ListMode::Full;
                    }
                }
            }
            Action::SortDialog(side) => {
                let p = &self.panels[side];
                self.open_modal(Modal::Sort { side, sort: p.sort, reverse: p.reverse });
            }
            Action::Filter(side) => {
                let pattern = self.panels[side].filter.clone();
                self.open_modal(Modal::Filter { side, pattern });
            }
            Action::Rescan(side) => self.panels[side].reload(),
            Action::SetTheme(k) => self.set_theme(ctx, k),
            Action::ToggleMark => {
                let a = self.active;
                if self.panels[a].entries.first().map(|e| e.is_parent).unwrap_or(false)
                    && self.panels[a].cursor == 0
                    && self.panels[a].entries.len() > 1
                {
                    self.panels[a].cursor = 1;
                }
                self.panels[a].toggle_mark_current();
            }
            Action::SelectAll => self.act().mark_all(),
            Action::UnselectAll => self.act().marked.clear(),
            Action::Compress => {
                if self.panels[self.active].is_remote() {
                    self.message("Compactar", "Copie os itens para uma pasta local antes de compactar.", true);
                    return;
                }
                let sel = self.panels[self.active].selection();
                if sel.is_empty() {
                    return;
                }
                let base = if sel.len() == 1 {
                    jobs::archive_stem(&sel[0].name)
                } else {
                    self.panels[self.active].path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "arquivos".into())
                };
                let dest = self.panels[self.active].path.to_string_lossy().to_string();
                self.open_modal(Modal::Compress {
                    items: sel.into_iter().map(|e| e.path).collect(),
                    name: format!("{base}.zip"),
                    dest,
                    format: jobs::ArchiveFormat::Zip,
                });
            }
            Action::Extract => {
                if self.panels[self.active].is_remote() {
                    self.message("Extrair", "Copie o arquivo para uma pasta local antes de extrair.", true);
                    return;
                }
                let Some(e) = self.panels[self.active].current().cloned() else { return };
                let format = jobs::archive_kind(&e.name);
                if e.is_dir || format.is_none() {
                    self.message("Extrair", "Escolha ZIP, JAR, RAR, 7Z, TAR, TAR.GZ, TAR.XZ, TAR.BZ2 ou GZIP.", true);
                    return;
                }
                let mut dest = self.panels[self.active].path.clone();
                if format != Some(jobs::ArchiveFormat::Gzip) { dest.push(jobs::archive_stem(&e.name)); }
                let mode = if self.cfg.confirm_overwrite { Overwrite::Ask } else { Overwrite::All };
                self.open_modal(Modal::Extract { archive: e.path.clone(), dest: dest.to_string_lossy().to_string(), mode });
            }
            Action::Reveal => {
                if let Some(e) = self.panels[self.active].current().cloned() {
                    #[cfg(target_os = "macos")]
                    let r = std::process::Command::new("open").arg("-R").arg(&e.path).spawn().map(|_| ());
                    #[cfg(windows)]
                    let r = {
                        use std::os::windows::process::CommandExt;
                        // argumento cru: com espaços, o Rust citaria "/select," junto
                        std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", e.path.display())).spawn().map(|_| ())
                    };
                    #[cfg(all(unix, not(target_os = "macos")))]
                    let r = fsutil::open_default(e.path.parent().unwrap_or(&e.path));
                    if let Err(err) = r {
                        self.message("Erro", err.to_string(), true);
                    }
                }
            }
            Action::Duplicate => {
                let sel = self.panels[self.active].selection();
                if sel.len() == 1 {
                    let e = &sel[0];
                    let (stem, ext) = match e.name.rfind('.') {
                        Some(i) if i > 0 && !e.is_dir => (e.name[..i].to_string(), e.name[i..].to_string()),
                        _ => (e.name.clone(), String::new()),
                    };
                    let dest = self.panels[self.active].path.join(format!("{stem} cópia{ext}"));
                    let mode = Overwrite::Ask;
                    let side_ssh = self.panels[self.active].ssh.clone();
                    self.open_modal(Modal::CopyMove {
                        kind: OpKind::Copy,
                        items: vec![e.path.clone()],
                        src_ssh: side_ssh.clone(),
                        dest: dest.to_string_lossy().to_string(),
                        dst_ssh: side_ssh,
                        mode,
                    });
                }
            }
            Action::Open => self.enter_current(),
            Action::ShowInfo => {
                let o = self.other();
                self.panels[o].mode = if self.panels[o].mode == ListMode::Info { ListMode::Full } else { ListMode::Info };
            }
            Action::SshConnect(side) => self.open_ssh_dialog(side),
            Action::SshDisconnect(side) => {
                self.panels[side].disconnect_ssh();
                self.flash(ctx, "Desconectado da sessão SSH");
            }
        }
    }

    pub fn open_ssh_dialog(&mut self, side: usize) {
        let discovered = crate::ssh::discover_ssh_config_hosts();
        let initial = self
            .panels[side]
            .ssh
            .as_ref()
            .map(|s| s.profile.clone())
            .or_else(|| self.cfg.ssh_profiles.first().cloned())
            .or_else(|| discovered.first().cloned())
            .unwrap_or_default();
        let port_text = initial.port.to_string();
        self.open_modal(Modal::SshConnect(Box::new(SshConnectDialog {
            side,
            selected: if !self.cfg.ssh_profiles.is_empty() { Some(0) } else { None },
            profile: initial,
            port_text,
            password: String::new(),
            discovered,
            error: None,
            connecting: None,
        })));
    }

    pub fn store_panel_config(&mut self) {
        for (i, pc) in [&mut self.cfg.left, &mut self.cfg.right].into_iter().enumerate() {
            let p = &self.panels[i];
            pc.path = Some(if p.is_remote() { p.local_fallback.clone() } else { p.real_dir() });
            pc.sort = p.sort;
            pc.reverse = p.reverse;
            pc.mode = p.mode;
        }
    }

    fn do_view(&mut self) {
        let Some(e) = self.panels[self.active].current().cloned() else { return };
        if e.is_dir {
            self.enter(&e);
            return;
        }
        if self.panels[self.active].archive.is_some() {
            self.view_archived(&e.path);
            return;
        }
        if let Some(sess) = self.panels[self.active].ssh.clone() {
            const REMOTE_MAX: usize = 16 * 1024 * 1024;
            match sess.read_file(&e.path, REMOTE_MAX) {
                Ok(bytes) => {
                    let trunc = (e.size as usize) > bytes.len();
                    let v = Viewer::from_bytes(e.path.clone(), bytes, e.size, trunc);
                    self.screen = Screen::Viewer(Box::new(v));
                }
                Err(err) => self.message("Erro SSH", format!("Não foi possível ler {}:\n{}", e.name, err), true),
            }
            return;
        }
        if self.cfg.external_viewer {
            let _ = fsutil::open_default(&e.path);
            return;
        }
        match Viewer::open(e.path.clone()) {
            Ok(v) => self.screen = Screen::Viewer(Box::new(v)),
            Err(err) => self.message("Erro", format!("Não foi possível abrir {}:\n{}", e.name, err), true),
        }
    }

    pub fn read_only_message(&mut self) {
        self.message("Somente leitura", "Arquivos compactados são somente leitura. Para alterar algo, copie (F5) para uma pasta local.", true);
    }

    fn load_archive(&mut self, work: impl FnOnce(&dyn Fn() -> std::io::Result<()>) -> Result<ArchiveResult, String> + Send + 'static) {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = work(&|| {
                if flag.load(std::sync::atomic::Ordering::Relaxed) {
                    Err(std::io::Error::other("Leitura cancelada"))
                } else { Ok(()) }
            });
            let _ = tx.send(result);
        });
        self.open_modal(Modal::ArchiveLoad { rx, cancel });
    }

    pub fn open_place(&mut self, side: usize, path: PathBuf) {
        let panel = &self.panels[side];
        if !panel.is_remote() {
            let target = crate::panel::normalize(&panel.path.join(&path));
            if let Some(file) = archive::containing_file(&target)
                && jobs::archive_kind(&file.to_string_lossy()) != Some(jobs::ArchiveFormat::Zip)
                && !panel.archive.as_ref().is_some_and(|a| a.file == file && !a.is_stale()) {
                let file = file.to_path_buf();
                self.load_archive(move |check| {
                    let arc = archive::Archive::open_checked(&file, check)?;
                    Ok(ArchiveResult::Folder(side, target, Arc::new(arc)))
                });
                return;
            }
        }
        self.enter_place(side, path);
    }

    fn enter_place(&mut self, side: usize, path: PathBuf) {
        let panel = &mut self.panels[side];
        if panel.chdir(path) {
            self.active = side;
            if matches!(panel.mode, ListMode::QuickView | ListMode::Info) { panel.mode = ListMode::Full; }
        } else {
            let err = panel.error.take().unwrap_or_default();
            self.message("Abrir pasta", err, true);
        }
    }

    pub fn finish_archive_load(&mut self, result: Result<ArchiveResult, String>) {
        match result {
            Ok(ArchiveResult::Folder(side, path, arc)) => {
                if arc.is_stale() || !arc.inner(&path).is_some_and(|i| arc.is_dir(&i)) {
                    self.message("Abrir pasta", "O arquivo mudou ou a pasta não existe.", true);
                    return;
                }
                self.panels[side].archive = Some(arc);
                self.enter_place(side, path);
            }
            Ok(ArchiveResult::Preview(path, bytes, size)) => {
                let truncated = size > bytes.len() as u64;
                self.screen = Screen::Viewer(Box::new(Viewer::from_bytes(path, bytes, size, truncated)));
            }
            Err(e) => self.message("Arquivo compactado", e, true),
        }
    }

    /// F3/Enter num membro do arquivo compactado aberto no painel ativo.
    pub fn view_archived(&mut self, path: &Path) {
        let Some(arc) = self.panels[self.active].archive.clone() else { return };
        let inner = arc.inner(path).unwrap_or_default();
        let size = arc.members.get(&inner).map_or(0, |m| m.size);
        let path = path.to_path_buf();
        if jobs::archive_kind(&arc.file.to_string_lossy()) == Some(jobs::ArchiveFormat::Zip) {
            self.finish_archive_load(arc.read_head(&inner, VIEW_MAX).map(|bytes| ArchiveResult::Preview(path, bytes, size)));
        } else {
            self.load_archive(move |check| {
                let bytes = arc.read_head_checked(&inner, VIEW_MAX, check)?;
                Ok(ArchiveResult::Preview(path, bytes, size))
            });
        }
    }

    fn do_edit(&mut self) {
        let Some(e) = self.panels[self.active].current().cloned() else { return };
        if e.is_dir {
            return;
        }
        let ssh = self.panels[self.active].ssh.clone();
        self.edit_path_with_ssh(e.path.clone(), ssh, true);
    }

    pub fn edit_path(&mut self, path: PathBuf) {
        let ssh = self.panels[self.active].ssh.clone();
        self.edit_path_with_ssh(path, ssh, false);
    }

    pub fn edit_path_with_ssh(&mut self, path: PathBuf, ssh: Option<Arc<crate::ssh::SshSession>>, exists_hint: bool) {
        if ssh.is_none() && archive::is_inside(&path) {
            self.read_only_message();
            return;
        }
        if let Some(sess) = ssh {
            let text = if exists_hint {
                match sess.read_file(&path, 20 * 1024 * 1024) {
                    Ok(b) => {
                        if b[..b.len().min(8192)].contains(&0) {
                            self.message("Editar", "Este parece ser um arquivo binário. Use F3 (visualizar).", true);
                            return;
                        }
                        String::from_utf8_lossy(&b).to_string()
                    }
                    Err(err) => {
                        self.message("Erro SSH", format!("Não foi possível ler arquivo remoto:\n{err}"), true);
                        return;
                    }
                }
            } else {
                String::new()
            };
            self.screen = Screen::Editor(Box::new(Editor {
                path,
                ssh: Some(sess),
                original: text.clone(),
                text,
                status: None,
                search: String::new(),
                search_open: false,
                search_focus: false,
                confirm_quit: false,
                line: 1,
                col: 1,
                pending_select: None,
            }));
            return;
        }
        if self.cfg.external_editor {
            if !path.exists() {
                let _ = std::fs::write(&path, "");
            }
            if let Err(err) = fsutil::open_text_editor(&path) {
                self.message("Erro", format!("Não foi possível abrir o editor: {err}"), true);
            }
            self.reload_both();
            return;
        }
        let text = if path.exists() {
            match std::fs::read(&path) {
                Ok(b) => {
                    if b.len() > 20 * 1024 * 1024 {
                        self.message("Editar", "Arquivo grande demais para o editor interno (limite de 20 MB).", true);
                        return;
                    }
                    if b[..b.len().min(8192)].contains(&0) {
                        self.message("Editar", "Este parece ser um arquivo binário. Use F3 (visualizar, modo hexadecimal).", true);
                        return;
                    }
                    String::from_utf8_lossy(&b).to_string()
                }
                Err(err) => {
                    self.message("Erro", format!("Não foi possível ler: {err}"), true);
                    return;
                }
            }
        } else {
            String::new()
        };
        self.screen = Screen::Editor(Box::new(Editor {
            path,
            ssh: None,
            original: text.clone(),
            text,
            status: None,
            search: String::new(),
            search_open: false,
            search_focus: false,
            confirm_quit: false,
            line: 1,
            col: 1,
            pending_select: None,
        }));
    }

    pub fn enter(&mut self, e: &Entry) {
        if e.is_dir {
            let target = e.path.clone();
            self.act().chdir(target);
        } else if self.panels[self.active].is_remote() || self.panels[self.active].archive.is_some() {
            self.do_view();
        } else if archive::is_archive_name(&e.path) {
            self.open_place(self.active, e.path.clone());
        } else if let Err(err) = fsutil::open_default(&e.path) {
            self.message("Erro", format!("Não foi possível abrir: {err}"), true);
        }
    }

    pub fn enter_current(&mut self, ) {
        if let Some(e) = self.panels[self.active].current().cloned() {
            self.enter(&e);
        }
    }

    pub fn start_copy_move(&mut self, ctx: &egui::Context, kind: OpKind, items: Vec<PathBuf>, dest: String, mode: Overwrite) {
        let src_ssh = self.panels[self.active].ssh.clone();
        let dst_ssh = self.panels[self.other()].ssh.clone();
        self.start_copy_move_endpoints(ctx, kind, items, src_ssh, dest, dst_ssh, mode);
    }

    pub fn start_copy_move_endpoints(
        &mut self,
        ctx: &egui::Context,
        kind: OpKind,
        items: Vec<PathBuf>,
        src_ssh: Option<Arc<crate::ssh::SshSession>>,
        dest: String,
        dst_ssh: Option<Arc<crate::ssh::SshSession>>,
        mode: Overwrite,
    ) {
        if self.job_busy() {
            return;
        }
        let from_archive = self.panels[self.active].archive.clone().filter(|a| items.iter().all(|i| i.starts_with(&a.file)));
        if from_archive.is_some() && (kind == OpKind::Move || dst_ssh.is_some()) {
            self.read_only_message();
            return;
        }
        if dst_ssh.is_none() {
            let d = expand_tilde(dest.trim());
            let d = crate::panel::normalize(&self.panels[self.active].real_dir().join(d));
            let open_archive = self.panels.iter().any(|p| p.archive.as_ref().is_some_and(|a| a.file == d));
            if archive::is_inside(&d) || open_archive {
                self.read_only_message();
                return;
            }
            if let Some(arc) = from_archive {
                self.job = Some(jobs::start_archive_copy(arc, items, d, mode, ctx.clone()));
                self.job_from = Some(self.active);
                self.job_bg = false;
                return;
            }
        }
        if src_ssh.is_some() || dst_ssh.is_some() {
            self.job = Some(jobs::start_scp_transfer(kind, items, src_ssh, dest.trim().to_string(), dst_ssh, ctx.clone()));
            self.job_from = Some(self.active);
            self.job_bg = false;
            return;
        }
        let mut d = expand_tilde(dest.trim());
        if !d.is_absolute() {
            d = self.panels[self.active].path.join(d);
        }
        self.job = Some(jobs::start_copy_move(kind, items, d, mode, ctx.clone()));
        self.job_from = Some(self.active);
        self.job_bg = false;
    }

    pub fn start_delete(&mut self, ctx: &egui::Context, items: Vec<PathBuf>, to_trash: bool) {
        if self.job_busy() {
            return;
        }
        if self.panels[self.active].archive.is_some() {
            self.read_only_message();
            return;
        }
        if let Some(sess) = self.panels[self.active].ssh.clone() {
            self.job = Some(jobs::start_remote_delete(sess, items, ctx.clone()));
            self.job_from = Some(self.active);
            self.job_bg = false;
            return;
        }
        self.job = Some(jobs::start_delete(items, to_trash, ctx.clone()));
        self.job_from = Some(self.active);
        self.job_bg = false;
    }

    /// A operação em andamento bloqueia o teclado (janela de progresso ou pergunta aberta)?
    pub fn job_blocks(&self) -> bool {
        match &self.job {
            Some(j) => !self.job_bg || j.progress.lock().unwrap().conflict.is_some(),
            None => false,
        }
    }

    /// Já existe uma operação de arquivos em andamento?
    fn job_busy(&mut self) -> bool {
        if self.job.is_some() {
            self.message("Aguarde", "Já existe uma operação em andamento (veja o progresso). Aguarde ela terminar.", true);
            true
        } else {
            false
        }
    }

    pub fn start_compress(&mut self, ctx: &egui::Context, items: Vec<PathBuf>, archive: PathBuf, format: jobs::ArchiveFormat) {
        if self.job_busy() {
            return;
        }
        self.job = Some(jobs::start_compress(items, archive, format, ctx.clone()));
        self.job_from = Some(self.active);
        self.job_bg = false;
    }

    pub fn start_extract(&mut self, ctx: &egui::Context, archive: PathBuf, dest: PathBuf, mode: Overwrite) {
        if self.job_busy() {
            return;
        }
        self.job = Some(jobs::start_extract(archive, dest, mode, ctx.clone()));
        self.job_from = None;
        self.job_bg = false;
    }

    /// Índice da linha sob a posição, usando a geometria do último quadro.
    pub fn hit_row(&self, idx: usize, pos: egui::Pos2) -> Option<usize> {
        let g = self.geom[idx];
        if g.rows == 0 || g.cols == 0 || !g.list.contains(pos) {
            return None;
        }
        let col_w = g.list.width() / g.cols as f32;
        let c = (((pos.x - g.list.left()) / col_w) as usize).min(g.cols - 1);
        let r = ((pos.y - g.list.top()) / g.row_h) as usize;
        if r >= g.rows {
            return None;
        }
        let i = self.panels[idx].top + c * g.rows + r;
        (i < self.panels[idx].entries.len()).then_some(i)
    }

    /// Retângulo da linha `i` (se visível).
    pub fn row_rect(&self, idx: usize, i: usize) -> Option<egui::Rect> {
        let g = self.geom[idx];
        let top = self.panels[idx].top;
        if g.rows == 0 || i < top || i >= top + g.rows * g.cols {
            return None;
        }
        let slot = i - top;
        let (c, r) = (slot / g.rows, slot % g.rows);
        let col_w = g.list.width() / g.cols as f32;
        Some(egui::Rect::from_min_size(
            egui::pos2(g.list.left() + c as f32 * col_w, g.list.top() + r as f32 * g.row_h),
            egui::vec2(col_w, g.row_h),
        ))
    }

    fn start_dir_sizes(&mut self, ctx: &egui::Context) {
        let p = &self.panels[self.active];
        let mut dirs: Vec<PathBuf> = if p.marked.is_empty() {
            p.current().filter(|e| e.is_dir && !e.is_parent).map(|e| vec![e.path.clone()]).unwrap_or_default()
        } else {
            p.entries.iter().filter(|e| e.is_dir && p.marked.contains(&e.name)).map(|e| e.path.clone()).collect()
        };
        if dirs.is_empty() {
            // nenhuma pasta escolhida: calcula todas as pastas do painel
            dirs = p.entries.iter().filter(|e| e.is_dir && !e.is_parent).map(|e| e.path.clone()).collect();
        }
        if dirs.is_empty() {
            return;
        }
        let n = dirs.len();
        let (results, cancel) = jobs::start_dir_sizes(dirs, ctx.clone());
        self.dirsize = Some(DirSizeJob { side: self.active, results, cancel, expected: n });
    }

    /// Inicia a consulta de versão em segundo plano. `manual`: mostra também "já está atualizado" e erros.
    pub fn start_update_check(&mut self, manual: bool) {
        if self.update_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::updates::latest_release());
        });
        self.update_rx = Some((rx, manual));
    }

    fn poll_update_check(&mut self) {
        let Some((rx, manual)) = &self.update_rx else { return };
        let manual = *manual;
        let res = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("A verificação foi interrompida.".into()),
        };
        self.update_rx = None;
        match res {
            Ok(rel) if (manual || matches!(self.modal, Modal::None)) && crate::updates::is_newer(env!("CARGO_PKG_VERSION"), &rel.tag) => {
                self.open_modal(Modal::Update { tag: rel.tag, url: rel.url });
            }
            Ok(_) if manual => self.message("Atualizações", format!("Você já está na versão mais recente ({}).", env!("CARGO_PKG_VERSION")), false),
            Err(e) if manual => self.message("Atualizações", format!("Não foi possível verificar: {e}"), true),
            _ => {}
        }
    }

    pub fn poll_jobs(&mut self, ctx: &egui::Context) {
        self.poll_update_check();
        // cópia / movimentação / exclusão
        let finished = self.job.as_ref().map(|j| j.progress.lock().unwrap().finished).unwrap_or(false);
        if finished {
            let job = self.job.take().unwrap();
            let p = job.progress.lock().unwrap();
            let errors = p.errors.clone();
            let title = p.title.clone();
            let skipped = p.skipped;
            drop(p);
            self.job_bg = false;
            self.confirm_cancel = false;
            self.conflict_focus = None;
            if let Some(side) = self.job_from.take() {
                self.panels[side].marked.clear();
            }
            self.reload_both();
            if !errors.is_empty() {
                let mut text = errors.iter().take(30).cloned().collect::<Vec<_>>().join("\n");
                if errors.len() > 30 {
                    text.push_str(&format!("\n… e mais {} erros", errors.len() - 30));
                }
                self.message(&format!("{title}: erros"), text, true);
            } else if job.cancel.load(std::sync::atomic::Ordering::Relaxed) {
                self.flash(ctx, "Operação cancelada");
            } else if skipped > 0 {
                self.flash(ctx, format!("{} ({skipped} pulados)", done_message(&title)));
            } else {
                self.flash(ctx, done_message(&title));
            }
        }
        // tamanhos de pastas
        if let Some(ds) = &self.dirsize {
            let res = ds.results.lock().unwrap().clone();
            let side = ds.side;
            let done = res.len() >= ds.expected;
            let panel = &mut self.panels[side];
            for (path, size) in res {
                if let Some(e) = panel.entries.iter_mut().find(|e| e.path == path) {
                    e.dir_size = Some(size);
                }
            }
            if done {
                self.dirsize = None;
                if self.panels[side].sort == SortBy::Size {
                    self.panels[side].resort();
                }
            }
        }
        // comando de shell
        let cmd_done = self.cmd_job.as_ref().map(|c| c.output.lock().unwrap().is_some()).unwrap_or(false);
        if cmd_done {
            let job = self.cmd_job.take().unwrap();
            let (out, code) = job.output.lock().unwrap().take().unwrap();
            self.output_log.push_str(&out);
            if !out.is_empty() && !out.ends_with('\n') {
                self.output_log.push('\n');
            }
            if let Some(c) = code {
                if c != 0 {
                    self.output_log.push_str(&format!("[código de saída {c}]\n"));
                }
            }
            if self.output_log.len() > 2_000_000 {
                let cut = self.output_log.len() - 1_500_000;
                let cut = self.output_log[cut..].find('\n').map(|i| cut + i + 1).unwrap_or(cut);
                self.output_log.drain(..cut);
            }
            self.output_scroll_to_end = true;
            // só mostra a tela de saída se o comando escreveu algo ou falhou
            if !out.trim().is_empty() || code != Some(0) {
                if matches!(self.screen, Screen::Panels) {
                    self.screen = Screen::Output;
                }
            } else {
                self.flash(ctx, format!("Comando concluído: {}", job.command));
            }
            self.reload_both();
        }
    }

    fn compare_dirs(&mut self) {
        use std::collections::HashMap;
        let maps: Vec<HashMap<String, (u64, Option<std::time::SystemTime>, bool)>> = self
            .panels
            .iter()
            .map(|p| {
                p.entries
                    .iter()
                    .filter(|e| !e.is_parent)
                    .map(|e| (e.name.clone(), (e.size, e.modified, e.is_dir)))
                    .collect()
            })
            .collect();
        let mut diffs = [0usize; 2];
        for side in 0..2 {
            let other = &maps[1 - side];
            let panel = &mut self.panels[side];
            panel.marked.clear();
            for e in &panel.entries {
                if e.is_parent || e.is_dir {
                    continue;
                }
                let differ = match other.get(&e.name) {
                    None => true,
                    Some((s, m, d)) => *d || *s != e.size || e.modified > *m,
                };
                if differ {
                    panel.marked.insert(e.name.clone());
                    diffs[side] += 1;
                }
            }
        }
        if diffs[0] == 0 && diffs[1] == 0 {
            self.message("Comparar pastas", "Os arquivos das duas pastas são iguais (nome, tamanho e data).", false);
        } else {
            self.message(
                "Comparar pastas",
                format!(
                    "Arquivos diferentes, ausentes no outro lado ou mais novos foram marcados.\n\nPainel esquerdo: {}\nPainel direito: {}",
                    diffs[0], diffs[1]
                ),
                false,
            );
        }
    }

    // -----------------------------------------------------------------------
    // Linha de comando

    pub fn expand_macros(&self, cmd: &str) -> String {
        let p = &self.panels[self.active];
        let o = &self.panels[self.other()];
        let cur = p.current().filter(|e| !e.is_parent).map(|e| e.name.clone()).unwrap_or_default();
        let sel: Vec<String> = p.selection().iter().map(|e| fsutil::shell_quote(&e.name)).collect();
        let mut out = String::new();
        let mut chars = cmd.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '%' {
                match chars.peek() {
                    Some('f') => {
                        chars.next();
                        out.push_str(&fsutil::shell_quote(&cur));
                    }
                    Some('p') => {
                        chars.next();
                        out.push_str(&fsutil::shell_quote(&p.path.join(&cur).to_string_lossy()));
                    }
                    Some('d') => {
                        chars.next();
                        out.push_str(&fsutil::shell_quote(&p.path.to_string_lossy()));
                    }
                    Some('D') => {
                        chars.next();
                        out.push_str(&fsutil::shell_quote(&o.path.to_string_lossy()));
                    }
                    Some('s') => {
                        chars.next();
                        out.push_str(&sel.join(" "));
                    }
                    Some('%') => {
                        chars.next();
                        out.push('%');
                    }
                    _ => out.push('%'),
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    pub fn run_command(&mut self, ctx: &egui::Context, cmd: String) {
        let cmd = cmd.trim().to_string();
        if cmd.is_empty() {
            return;
        }
        if self.cfg.cmd_history.last() != Some(&cmd) {
            self.cfg.cmd_history.push(cmd.clone());
            if self.cfg.cmd_history.len() > 200 {
                self.cfg.cmd_history.remove(0);
            }
        }
        self.hist_nav = None;
        // comandos internos
        if cmd == "cd" || cmd.starts_with("cd ") {
            let mut arg = cmd[2..].trim();
            if cfg!(windows) {
                arg = arg.strip_prefix("/d ").or_else(|| arg.strip_prefix("/D ")).unwrap_or(arg).trim();
            }
            let arg = arg.trim_matches(|c| c == '"' || c == '\'');
            let target = if arg.is_empty() || arg == "~" {
                fsutil::home_dir().unwrap_or_else(|| PathBuf::from("/"))
            } else if arg == "-" {
                let p = &self.panels[self.active];
                if p.hist_pos > 0 { p.history[p.hist_pos - 1].clone() } else { p.path.clone() }
            } else {
                expand_tilde(arg)
            };
            if !self.act().chdir(target) {
                let err = self.panels[self.active].error.clone().unwrap_or_default();
                self.message("cd", err, true);
                self.panels[self.active].error = None;
            }
            return;
        }
        if cmd == "clear" || cmd == "cls" {
            self.output_log.clear();
            return;
        }
        if cmd == "exit" {
            self.run_action(ctx, Action::Quit);
            return;
        }
        if self.panels[self.active].archive.is_some() {
            // %f e %s apontariam para arquivos reais de mesmo nome
            self.message("Somente leitura", "Saia do arquivo compactado (cd ..) para executar comandos.", true);
            return;
        }
        let dir = self.panels[self.active].path.clone();
        let prompt = self.prompt();
        self.output_log.push_str(&format!("{prompt}{cmd}\n"));
        self.cmd_job = Some(jobs::start_command(cmd, dir, ctx.clone()));
        self.output_scroll_to_end = true;
    }

    pub fn prompt(&self) -> String {
        let p = &self.panels[self.active].path;
        #[cfg(windows)]
        {
            format!("{}>", p.display())
        }
        #[cfg(not(windows))]
        {
            format!("{}@{}:{}$ ", self.user, self.host, fsutil::tilde(p))
        }
    }

    // -----------------------------------------------------------------------
    // Teclado dos painéis

    pub fn handle_panel_keys(&mut self, ctx: &egui::Context) {
        let events = ctx.input(|i| i.events.clone());
        let mut swallow_text = false;
        for ev in events {
            match ev {
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    if self.on_key(ctx, key, modifiers) {
                        swallow_text = true;
                    }
                }
                egui::Event::Text(t) => {
                    if swallow_text {
                        swallow_text = false;
                        continue;
                    }
                    self.on_text(ctx, &t);
                }
                egui::Event::Paste(t) => {
                    let t = t.replace(['\n', '\r'], " ");
                    self.cmdline.push_str(&t);
                }
                egui::Event::Copy => self.run_action(ctx, Action::CopyPath),
                // Windows/Linux: o egui entrega Ctrl+X como "recortar" (Shift+Delete também gera Cut)
                egui::Event::Cut if ctx.input(|i| i.modifiers.ctrl) => self.pending_ctrl_x = true,
                _ => {}
            }
            if !self.modal.is_none() || !matches!(self.screen, Screen::Panels | Screen::Output) || self.menu.is_some() {
                break;
            }
        }
    }

    fn on_text(&mut self, ctx: &egui::Context, t: &str) {
        let a = self.active;
        if let Some(q) = self.panels[a].quick_search.as_mut() {
            q.push_str(t);
            self.panels[a].quick_search_find(false);
            return;
        }
        if self.cmdline.is_empty() && matches!(self.screen, Screen::Panels) {
            match t {
                " " => return, // espaço marca (tratado como tecla)
                "+" => return self.run_action(ctx, Action::SelectGroup),
                "-" | "_" | "\\" | "–" | "−" => return self.run_action(ctx, Action::UnselectGroup),
                "*" => return self.run_action(ctx, Action::InvertSelection),
                _ => {}
            }
        }
        self.cmdline.push_str(t);
        self.hist_nav = None;
    }

    /// Retorna true se a tecla virou atalho (e o texto correspondente deve ser ignorado).
    fn on_key(&mut self, ctx: &egui::Context, key: Key, m: Modifiers) -> bool {
        let ctrl = m.ctrl || m.mac_cmd || m.command;
        let a = self.active;
        let rows = self.page_rows[a].max(1) as isize;

        // Esc seguido de número = tecla F (útil em teclados de Mac sem F-keys)
        if self.pending_esc {
            self.pending_esc = false;
            let f = match key {
                Key::Num1 => Some(Action::Help),
                Key::Num2 => Some(Action::UserMenu),
                Key::Num3 => Some(Action::View),
                Key::Num4 => Some(Action::Edit),
                Key::Num5 => Some(Action::Copy),
                Key::Num6 => Some(Action::Move),
                Key::Num7 => Some(Action::Mkdir),
                Key::Num8 => Some(Action::Delete),
                Key::Num9 => Some(Action::PullDown),
                Key::Num0 => Some(Action::Quit),
                _ => None,
            };
            if let Some(f) = f {
                self.run_action(ctx, f);
                return true;
            }
        }
        if self.pending_ctrl_x {
            self.pending_ctrl_x = false;
            let act = match key {
                Key::D => Some(Action::Compare),
                Key::C => Some(Action::Chmod),
                Key::S | Key::L => Some(Action::Symlink),
                Key::H => Some(Action::AddHotlist(self.active)),
                Key::T => Some(Action::OpenTerminal),
                _ => None,
            };
            if let Some(act) = act {
                self.run_action(ctx, act);
                return true;
            }
        }

        if matches!(self.screen, Screen::Output) {
            match key {
                Key::Escape | Key::F10 => {
                    if self.cmdline.is_empty() {
                        self.screen = Screen::Panels;
                    } else {
                        self.cmdline.clear();
                    }
                    return true;
                }
                Key::O if ctrl => {
                    self.screen = Screen::Panels;
                    return true;
                }
                Key::Enter => {
                    if self.cmdline.is_empty() {
                        self.screen = Screen::Panels;
                    } else {
                        let c = std::mem::take(&mut self.cmdline);
                        self.run_command(ctx, c);
                    }
                    return true;
                }
                Key::Backspace => {
                    self.cmdline.pop();
                    return true;
                }
                Key::ArrowUp | Key::ArrowDown => {
                    self.history_step(key == Key::ArrowUp);
                    return true;
                }
                _ => return ctrl || m.alt,
            }
        }

        // busca rápida ativa
        if self.panels[a].quick_search.is_some() {
            match key {
                Key::Backspace => {
                    if let Some(q) = self.panels[a].quick_search.as_mut() {
                        q.pop();
                    }
                    return true;
                }
                Key::S if ctrl => {
                    self.panels[a].quick_search_find(true);
                    return true;
                }
                Key::Escape => {
                    self.panels[a].quick_search = None;
                    return true;
                }
                Key::Enter => {
                    self.panels[a].quick_search = None;
                    self.enter_current();
                    return true;
                }
                _ => {
                    // teclas de texto continuam a busca; as demais encerram e seguem normalmente
                    let is_text = key.name().chars().count() == 1 || key == Key::Space;
                    if is_text && !ctrl && !m.alt {
                        return false;
                    }
                    self.panels[a].quick_search = None;
                }
            }
        }

        match key {
            Key::F1 => self.run_action(ctx, Action::Help),
            Key::F2 => self.run_action(ctx, Action::UserMenu),
            Key::F3 => self.run_action(ctx, Action::View),
            Key::F4 if m.shift => self.run_action(ctx, Action::NewFile),
            Key::F4 => self.run_action(ctx, Action::Edit),
            Key::F5 => self.run_action(ctx, Action::Copy),
            Key::F6 if m.shift => self.run_action(ctx, Action::RenameHere),
            Key::F6 => self.run_action(ctx, Action::Move),
            Key::F7 if m.alt => self.run_action(ctx, Action::FindFile),
            Key::F7 => self.run_action(ctx, Action::Mkdir),
            Key::F8 => self.run_action(ctx, Action::Delete),
            Key::F9 => self.run_action(ctx, Action::PullDown),
            Key::F10 => self.run_action(ctx, Action::Quit),
            Key::Tab => {
                let o = self.other();
                if !matches!(self.panels[o].mode, ListMode::Info | ListMode::QuickView) {
                    self.active = o;
                }
            }
            Key::PageUp if m.shift => {
                let c = self.panels[a].cursor;
                self.panels[a].move_cursor(-(rows - 1).max(1));
                let n = self.panels[a].cursor;
                self.panels[a].mark_range(n, c, true);
            }
            Key::PageDown if m.shift => {
                let c = self.panels[a].cursor;
                self.panels[a].move_cursor((rows - 1).max(1));
                let n = self.panels[a].cursor;
                self.panels[a].mark_range(c, n, true);
            }
            Key::Home if m.shift && self.cmdline.is_empty() => {
                let c = self.panels[a].cursor;
                self.panels[a].mark_range(0, c, true);
                self.panels[a].cursor = 0;
            }
            Key::End if m.shift && self.cmdline.is_empty() => {
                let c = self.panels[a].cursor;
                let last = self.panels[a].entries.len().saturating_sub(1);
                self.panels[a].mark_range(c, last, true);
                self.panels[a].cursor = last;
            }
            Key::ArrowUp if m.shift => {
                self.panels[a].toggle_mark_current();
                self.panels[a].move_cursor(-1);
            }
            Key::ArrowDown if m.shift => {
                self.panels[a].toggle_mark_current();
                self.panels[a].move_cursor(1);
            }
            Key::ArrowUp if m.alt || ctrl => self.history_step(true),
            Key::ArrowDown if m.alt || ctrl => self.history_step(false),
            Key::ArrowUp => self.panels[a].move_cursor(-1),
            Key::ArrowDown => self.panels[a].move_cursor(1),
            Key::PageUp => self.panels[a].move_cursor(-(rows - 1).max(1)),
            Key::PageDown => self.panels[a].move_cursor((rows - 1).max(1)),
            Key::Home if self.cmdline.is_empty() => self.panels[a].cursor = 0,
            Key::End if self.cmdline.is_empty() => {
                self.panels[a].cursor = self.panels[a].entries.len().saturating_sub(1)
            }
            Key::ArrowLeft if m.alt => self.panels[a].history_back(),
            Key::ArrowRight if m.alt => self.panels[a].history_forward(),
            Key::ArrowLeft if self.cfg.lynx_motion && self.cmdline.is_empty() => {
                if self.panels[a].mode == ListMode::Brief {
                    self.panels[a].move_cursor(-rows);
                } else {
                    self.panels[a].go_parent();
                }
            }
            Key::ArrowRight if self.cfg.lynx_motion && self.cmdline.is_empty() => {
                if self.panels[a].mode == ListMode::Brief {
                    self.panels[a].move_cursor(rows);
                } else if let Some(e) = self.panels[a].current().cloned() {
                    if e.is_dir && !e.is_parent {
                        self.enter(&e);
                    }
                }
            }
            Key::Enter if m.alt || ctrl => {
                // insere o nome do arquivo na linha de comando
                if let Some(e) = self.panels[a].current() {
                    let name = if m.shift { e.path.to_string_lossy().to_string() } else { e.name.clone() };
                    self.cmdline.push_str(&fsutil::shell_quote(&name));
                    self.cmdline.push(' ');
                }
            }
            Key::Enter => {
                if self.cmdline.trim().is_empty() {
                    self.cmdline.clear();
                    self.enter_current();
                } else {
                    let c = std::mem::take(&mut self.cmdline);
                    let c = self.expand_macros(&c);
                    self.run_command(ctx, c);
                }
            }
            Key::Backspace => {
                if self.cmdline.is_empty() {
                    self.panels[a].go_parent();
                } else if ctrl {
                    self.cmdline.clear();
                } else {
                    self.cmdline.pop();
                }
            }
            Key::Escape => {
                if !self.cmdline.is_empty() {
                    self.cmdline.clear();
                } else {
                    self.pending_esc = true;
                }
            }
            Key::Insert | Key::Help | Key::F13 | Key::Clear => {
                self.panels[a].insert_mark_step();
            }
            Key::Plus if !ctrl && !m.alt && self.cmdline.is_empty() => {
                self.run_action(ctx, Action::SelectGroup);
            }
            Key::Equals if m.shift && !ctrl && !m.alt && self.cmdline.is_empty() => {
                self.run_action(ctx, Action::SelectGroup);
            }
            Key::Minus if !ctrl && !m.alt && self.cmdline.is_empty() => {
                self.run_action(ctx, Action::UnselectGroup);
            }
            Key::Backslash if !ctrl && !m.alt && self.cmdline.is_empty() => {
                self.run_action(ctx, Action::UnselectGroup);
            }
            Key::Space if ctrl => self.run_action(ctx, Action::DirSizes),
            Key::Space if self.cmdline.is_empty() => {
                self.panels[a].insert_mark_step();
            }
            Key::T if ctrl => {
                self.panels[a].insert_mark_step();
            }
            Key::R if ctrl => self.run_action(ctx, Action::Reload),
            Key::U if ctrl => self.run_action(ctx, Action::Swap),
            Key::H if ctrl => self.run_action(ctx, Action::ToggleHidden),
            Key::Period if ctrl && m.shift => self.run_action(ctx, Action::ToggleHidden),
            Key::Period if m.alt => self.run_action(ctx, Action::ToggleHidden),
            Key::O if ctrl => self.run_action(ctx, Action::ShowOutput),
            Key::S if ctrl || m.alt => {
                self.panels[a].quick_search = Some(String::new());
            }
            Key::F if ctrl => self.run_action(ctx, Action::FindFile),
            Key::Backslash if ctrl => self.run_action(ctx, Action::Hotlist),
            Key::D if ctrl => self.run_action(ctx, Action::Hotlist),
            Key::X if ctrl => self.pending_ctrl_x = true,
            Key::C if m.alt => self.run_action(ctx, Action::QuickCd),
            Key::G if ctrl => self.run_action(ctx, Action::QuickCd),
            Key::I if m.alt => self.run_action(ctx, Action::SameDir),
            Key::Y if m.alt => self.panels[a].history_back(),
            Key::U if m.alt => self.panels[a].history_forward(),
            Key::H if m.alt => self.run_action(ctx, Action::DirHistory),
            Key::E if ctrl => self.run_action(ctx, Action::CmdHistory),
            Key::P if m.alt => self.history_step(true),
            Key::N if m.alt => self.history_step(false),
            Key::Questionmark if m.alt => self.run_action(ctx, Action::FindFile),
            Key::Slash if m.alt && m.shift => self.run_action(ctx, Action::FindFile),
            Key::A if ctrl && m.shift => self.panels[a].marked.clear(),
            Key::A if ctrl => self.panels[a].mark_all(),
            Key::K if ctrl => self.run_action(ctx, Action::SshConnect(self.active)),
            Key::N if ctrl => self.run_action(ctx, Action::SshConnect(self.active)),
            Key::Z if ctrl && m.shift => self.run_action(ctx, Action::Extract),
            Key::Z if ctrl => self.run_action(ctx, Action::Compress),
            _ => return ctrl || m.alt,
        }
        true
    }

    pub fn history_step(&mut self, back: bool) {
        let n = self.cfg.cmd_history.len();
        if n == 0 {
            return;
        }
        let idx = match (self.hist_nav, back) {
            (None, true) => Some(n - 1),
            (None, false) => None,
            (Some(i), true) => Some(i.saturating_sub(1)),
            (Some(i), false) => {
                if i + 1 < n {
                    Some(i + 1)
                } else {
                    None
                }
            }
        };
        self.hist_nav = idx;
        self.cmdline = idx.map(|i| self.cfg.cmd_history[i].clone()).unwrap_or_default();
    }

    pub fn ensure_active_valid(&mut self) {
        if matches!(self.panels[self.active].mode, ListMode::Info | ListMode::QuickView) {
            let o = self.other();
            if !matches!(self.panels[o].mode, ListMode::Info | ListMode::QuickView) {
                self.active = o;
            } else {
                self.panels[self.active].mode = ListMode::Full;
            }
        }
    }
}

fn done_message(title: &str) -> &'static str {
    match title.split(' ').next().unwrap_or_default() {
        "Copiando" => "Cópia concluída",
        "Movendo" => "Movimentação concluída",
        "Baixando" => "Download concluído",
        "Enviando" if title.contains("Lixeira") => "Itens enviados para a Lixeira",
        "Enviando" => "Envio concluído",
        "Apagando" => "Exclusão concluída",
        "Compactando" => "Compactação concluída",
        "Extraindo" => "Extração concluída",
        _ => "Operação concluída",
    }
}

pub fn expand_tilde(s: &str) -> PathBuf {
    if s == "~" {
        return fsutil::home_dir().unwrap_or_default();
    }
    let rest = s.strip_prefix("~/").or_else(|| if cfg!(windows) { s.strip_prefix("~\\") } else { None });
    if let Some(rest) = rest {
        return fsutil::home_dir().unwrap_or_default().join(rest);
    }
    PathBuf::from(s)
}
