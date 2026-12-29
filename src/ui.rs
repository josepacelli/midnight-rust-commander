//! Desenho da janela principal: barra de menus, painéis, linha de comando e
//! barra de teclas de função.

use crate::app::{Action, App, Screen};
use crate::fsutil::{self, FileKind};
use crate::modern::Icon;
use crate::panel::{ListMode, SortBy};
use crate::theme::ThemeKind;
use eframe::egui::{self, Align2, Color32, FontId, Key, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};

/// Rótulo do atalho principal: ⌘ no macOS, Ctrl no resto.
#[cfg(target_os = "macos")]
macro_rules! cmd {
    ($k:literal) => {
        concat!("⌘", $k)
    };
}
#[cfg(not(target_os = "macos"))]
macro_rules! cmd {
    ($k:literal) => {
        concat!("Ctrl+", $k)
    };
}
pub(crate) use cmd;

pub fn quick_cd_button(ui: &mut egui::Ui, idx: usize, rect: Rect, color: Color32) -> bool {
    let response = ui.interact(rect, egui::Id::new(("quick_cd", idx)), Sense::click())
        .on_hover_text(concat!("Ir para pasta (", cmd!("G"), ")"))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    if response.hovered() || response.has_focus() {
        p.rect_filled(rect, 5., color.gamma_multiply(0.15));
    }
    let at = |x, y| rect.center() + vec2(x, y);
    let pen = Stroke::new(1.5, color);
    p.add(egui::Shape::line(vec![at(0., 6.), at(-8., 6.), at(-8., -6.), at(-2., -6.),
        at(0., -4.), at(7., -4.), at(7., -2.)], pen));
    p.line_segment([at(-2., 3.), at(8., 3.)], pen);
    p.add(egui::Shape::line(vec![at(5., 0.), at(8., 3.), at(5., 6.)], pen));
    response.clicked()
}

pub struct Metrics {
    pub font: FontId,
    pub cw: f32,
    pub rh: f32,
}

pub enum MenuItem {
    Item { label: String, key: &'static str, action: Action, checked: bool, icon: Option<Icon> },
    Section(&'static str),
    Sep,
}

fn menu_content(ui: &mut egui::Ui, mi: usize, rect: Rect, height: f32, draw: impl FnOnce(&mut egui::Ui, Rect)) {
    if height <= rect.height() + 0.5 {
        draw(ui, rect);
        return;
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    egui::ScrollArea::vertical().id_salt(("menu_scroll", mi)).max_height(rect.height()).show(&mut child, |ui| {
        let (content, _) = ui.allocate_exact_size(vec2(rect.width() - 10., height), Sense::hover());
        draw(ui, content);
    });
}

fn menu_response(ui: &egui::Ui, rect: Rect, mi: usize, i: usize, selected: bool, action: &Action) -> egui::Response {
    let resp = ui.interact(rect, egui::Id::new(("menuitem", mi, i)), Sense::click());
    if selected && ui.input(|input| input.key_pressed(Key::ArrowDown) || input.key_pressed(Key::ArrowUp)) {
        resp.scroll_to_me(None);
    }
    if let Action::OpenPlace(_, path) = action {
        resp.on_hover_text(path.display().to_string())
    } else {
        resp
    }
}

const MENU_TITLES: [&str; 5] = ["Esquerda", "Arquivo", "Comando", "Opções", "Direita"];

pub const HINTS: [&str; 10] = [
    "Dica: Tab alterna entre os painéis; Espaço ou Insert marcam arquivos.",
    "Dica: digite um comando e tecle Enter para executá-lo na pasta do painel ativo.",
    "Dica: Ctrl+O mostra a saída dos últimos comandos.",
    "Dica: Esc seguido de um número (1–0) funciona como as teclas F1–F10.",
    "Dica: Ctrl+S faz busca rápida pelo nome no painel ativo.",
    "Dica: + seleciona por padrão (ex.: *.txt), - desmarca e * inverte a seleção.",
    "Dica: Ctrl+\\ ou Ctrl+D abre a lista de pastas favoritas.",
    "Dica: Ctrl+Espaço calcula o tamanho das pastas.",
    "Dica: Ctrl+U troca os painéis de lado; Alt+I abre a mesma pasta no outro painel.",
    "Dica: Ctrl+X D compara as pastas dos dois painéis e marca as diferenças.",
];

impl App {
    pub fn metrics(&self, ui: &egui::Ui) -> Metrics {
        let fs = self.cfg.font_size.clamp(10.0, 24.0);
        let font = FontId::monospace(fs);
        let cw = ui.painter().layout_no_wrap("MMMMMMMMMM".into(), font.clone(), Color32::WHITE).size().x / 10.0;
        Metrics { font, cw, rh: (fs * 1.32).round() }
    }

    pub fn menu_items(&self, idx: usize) -> Vec<MenuItem> {
        let chk = |label: &str, key: &'static str, action: Action, checked: bool| MenuItem::Item { label: label.into(), key, action, checked, icon: None };
        let it = |label: &str, key: &'static str, action: Action| chk(label, key, action, false);
        match idx {
            0 | 4 => {
                let side = if idx == 0 { 0 } else { 1 };
                let m = self.panels[side].mode;
                let mut v = vec![
                    chk("Lista completa", "", Action::SetMode(side, ListMode::Full), m == ListMode::Full),
                    chk("Lista resumida", "", Action::SetMode(side, ListMode::Brief), m == ListMode::Brief),
                    chk("Lista longa", "", Action::SetMode(side, ListMode::Long), m == ListMode::Long),
                    chk("Informações", "", Action::SetMode(side, ListMode::Info), m == ListMode::Info),
                    chk("Visualização rápida", "", Action::SetMode(side, ListMode::QuickView), m == ListMode::QuickView),
                    MenuItem::Sep,
                    it("Ordenação...", "", Action::SortDialog(side)),
                    it("Filtro...", "", Action::Filter(side)),
                    MenuItem::Sep,
                    it("Conectar SCP / SSH...", cmd!("K"), Action::SshConnect(side)),
                    if self.panels[side].is_remote() {
                        it("Desconectar SSH", "", Action::SshDisconnect(side))
                    } else {
                        it("Reler pasta", "Ctrl+R", Action::Rescan(side))
                    },
                ];
                let panel = &self.panels[side];
                let home = fsutil::home_dir();
                for (section, paths) in self.places(side, "") {
                    if (panel.is_remote() && section != "RECENTES") || (paths.is_empty() && section != "FAVORITOS") {
                        continue;
                    }
                    v.push(MenuItem::Section(section));
                    for path in paths {
                        let (icon, name) = crate::modern::section_place(&path, home.as_deref(), section);
                        v.push(MenuItem::Item {
                            label: ellipsize_mid(&name, 32), key: "", checked: path == panel.path,
                            action: Action::OpenPlace(side, path), icon: Some(icon),
                        });
                    }
                    if section == "FAVORITOS" {
                        v.push(MenuItem::Item {
                            label: "Adicionar aos favoritos".into(), key: "", checked: false,
                            action: Action::AddHotlist(side), icon: Some(Icon::Plus),
                        });
                    }
                }
                v
            }
            1 => vec![
                it("Ver", "F3", Action::View),
                it("Editar", "F4", Action::Edit),
                it("Novo arquivo", "Shift+F4", Action::NewFile),
                it("Copiar", "F5", Action::Copy),
                it("Renomear / Mover", "F6", Action::Move),
                it("Renomear aqui", "Shift+F6", Action::RenameHere),
                it("Criar pasta", "F7", Action::Mkdir),
                it("Apagar", "F8", Action::Delete),
                MenuItem::Sep,
                it("Abrir com app padrão", "", Action::OpenDefault),
                it(if cfg!(windows) { "Somente leitura..." } else { "Permissões (chmod)" }, "Ctrl+X C", Action::Chmod),
                it("Link simbólico", "Ctrl+X S", Action::Symlink),
                it("Copiar caminho", cmd!("C"), Action::CopyPath),
                MenuItem::Sep,
                it("Compactar em ZIP...", "Ctrl+Z", Action::Compress),
                it("Extrair arquivo compactado...", "Ctrl+Shift+Z", Action::Extract),
                MenuItem::Sep,
                it("Marcar / desmarcar", "Insert", Action::ToggleMark),
                it("Selecionar tudo", cmd!("A"), Action::SelectAll),
                it("Desmarcar tudo", "Ctrl+Shift+A", Action::UnselectAll),
                it("Selecionar por tipo...", "+", Action::SelectGroup),
                it("Desmarcar por tipo...", "-", Action::UnselectGroup),
                it("Inverter seleção", "*", Action::InvertSelection),
                MenuItem::Sep,
                it("Sair", "F10", Action::Quit),
            ],
            2 => vec![
                it("Menu do usuário", "F2", Action::UserMenu),
                it("Conectar SCP / SSH...", cmd!("K"), Action::SshConnect(self.active)),
                it("Buscar arquivo", "Ctrl+F", Action::FindFile),
                it("Ir para pasta", "Ctrl+G", Action::QuickCd),
                it("Pastas favoritas", "Ctrl+D", Action::Hotlist),
                it("Adicionar aos favoritos", "Ctrl+X H", Action::AddHotlist(self.active)),
                it("Histórico de pastas", "Alt+H", Action::DirHistory),
                it("Histórico de comandos", "Ctrl+E", Action::CmdHistory),
                MenuItem::Sep,
                it("Comparar pastas", "Ctrl+X D", Action::Compare),
                it("Trocar painéis", "Ctrl+U", Action::Swap),
                it("Mesma pasta no outro painel", "Alt+I", Action::SameDir),
                it("Calcular tamanho das pastas", "Ctrl+Espaço", Action::DirSizes),
                MenuItem::Sep,
                it("Mostrar saída de comandos", "Ctrl+O", Action::ShowOutput),
                it("Abrir terminal aqui", "Ctrl+X T", Action::OpenTerminal),
            ],
            _ => vec![
                it("Configuração...", "", Action::Config),
                chk("Mostrar arquivos ocultos", "Ctrl+H", Action::ToggleHidden, self.cfg.show_hidden),
                MenuItem::Sep,
                chk("Interface nativa escura", "", Action::SetTheme(ThemeKind::Native), self.cfg.theme == ThemeKind::Native),
                chk(ThemeKind::Modern.label(), "", Action::SetTheme(ThemeKind::Modern), self.cfg.theme == ThemeKind::Modern),
                chk(ThemeKind::ModernDark.label(), "", Action::SetTheme(ThemeKind::ModernDark), self.cfg.theme == ThemeKind::ModernDark),
                chk("Tema clássico (azul)", "", Action::SetTheme(ThemeKind::Classic), self.cfg.theme == ThemeKind::Classic),
                chk("Clássico escuro", "", Action::SetTheme(ThemeKind::Dark), self.cfg.theme == ThemeKind::Dark),
                chk("Clássico claro", "", Action::SetTheme(ThemeKind::Light), self.cfg.theme == ThemeKind::Light),
                MenuItem::Sep,
                it("Salvar configuração", "", Action::SaveSetup),
                it("Ajuda", "F1", Action::Help),
                it("Verificar atualizações", "", Action::CheckUpdates),
                it("Sobre", "", Action::About),
            ],
        }
    }

    // -----------------------------------------------------------------------

    pub fn draw_main(&mut self, ui: &mut egui::Ui) {
        if self.cfg.theme.is_modern() && matches!(self.screen, Screen::Panels | Screen::Output) {
            self.draw_main_modern(ui);
            return;
        }
        if self.cfg.theme == ThemeKind::Native {
            self.draw_main_native(ui);
            return;
        }
        let ctx = ui.ctx().clone();
        let mt = self.metrics(ui);
        let full = ui.max_rect();
        let rh = mt.rh;
        let t = self.theme;
        let painter = ui.painter().clone();
        painter.rect_filled(full, 0.0, t.cmd_bg);

        let menubar = Rect::from_min_size(full.min, vec2(full.width(), rh));
        let fkeys = Rect::from_min_max(pos2(full.left(), full.bottom() - rh), full.max);
        let cmd = Rect::from_min_max(pos2(full.left(), fkeys.top() - rh), pos2(full.right(), fkeys.top()));
        let show_hint = self.cfg.show_hints && matches!(self.screen, Screen::Panels);
        let hint = Rect::from_min_max(pos2(full.left(), cmd.top() - if show_hint { rh } else { 0.0 }), pos2(full.right(), cmd.top()));
        let center = Rect::from_min_max(pos2(full.left(), menubar.bottom()), pos2(full.right(), hint.top()));

        let is_editor_or_viewer = matches!(self.screen, Screen::Viewer(_) | Screen::Editor(_));
        match &self.screen {
            Screen::Panels => {
                let mid = (center.center().x / mt.cw).round() * mt.cw;
                let left = Rect::from_min_max(center.min, pos2(mid, center.bottom()));
                let right = Rect::from_min_max(pos2(mid, center.top()), center.max);
                self.draw_panel_classic(ui, &mt, left, 0);
                self.draw_panel_classic(ui, &mt, right, 1);
            }
            Screen::Output => self.draw_output(ui, &mt, center),
            Screen::Viewer(_) => {
                let r = Rect::from_min_max(full.min, pos2(full.right(), fkeys.top()));
                self.draw_viewer(ui, &mt, r);
            }
            Screen::Editor(_) => {
                let r = Rect::from_min_max(full.min, pos2(full.right(), fkeys.top()));
                self.draw_editor(ui, &mt, r);
            }
        }
        if !is_editor_or_viewer {
            self.draw_menubar(ui, &mt, menubar);
            if show_hint {
                self.draw_hint(ui, &mt, hint);
            }
            self.draw_cmdline(ui, &mt, cmd);
        }
        self.draw_fkeys(ui, &mt, fkeys);
        if self.menu.is_some() {
            self.draw_dropdown(&ctx, &mt, menubar);
        }
        self.draw_flash(&ctx, &mt, pos2(full.center().x, center.bottom() - rh * 2.0));
    }

    pub fn draw_flash(&mut self, ctx: &egui::Context, mt: &Metrics, at: Pos2) {
        let t = self.theme;
        let rh = mt.rh;
        if let Some((msg, until)) = self.flash.clone() {
            let now = ctx.input(|i| i.time);
            if now > until {
                self.flash = None;
            } else {
                let modern = self.cfg.theme.is_graphical();
                let font = if modern { FontId::proportional(14.0) } else { mt.font.clone() };
                let w = (msg.chars().count() as f32 + 4.0) * mt.cw;
                let r = Rect::from_center_size(at, vec2(w, rh * 1.8));
                let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("flash")));
                let radius = if modern { 6.0 } else { 0.0 };
                if modern {
                    p.rect_filled(r.translate(vec2(0.0, 3.0)), radius, Color32::from_black_alpha(40));
                    p.rect_filled(r, radius, t.cursor_bg);
                    p.text(r.center(), Align2::CENTER_CENTER, msg, font, t.cursor_fg);
                } else {
                    p.rect_filled(r.translate(vec2(4.0, 4.0)), 0.0, Color32::from_black_alpha(140));
                    p.rect_filled(r, 0.0, t.dialog_bg);
                    p.rect_stroke(r, 0.0, Stroke::new(1.0, t.dialog_fg), egui::StrokeKind::Inside);
                    p.text(r.center(), Align2::CENTER_CENTER, msg, font, t.dialog_fg);
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
    }

    fn draw_menubar(&mut self, ui: &mut egui::Ui, mt: &Metrics, rect: Rect) {
        let t = self.theme;
        let p = ui.painter();
        p.rect_filled(rect, 0.0, t.menubar_bg);
        let mut x = rect.left() + mt.cw * 2.0;
        for (i, title) in MENU_TITLES.iter().enumerate() {
            let w = (title.chars().count() as f32 + 4.0) * mt.cw;
            let r = Rect::from_min_size(pos2(x, rect.top()), vec2(w, rect.height()));
            let open = self.menu.map(|m| m.0) == Some(i);
            let resp = ui.interact(r, egui::Id::new(("menutitle", i)), Sense::click());
            if open {
                p.rect_filled(r, 0.0, t.fkey_num_bg);
            } else if resp.hovered() && self.modal.is_none() {
                p.rect_filled(r, 0.0, t.cursor_bg.gamma_multiply(0.6));
            }
            let fg = if open { t.fkey_num_fg } else { t.menubar_fg };
            p.text(pos2(x + mt.cw * 2.0, rect.center().y), Align2::LEFT_CENTER, *title, mt.font.clone(), fg);
            if resp.clicked() && self.modal.is_none() {
                if open {
                    self.menu = None;
                } else {
                    self.menu = Some((i, first_item(&self.menu_items(i))));
                    self.menu_opened_frame = self.frame;
                }
            } else if resp.hovered() && pointer_moved(ui.ctx()) && self.menu.is_some() && !open && self.modal.is_none() {
                self.menu = Some((i, first_item(&self.menu_items(i))));
            }
            x += w + mt.cw;
        }
        // relógio à direita
        let now = chrono::Local::now().format("%H:%M").to_string();
        p.text(pos2(rect.right() - mt.cw * 2.0, rect.center().y), Align2::RIGHT_CENTER, now, mt.font.clone(), t.menubar_fg);
    }

    pub fn menu_title_x(&self, mt: &Metrics, rect: Rect, idx: usize) -> f32 {
        if self.cfg.theme.is_graphical() {
            return self.menu_x[idx];
        }
        let mut x = rect.left() + mt.cw * 2.0;
        for title in MENU_TITLES.iter().take(idx) {
            x += (title.chars().count() as f32 + 4.0) * mt.cw + mt.cw;
        }
        x
    }

    /// Títulos dos menus nos temas gráficos. Devolve o retângulo ocupado por eles.
    /// `colors` = (texto, fundo com o mouse em cima, fundo aberto, texto aberto)
    pub fn draw_menu_titles_gui(&mut self, ui: &mut egui::Ui, rect: Rect, colors: (Color32, Color32, Color32, Color32)) -> Rect {
        let (fg, hover_bg, open_bg, open_fg) = colors;
        let p = ui.painter().clone();
        let font = FontId::proportional(14.0);
        let free = self.modal.is_none() && !self.job_blocks();
        let moved = pointer_moved(ui.ctx());
        let mut x = rect.left();
        for (i, title) in MENU_TITLES.iter().enumerate() {
            let w = p.layout_no_wrap(title.to_string(), font.clone(), fg).size().x + 20.0;
            let r = Rect::from_min_size(pos2(x, rect.center().y - 13.0), vec2(w, 26.0));
            self.menu_x[i] = r.left();
            let open = self.menu.map(|m| m.0) == Some(i);
            let resp = ui.interact(r, egui::Id::new(("menutitle_gui", i)), Sense::click());
            if open {
                p.rect_filled(r, 5.0, open_bg);
            } else if resp.hovered() && free {
                p.rect_filled(r, 5.0, hover_bg);
            }
            p.text(r.center(), Align2::CENTER_CENTER, *title, font.clone(), if open { open_fg } else { fg });
            if resp.clicked() && free {
                self.menu = if open { None } else { Some((i, first_item(&self.menu_items(i)))) };
                self.menu_opened_frame = self.frame;
            } else if resp.hovered() && moved && self.menu.is_some() && !open && free {
                self.menu = Some((i, first_item(&self.menu_items(i))));
            }
            x = r.right() + 2.0;
        }
        Rect::from_min_max(rect.left_top(), pos2(x, rect.bottom()))
    }

    /// Menu suspenso no estilo gráfico (temas Nativo e Moderno): fonte proporcional,
    /// cantos arredondados e as cores do próprio tema, em vez da caixa de terminal.
    fn draw_dropdown_gui(&mut self, ctx: &egui::Context, menubar: Rect) {
        let Some((mi, sel)) = self.menu else { return };
        let items = self.menu_items(mi);
        let t = self.theme;
        let native = self.cfg.theme == ThemeKind::Native;
        let font = FontId::proportional(14.0);
        let key_font = FontId::proportional(13.0);
        let sem_simbolo_cmd = !native && cfg!(target_os = "macos") && !ctx.fonts_mut(|f| f.has_glyph(&key_font, '⌘'));
        let shortcut = |key: &str| if sem_simbolo_cmd { key.replace('⌘', "Cmd+") } else { key.to_string() };
        let (bg, stroke_c, fg, key_fg, sel_bg, sel_fg, sep_c) = if native {
            (t.dialog_bg, Color32::from_gray(78), t.dialog_fg, Color32::from_gray(170), t.cursor_bg, Color32::WHITE, Color32::from_gray(80))
        } else {
            (t.dialog_bg, t.border, t.panel_fg, t.muted_fg, t.cursor_bg, t.cursor_fg, t.border)
        };
        let sep_h = 9.0;
        let pad = 5.0;
        let n_sep = items.iter().filter(|i| matches!(i, MenuItem::Sep)).count();
        let room = ctx.content_rect().bottom() - menubar.bottom() - 10.0 - n_sep as f32 * sep_h - pad * 2.0;
        let row_h = (room / (items.len() - n_sep).max(1) as f32).clamp(18.0, 26.0);
        // largura = maior rótulo + maior atalho
        let (lw, kw) = ctx.fonts_mut(|f| {
            let mut lw = 0.0f32;
            let mut kw = 0.0f32;
            for it in &items {
                if let MenuItem::Item { label, key, .. } = it {
                    lw = lw.max(f.layout_no_wrap(format!("✓ {label}"), font.clone(), Color32::WHITE).size().x);
                    if !key.is_empty() {
                        kw = kw.max(f.layout_no_wrap(shortcut(key), key_font.clone(), Color32::WHITE).size().x);
                    }
                }
            }
            (lw, kw)
        });
        let w = lw + if kw > 0.0 { kw + 32.0 } else { 0.0 } + 24.0 + pad * 2.0;
        let height = items.iter().map(|i| if matches!(i, MenuItem::Sep) { sep_h } else { row_h }).sum::<f32>();
        let screen = ctx.content_rect();
        let h = (height + pad * 2.).min(screen.bottom() - menubar.bottom() - 8.);
        let mut x = self.menu_title_x(&Metrics { font: font.clone(), cw: 8.0, rh: row_h }, menubar, mi);
        if x + w > screen.right() - 4.0 {
            x = screen.right() - w - 4.0;
        }
        let pos = pos2(x.max(4.0), menubar.bottom() + 2.0);
        let mut clicked: Option<Action> = None;
        let mut hover_sel = None;
        let draw = |ui: &mut egui::Ui, rect: Rect| {
            let p = ui.painter();
            let mut y = rect.top();
            for (i, item) in items.iter().enumerate() {
                match item {
                    MenuItem::Section(title) => {
                        p.text(pos2(rect.left() + 12., y + row_h * 0.55), Align2::LEFT_CENTER, *title, FontId::proportional(11.5), key_fg);
                        y += row_h;
                    }
                    MenuItem::Sep => {
                        let yy = y + sep_h / 2.0;
                        p.line_segment([pos2(rect.left() + 10.0, yy), pos2(rect.right() - 10.0, yy)], Stroke::new(1.0, sep_c));
                        y += sep_h;
                    }
                    MenuItem::Item { label, key, action, checked, icon } => {
                        let r = Rect::from_min_size(pos2(rect.left() + pad, y), vec2(w - pad * 2.0, row_h));
                        let resp = menu_response(ui, r, mi, i, sel == i, action);
                        if resp.hovered() && pointer_moved(ui.ctx()) {
                            hover_sel = Some(i);
                        }
                        let is_sel = sel == i;
                        if is_sel {
                            p.rect_filled(r, 4.0, sel_bg);
                        }
                        let (tc, kc) = if is_sel { (sel_fg, sel_fg) } else { (fg, key_fg) };
                        if let Some(icon) = icon {
                            icon.draw(p, r.left_center() + vec2(13., 0.), kc);
                        }
                        if *checked {
                            // marca desenhada: não depende de a fonte ter o glifo
                            let c = pos2(if icon.is_some() { r.right() - 14. } else { r.left() + 13. }, r.center().y);
                            p.line_segment([c + vec2(-4.0, 0.0), c + vec2(-1.0, 3.0)], Stroke::new(1.6, tc));
                            p.line_segment([c + vec2(-1.0, 3.0), c + vec2(4.5, -3.5)], Stroke::new(1.6, tc));
                        }
                        p.text(pos2(r.left() + 26.0, r.center().y), Align2::LEFT_CENTER, label, font.clone(), tc);
                        if !key.is_empty() {
                            p.text(pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, shortcut(key), key_font.clone(), kc);
                        }
                        if resp.clicked() {
                            clicked = Some(action.clone());
                        }
                        y += row_h;
                    }
                }
            }
        };
        let area = egui::Area::new(egui::Id::new("dropdown")).fade_in(self.screenshot.is_none()).fixed_pos(pos).order(egui::Order::Foreground).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            let p = ui.painter();
            let radius = if native { 8.0 } else { 6.0 };
            let shadow = egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(if native { 110 } else { 45 }) };
            p.add(shadow.as_shape(rect, radius));
            p.rect_filled(rect, radius, bg);
            p.rect_stroke(rect, radius, Stroke::new(1.0, stroke_c), egui::StrokeKind::Inside);
            menu_content(ui, mi, rect.shrink2(vec2(0., pad)), height, draw);
        });
        if let Some(h) = hover_sel {
            self.menu = Some((mi, h));
        }
        if let Some(a) = clicked {
            self.menu = None;
            self.run_action(ctx, a);
            return;
        }
        let menu_rect = area.response.rect;
        let (any_click, ptr) = ctx.input(|i| (i.pointer.any_click(), i.pointer.interact_pos()));
        if any_click && self.frame > self.menu_opened_frame + 1 {
            if let Some(pp) = ptr {
                if !menu_rect.contains(pp) && !menubar.contains(pp) {
                    self.menu = None;
                }
            }
        }
    }

    pub fn draw_dropdown(&mut self, ctx: &egui::Context, mt: &Metrics, menubar: Rect) {
        if self.cfg.theme.is_graphical() {
            self.draw_dropdown_gui(ctx, menubar);
            return;
        }
        let Some((mi, sel)) = self.menu else { return };
        let items = self.menu_items(mi);
        let t = self.theme;
        let label_w = items
            .iter()
            .map(|i| match i {
                MenuItem::Item { label, key, .. } => label.chars().count() + key.chars().count() + 4,
                MenuItem::Sep | MenuItem::Section(_) => 0,
            })
            .max()
            .unwrap_or(10) as f32;
        let w = (label_w + 4.0) * mt.cw;
        let height = items.iter().map(|i| if matches!(i, MenuItem::Sep) { mt.rh * 0.5 } else { mt.rh }).sum::<f32>();
        let mut x = self.menu_title_x(mt, menubar, mi);
        let screen = ctx.content_rect();
        let h = (height + mt.rh * 0.6).min(screen.bottom() - menubar.bottom() - 8.);
        if x + w > screen.right() {
            x = screen.right() - w - 4.0;
        }
        let pos = pos2(x, menubar.bottom());
        let mut clicked: Option<Action> = None;
        let mut hover_sel = None;
        let draw = |ui: &mut egui::Ui, inner: Rect| {
            let p = ui.painter();
            let mut y = inner.top();
            for (i, item) in items.iter().enumerate() {
                match item {
                    MenuItem::Section(title) => {
                        p.text(pos2(inner.left() + mt.cw, y + mt.rh * 0.5), Align2::LEFT_CENTER, *title, mt.font.clone(), t.menubar_fg);
                        y += mt.rh;
                    }
                    MenuItem::Sep => {
                        let yy = y + mt.rh * 0.25;
                        p.line_segment([pos2(inner.left(), yy), pos2(inner.right(), yy)], Stroke::new(1.0, t.menubar_fg));
                        y += mt.rh * 0.5;
                    }
                    MenuItem::Item { label, key, action, checked, .. } => {
                        let r = Rect::from_min_size(pos2(inner.left() + 1.0, y), vec2(inner.width() - 2.0, mt.rh));
                        let resp = menu_response(ui, r, mi, i, sel == i, action);
                        if resp.hovered() && pointer_moved(ui.ctx()) {
                            hover_sel = Some(i);
                        }
                        let is_sel = sel == i;
                        if is_sel {
                            p.rect_filled(r, 0.0, t.fkey_num_bg);
                        }
                        let fg = if is_sel { t.fkey_num_fg } else { t.menubar_fg };
                        let mark = if *checked { "√ " } else { "  " };
                        p.text(pos2(r.left() + mt.cw * 0.5, r.center().y), Align2::LEFT_CENTER, format!("{mark}{label}"), mt.font.clone(), fg);
                        p.text(pos2(r.right() - mt.cw, r.center().y), Align2::RIGHT_CENTER, *key, mt.font.clone(), fg);
                        if resp.clicked() {
                            clicked = Some(action.clone());
                        }
                        y += mt.rh;
                    }
                }
            }
        };
        let area = egui::Area::new(egui::Id::new("dropdown")).fade_in(self.screenshot.is_none()).fixed_pos(pos).order(egui::Order::Foreground).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect.translate(vec2(mt.cw, mt.rh * 0.5)), 0.0, Color32::from_black_alpha(150));
            p.rect_filled(rect, 0.0, t.menubar_bg);
            let inner = rect.shrink2(vec2(mt.cw * 0.5, mt.rh * 0.25));
            p.rect_stroke(inner, 0.0, Stroke::new(1.0, t.menubar_fg), egui::StrokeKind::Inside);
            menu_content(ui, mi, inner.shrink2(vec2(0., mt.rh * 0.05)), height, draw);
        });
        if let Some(h) = hover_sel {
            self.menu = Some((mi, h));
        }
        if let Some(a) = clicked {
            self.menu = None;
            self.run_action(ctx, a);
            return;
        }
        // clique fora fecha o menu
        let menu_rect = area.response.rect;
        let (any_click, ptr) = ctx.input(|i| (i.pointer.any_click(), i.pointer.interact_pos()));
        if any_click && self.frame > self.menu_opened_frame + 1 {
            if let Some(pp) = ptr {
                if !menu_rect.contains(pp) && !menubar.contains(pp) {
                    self.menu = None;
                }
            }
        }
    }

    pub fn handle_menu_keys(&mut self, ctx: &egui::Context) {
        let Some((mi, sel)) = self.menu else { return };
        let items = self.menu_items(mi);
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            let egui::Event::Key { key, pressed: true, .. } = ev else { continue };
            match key {
                Key::Escape | Key::F9 | Key::F10 => {
                    self.menu = None;
                    return;
                }
                Key::ArrowLeft | Key::ArrowRight => {
                    let n = MENU_TITLES.len();
                    let ni = if key == Key::ArrowLeft { (mi + n - 1) % n } else { (mi + 1) % n };
                    self.menu = Some((ni, first_item(&self.menu_items(ni))));
                    return;
                }
                Key::ArrowUp | Key::ArrowDown => {
                    let n = items.len();
                    let mut s = sel;
                    for _ in 0..n {
                        s = if key == Key::ArrowUp { (s + n - 1) % n } else { (s + 1) % n };
                        if matches!(items[s], MenuItem::Item { .. }) {
                            break;
                        }
                    }
                    self.menu = Some((mi, s));
                    return;
                }
                Key::Enter | Key::Space => {
                    if let Some(MenuItem::Item { action, .. }) = items.get(sel) {
                        let a = action.clone();
                        self.menu = None;
                        self.run_action(ctx, a);
                    }
                    return;
                }
                _ => {}
            }
        }
    }

    // -----------------------------------------------------------------------
    // Painel

    pub fn draw_panel_classic(&mut self, ui: &mut egui::Ui, mt: &Metrics, rect: Rect, idx: usize) {
        let t = self.theme;
        let p = ui.painter().clone();
        let cw = mt.cw;
        let rh = mt.rh;
        let active = idx == self.active;
        p.rect_filled(rect, 0.0, t.panel_bg);

        // moldura dupla
        let outer = Rect::from_min_max(pos2(rect.left() + cw * 0.35, rect.top() + rh * 0.5), pos2(rect.right() - cw * 0.35, rect.bottom() - rh * 0.5));
        let inner_b = outer.shrink(3.0);
        let stroke = Stroke::new(1.0, t.border);
        p.rect_stroke(outer, 0.0, stroke, egui::StrokeKind::Inside);
        p.rect_stroke(inner_b, 0.0, stroke, egui::StrokeKind::Inside);

        let area = Rect::from_min_max(pos2(inner_b.left() + cw * 0.5, inner_b.top() + rh * 0.3), pos2(inner_b.right() - cw * 0.5, inner_b.bottom() - rh * 0.2));

        // título com o caminho
        let max_chars = ((outer.width() / cw) as usize).saturating_sub(6).max(5);
        let title = format!(" {} ", ellipsize_left(&fsutil::tilde(&self.panels[idx].path), max_chars));
        let title_w = title.chars().count() as f32 * cw;
        let title_rect = Rect::from_center_size(pos2(rect.center().x, outer.top() + 1.0), vec2(title_w, rh));
        let (tbg, tfg) = if active { (t.title_active_bg, t.title_active_fg) } else { (t.panel_bg, t.panel_fg) };
        p.rect_filled(title_rect, 0.0, tbg);
        p.text(title_rect.center(), Align2::CENTER_CENTER, &title, mt.font.clone(), tfg);

        // indicadores à esquerda/direita do título (como "<" e ".[^]>")
        p.text(pos2(outer.left() + cw, outer.top() + 1.0), Align2::LEFT_CENTER, "<", mt.font.clone(), t.panel_fg);
        let hist_r = Rect::from_center_size(pos2(outer.right() - cw * 4.0, outer.top() + 1.0), vec2(cw * 5.5, rh));
        p.rect_filled(hist_r, 0.0, t.panel_bg);
        p.text(hist_r.center(), Align2::CENTER_CENTER, ".[^]>", mt.font.clone(), t.panel_fg);

        // espaço livre no rodapé
        if let Some((free, total)) = self.panels[idx].space {
            let pct = if total > 0 { free as f64 * 100.0 / total as f64 } else { 0.0 };
            let s = format!(" {}/{} ({:.0}%) ", fsutil::human_size(free), fsutil::human_size(total), pct);
            let w = s.chars().count() as f32 * cw;
            let r = Rect::from_min_size(pos2(outer.right() - w - cw * 2.0, outer.bottom() - rh * 0.5), vec2(w, rh));
            p.rect_filled(r, 0.0, t.panel_bg);
            p.text(r.center(), Align2::CENTER_CENTER, s, mt.font.clone(), t.panel_fg);
        }

        let mode = self.panels[idx].mode;
        if matches!(mode, ListMode::Info | ListMode::QuickView) {
            self.geom[idx] = crate::app::PanelGeom { rect, ..Default::default() };
        }
        match mode {
            ListMode::Info => {
                self.draw_info(ui, mt, area, idx);
                self.panel_click(ui, rect, idx);
                return;
            }
            ListMode::QuickView => {
                self.draw_quickview(ui, mt, area, idx);
                self.panel_click(ui, rect, idx);
                return;
            }
            _ => {}
        }

        // linhas: cabeçalho, lista, separador, status
        let header = Rect::from_min_size(area.min, vec2(area.width(), rh));
        let status = Rect::from_min_max(pos2(area.left(), area.bottom() - rh), area.max);
        let sep_y = status.top() - rh * 0.5;
        let list = Rect::from_min_max(pos2(area.left(), header.bottom()), pos2(area.right(), sep_y - rh * 0.5));
        let rows = ((list.height() / rh).floor() as usize).max(1);
        let cols = if mode == ListMode::Brief { 2 } else { 1 };
        self.page_rows[idx] = rows;

        p.line_segment([pos2(inner_b.left(), sep_y), pos2(inner_b.right(), sep_y)], stroke);

        // colunas
        let total_chars = (area.width() / cw).floor() as usize;
        let size_w = 8usize;
        let date_w = 12usize;
        let perm_w = 10usize;
        let mut col_x: Vec<f32> = vec![];
        let header_names: Vec<(&str, f32, f32, Option<SortBy>)>;
        match mode {
            ListMode::Full => {
                let name_w = total_chars.saturating_sub(size_w + date_w + 2);
                let x1 = area.left() + name_w as f32 * cw;
                let x2 = x1 + cw + size_w as f32 * cw;
                col_x = vec![x1, x2];
                header_names = vec![
                    ("Nome", area.left(), x1, Some(SortBy::Name)),
                    ("Tamanho", x1 + cw, x2, Some(SortBy::Size)),
                    ("Modificado", x2 + cw, area.right(), Some(SortBy::Modified)),
                ];
            }
            ListMode::Long => {
                let name_w = total_chars.saturating_sub(perm_w + size_w + date_w + 3);
                let x0 = area.left() + perm_w as f32 * cw;
                let x1 = x0 + cw + size_w as f32 * cw;
                let x2 = x1 + cw + date_w as f32 * cw;
                col_x = vec![x0, x1, x2];
                let _ = name_w;
                header_names = vec![
                    ("Permissões", area.left(), x0, None),
                    ("Tamanho", x0 + cw, x1, Some(SortBy::Size)),
                    ("Modificado", x1 + cw, x2, Some(SortBy::Modified)),
                    ("Nome", x2 + cw, area.right(), Some(SortBy::Name)),
                ];
            }
            _ => {
                let mid = area.left() + ((total_chars / 2) as f32) * cw;
                col_x = vec![mid];
                header_names = vec![("Nome", area.left(), mid, Some(SortBy::Name)), ("Nome", mid + cw, area.right(), Some(SortBy::Name))];
            }
        }
        for x in &col_x {
            let xx = x + cw * 0.5;
            p.line_segment([pos2(xx, header.top()), pos2(xx, sep_y)], stroke);
        }
        let panel = &self.panels[idx];
        for (name, x0, x1, sort) in &header_names {
            let mut label = name.to_string();
            if *sort == Some(panel.sort) {
                label = format!("{}{}", if panel.reverse { "↓" } else { "↑" }, label);
            }
            p.text(pos2((x0 + x1) / 2.0, header.center().y), Align2::CENTER_CENTER, label, mt.font.clone(), t.header_fg);
        }

        // lista
        let visible = rows * cols;
        self.geom[idx] = crate::app::PanelGeom { rect, list, row_h: rh, rows, cols };
        {
            let panel = &mut self.panels[idx];
            panel.ensure_visible(visible);
        }
        let panel = &self.panels[idx];
        let n = panel.entries.len();
        for slot in 0..visible {
            let i = panel.top + slot;
            if i >= n {
                break;
            }
            let e = &panel.entries[i];
            let (c, r) = (slot / rows, slot % rows);
            let y = list.top() + r as f32 * rh;
            let (x0, x1) = if cols == 2 {
                if c == 0 { (area.left(), col_x[0]) } else { (col_x[0] + cw, area.right()) }
            } else {
                (area.left(), area.right())
            };
            let row = Rect::from_min_size(pos2(x0, y), vec2(x1 - x0, rh));
            let is_cursor = i == panel.cursor;
            let marked = panel.marked.contains(&e.name);
            let kind = fsutil::file_kind(e);
            let mut fg = match kind {
                FileKind::Dir => t.dir_fg,
                FileKind::Link => t.link_fg,
                FileKind::Exec => t.exec_fg,
                FileKind::Archive => t.archive_fg,
                FileKind::Media => t.media_fg,
                FileKind::Doc => t.doc_fg,
                FileKind::Temp => t.temp_fg,
                FileKind::Source => t.source_fg,
                FileKind::Normal => t.panel_fg,
            };
            if marked {
                fg = t.marked_fg;
            }
            if is_cursor && active {
                p.rect_filled(row, 0.0, t.cursor_bg);
                fg = if marked { t.marked_fg } else { t.cursor_fg };
                if marked && t.cursor_bg == Color32::from_rgb(0, 170, 170) {
                    fg = Color32::from_rgb(255, 255, 85);
                }
            } else if is_cursor && t.cursor_inactive_bg != t.panel_bg {
                p.rect_filled(row, 0.0, t.cursor_inactive_bg);
            }
            let name = format!("{}{}", e.prefix(), e.name);
            let size_s = if e.is_parent {
                "UP--DIR".to_string()
            } else if let Some(ds) = e.dir_size {
                fsutil::human_size(ds)
            } else if e.is_dir {
                "<DIR>".to_string()
            } else {
                fsutil::human_size(e.size)
            };
            match mode {
                ListMode::Full => {
                    let nchars = ((col_x[0] - area.left()) / cw) as usize;
                    p.text(pos2(area.left(), y), Align2::LEFT_TOP, ellipsize_mid(&name, nchars), mt.font.clone(), fg);
                    p.text(pos2(col_x[1] - cw * 0.0, y), Align2::RIGHT_TOP, &size_s, mt.font.clone(), fg);
                    p.text(pos2(col_x[1] + cw, y), Align2::LEFT_TOP, fsutil::format_time(e.modified), mt.font.clone(), fg);
                }
                ListMode::Long => {
                    p.text(pos2(area.left(), y), Align2::LEFT_TOP, fsutil::perm_string(e), mt.font.clone(), fg);
                    p.text(pos2(col_x[1], y), Align2::RIGHT_TOP, &size_s, mt.font.clone(), fg);
                    p.text(pos2(col_x[1] + cw, y), Align2::LEFT_TOP, fsutil::format_time(e.modified), mt.font.clone(), fg);
                    let nchars = ((area.right() - col_x[2]) / cw) as usize;
                    p.text(pos2(col_x[2] + cw, y), Align2::LEFT_TOP, ellipsize_mid(&name, nchars.saturating_sub(1)), mt.font.clone(), fg);
                }
                _ => {
                    let nchars = ((x1 - x0) / cw) as usize;
                    p.text(pos2(x0, y), Align2::LEFT_TOP, ellipsize_mid(&name, nchars), mt.font.clone(), fg);
                }
            }
        }
        if let Some(err) = &panel.error {
            p.text(list.center(), Align2::CENTER_CENTER, format!("Erro: {err}"), mt.font.clone(), t.marked_fg);
        } else if n == 0 {
            p.text(list.center(), Align2::CENTER_CENTER, "(vazio)", mt.font.clone(), t.panel_fg);
        }

        // resumo dos marcados sobre a linha separadora
        if let Some((bytes, count)) = panel.marked_summary() {
            let s = format!(" {} bytes em {} {} ", fsutil::pretty_bytes(bytes), count, if count == 1 { "arquivo" } else { "arquivos" });
            let w = s.chars().count() as f32 * cw;
            let r = Rect::from_center_size(pos2(area.center().x, sep_y), vec2(w, rh));
            p.rect_filled(r, 0.0, t.panel_bg);
            p.text(r.center(), Align2::CENTER_CENTER, s, mt.font.clone(), t.marked_fg);
        }

        // linha de status
        let total_chars = (status.width() / cw) as usize;
        if let Some(q) = &panel.quick_search {
            let s = format!("Busca: {q}_");
            p.rect_filled(status, 0.0, t.cursor_bg);
            p.text(status.left_center(), Align2::LEFT_CENTER, s, mt.font.clone(), t.cursor_fg);
        } else if let Some(e) = panel.current() {
            let mut s = if let Some(lt) = &e.link_target { format!("{} -> {}", e.name, lt) } else { e.name.clone() };
            if e.is_parent {
                s = "UP--DIR".into();
            }
            let right = if e.is_dir {
                e.dir_size.map(fsutil::human_size).unwrap_or_default()
            } else {
                format!("{} {}", fsutil::human_size(e.size), fsutil::perm_string(e))
            };
            let avail = total_chars.saturating_sub(right.chars().count() + 1);
            p.text(status.left_center(), Align2::LEFT_CENTER, ellipsize_mid(&s, avail), mt.font.clone(), t.panel_fg);
            p.text(status.right_center(), Align2::RIGHT_CENTER, right, mt.font.clone(), t.panel_fg);
        }
        if self.dirsize.as_ref().map(|d| d.side) == Some(idx) {
            let s = " calculando tamanhos... ";
            let w = s.chars().count() as f32 * cw;
            let r = Rect::from_min_size(pos2(outer.left() + cw * 2.0, outer.bottom() - rh * 0.5), vec2(w, rh));
            p.rect_filled(r, 0.0, t.panel_bg);
            p.text(r.center(), Align2::CENTER_CENTER, s, mt.font.clone(), t.marked_fg);
        }

        // mouse
        let resp = ui.interact(rect, egui::Id::new(("panel", idx)), Sense::click_and_drag());
        if !self.modal.is_none() || self.menu.is_some() {
            return;
        }
        let hover = resp.hover_pos();
        if let Some(hp) = hover {
            let scroll = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.5 {
                let accum = ui.ctx().data_mut(|d| {
                    let a = d.get_temp_mut_or_default::<f32>(egui::Id::new(("scroll", idx)));
                    *a += scroll;
                    let steps = (*a / rh).trunc();
                    *a -= steps * rh;
                    steps
                });
                if accum != 0.0 {
                    let panel = &mut self.panels[idx];
                    let max_top = panel.entries.len().saturating_sub(visible);
                    let nt = (panel.top as isize - accum as isize).clamp(0, max_top as isize) as usize;
                    panel.top = nt;
                    if panel.cursor < nt {
                        panel.cursor = nt;
                    } else if panel.cursor >= nt + visible {
                        panel.cursor = nt + visible - 1;
                    }
                }
            }
            let _ = hp;
        }
        if resp.clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                if header.contains(pp) {
                    self.active = idx;
                    for (_, x0, x1, sort) in &header_names {
                        if pp.x >= *x0 && pp.x <= *x1 {
                            if let Some(s) = sort {
                                let panel = &mut self.panels[idx];
                                if panel.sort == *s {
                                    panel.reverse = !panel.reverse;
                                } else {
                                    panel.sort = *s;
                                    panel.reverse = false;
                                }
                                panel.resort();
                            }
                        }
                    }
                    return;
                }
                if hist_r.contains(pp) {
                    self.active = idx;
                    self.run_action(&ui.ctx().clone(), Action::DirHistory);
                    return;
                } else if pp.x < outer.left() + cw * 2.0 && pp.y < outer.top() + rh {
                    self.panels[idx].history_back();
                    return;
                }
            }
        }
        let ctx = ui.ctx().clone();
        self.panel_pointer(&ctx, &resp, idx);
    }

    fn panel_click(&mut self, ui: &mut egui::Ui, rect: Rect, idx: usize) {
        let resp = ui.interact(rect, egui::Id::new(("panel", idx)), Sense::click());
        if resp.clicked() && self.modal.is_none() {
            // clicar num painel de informação ativa o outro
            self.active = 1 - idx;
        }
    }

    pub fn draw_info(&mut self, ui: &mut egui::Ui, mt: &Metrics, area: Rect, idx: usize) {
        let t = self.theme;
        let p = ui.painter();
        let other = &self.panels[1 - idx];
        let y = std::cell::Cell::new(area.top() + mt.rh * 0.5);
        let line = |s: String, color: Color32| {
            p.text(pos2(area.left() + mt.cw, y.get()), Align2::LEFT_TOP, s, mt.font.clone(), color);
            y.set(y.get() + mt.rh);
        };
        line("Informações".into(), t.header_fg);
        line(String::new(), t.panel_fg);
        let Some(e) = other.current() else {
            line("(nada selecionado)".into(), t.panel_fg);
            return;
        };
        let maxc = (area.width() / mt.cw) as usize - 14;
        line(format!("Arquivo:     {}", ellipsize_mid(&e.name, maxc)), t.dir_fg);
        line(format!("Local:       {}", ellipsize_left(&fsutil::tilde(&other.path), maxc)), t.panel_fg);
        let kind = if e.is_parent {
            "pasta superior".to_string()
        } else if e.is_link {
            format!("link -> {}", e.link_target.clone().unwrap_or_default())
        } else if e.is_dir {
            "pasta".into()
        } else if e.is_exec {
            "executável".into()
        } else {
            format!("arquivo {}", e.ext())
        };
        line(format!("Tipo:        {}", ellipsize_mid(&kind, maxc)), t.panel_fg);
        let size = if e.is_dir {
            e.dir_size.map(|s| format!("{} bytes ({})", fsutil::pretty_bytes(s), fsutil::human_size(s))).unwrap_or_else(|| "— (Ctrl+Espaço calcula)".into())
        } else {
            format!("{} bytes ({})", fsutil::pretty_bytes(e.size), fsutil::human_size(e.size))
        };
        line(format!("Tamanho:     {size}"), t.panel_fg);
        line(format!("Permissões:  {} ({:o})", fsutil::perm_string(e), e.mode & 0o7777), t.panel_fg);
        line(format!("Dono/grupo:  {}", fsutil::owner_name(&e.path)), t.panel_fg);
        let meta = std::fs::metadata(&e.path).ok();
        line(format!("Modificado:  {}", fsutil::format_time_full(e.modified)), t.panel_fg);
        line(format!("Acessado:    {}", fsutil::format_time_full(meta.as_ref().and_then(|m| m.accessed().ok()))), t.panel_fg);
        line(format!("Criado:      {}", fsutil::format_time_full(meta.as_ref().and_then(|m| m.created().ok()))), t.panel_fg);
        line(String::new(), t.panel_fg);
        if let Some((free, total)) = other.space {
            line(format!("Disco livre: {} de {}", fsutil::human_size(free), fsutil::human_size(total)), t.panel_fg);
            let pct = if total > 0 { 1.0 - free as f32 / total as f32 } else { 0.0 };
            let bar = Rect::from_min_size(pos2(area.left() + mt.cw, y.get() + 2.0), vec2(area.width() - mt.cw * 2.0, mt.rh * 0.6));
            p.rect_stroke(bar, 0.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * pct, bar.height())), 0.0, t.cursor_bg);
            y.set(y.get() + mt.rh);
        }
        let files = other.entries.iter().filter(|e| !e.is_dir).count();
        let dirs = other.entries.iter().filter(|e| e.is_dir && !e.is_parent).count();
        let total: u64 = other.entries.iter().map(|e| e.size).sum();
        line(format!("Na pasta:    {files} arquivos, {dirs} pastas, {}", fsutil::human_size(total)), t.panel_fg);
    }

    pub fn draw_quickview(&mut self, ui: &mut egui::Ui, mt: &Metrics, area: Rect, idx: usize) {
        let t = self.theme;
        let other = &self.panels[1 - idx];
        let Some(e) = other.current().cloned() else { return };
        let need = self.qv_cache.as_ref().map(|(p, _)| p != &e.path).unwrap_or(true);
        if need {
            let lines = quick_lines(&e);
            self.qv_cache = Some((e.path.clone(), lines));
        }
        let p = ui.painter();
        let (_, lines) = self.qv_cache.as_ref().unwrap();
        let maxc = (area.width() / mt.cw) as usize;
        let rows = (area.height() / mt.rh) as usize;
        p.text(pos2(area.left(), area.top()), Align2::LEFT_TOP, ellipsize_mid(&format!("Visualização: {}", e.name), maxc), mt.font.clone(), t.header_fg);
        for (i, l) in lines.iter().take(rows.saturating_sub(1)).enumerate() {
            let s: String = l.chars().take(maxc).collect();
            p.text(pos2(area.left(), area.top() + (i + 1) as f32 * mt.rh), Align2::LEFT_TOP, s, mt.font.clone(), t.panel_fg);
        }
    }

    fn draw_hint(&mut self, ui: &mut egui::Ui, mt: &Metrics, rect: Rect) {
        let t = self.theme;
        let now = ui.ctx().input(|i| i.time);
        if self.screenshot.is_none() && now - self.hint_time > 20.0 {
            self.hint_time = now;
            self.hint_index = (self.hint_index + 1) % HINTS.len();
        }
        ui.painter().text(pos2(rect.left() + mt.cw, rect.center().y), Align2::LEFT_CENTER, HINTS[self.hint_index], mt.font.clone(), t.hint_fg);
    }

    fn draw_cmdline(&mut self, ui: &mut egui::Ui, mt: &Metrics, rect: Rect) {
        let t = self.theme;
        let p = ui.painter();
        p.rect_filled(rect, 0.0, t.cmd_bg);
        let prompt = self.prompt();
        let maxc = (rect.width() / mt.cw) as usize;
        let full = format!("{}{}", prompt, self.cmdline);
        let n = full.chars().count();
        let shown: String = if n + 1 > maxc { full.chars().skip(n + 1 - maxc).collect() } else { full };
        let pr = p.text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, &shown, mt.font.clone(), t.cmd_fg);
        // cursor em bloco piscando
        let blink = (ui.ctx().input(|i| i.time) * 2.0) as i64 % 2 == 0 || self.screenshot.is_some();
        if blink && self.modal.is_none() {
            let c = Rect::from_min_size(pos2(pr.right(), rect.top() + 2.0), vec2(mt.cw, rect.height() - 4.0));
            p.rect_filled(c, 0.0, t.cmd_fg);
        }
        if self.screenshot.is_none() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        if self.cmd_job.is_some() {
            p.text(pos2(rect.right() - mt.cw, rect.center().y), Align2::RIGHT_CENTER, "executando...", mt.font.clone(), t.marked_fg);
        }
    }

    pub fn fkey_labels(&self) -> [&'static str; 10] {
        match &self.screen {
            Screen::Panels => ["Ajuda", "Menu", "Ver", "Editar", "Copiar", "Mover", "NvPasta", "Apagar", "Menus", "Sair"],
            Screen::Output => ["Ajuda", "", "", "", "", "", "", "", "", "Painéis"],
            Screen::Viewer(v) => [
                "Ajuda",
                if v.wrap { "SemQuebr" } else { "Quebrar" },
                "Sair",
                if v.hex { "Texto" } else { "Hex" },
                "IrPara",
                "",
                "Buscar",
                "",
                "Abrir",
                "Sair",
            ],
            Screen::Editor(_) => ["Ajuda", "Salvar", "", "", "", "", "Buscar", "", "", "Sair"],
        }
    }

    fn draw_fkeys(&mut self, ui: &mut egui::Ui, mt: &Metrics, rect: Rect) {
        let t = self.theme;
        let p = ui.painter().clone();
        p.rect_filled(rect, 0.0, t.fkey_num_bg);
        let labels = self.fkey_labels();
        let slot = rect.width() / 10.0;
        let mut clicked = None;
        for (i, label) in labels.iter().enumerate() {
            let x = rect.left() + i as f32 * slot;
            let num = format!("{}", i + 1);
            let num_w = 2.0 * mt.cw;
            p.text(pos2(x + num_w - mt.cw * 0.2, rect.center().y), Align2::RIGHT_CENTER, &num, mt.font.clone(), t.fkey_num_fg);
            let lr = Rect::from_min_max(pos2(x + num_w, rect.top()), pos2(x + slot - 1.0, rect.bottom()));
            p.rect_filled(lr, 0.0, t.fkey_lbl_bg);
            let maxc = (lr.width() / mt.cw) as usize;
            let l: String = label.chars().take(maxc).collect();
            p.text(pos2(lr.left(), lr.center().y), Align2::LEFT_CENTER, l, mt.font.clone(), t.fkey_lbl_fg);
            let r = Rect::from_min_max(pos2(x, rect.top()), pos2(x + slot, rect.bottom()));
            if ui.interact(r, egui::Id::new(("fkey", i)), Sense::click()).clicked() {
                clicked = Some(i + 1);
            }
        }
        if let Some(n) = clicked {
            if self.modal.is_none() && !self.job_blocks() {
                self.fkey(&ui.ctx().clone(), n);
            }
        }
    }

    /// Tecla de função (ou clique na barra inferior) conforme a tela atual.
    pub fn fkey(&mut self, ctx: &egui::Context, n: usize) {
        match &self.screen {
            Screen::Panels => {
                let a = [
                    Action::Help,
                    Action::UserMenu,
                    Action::View,
                    Action::Edit,
                    Action::Copy,
                    Action::Move,
                    Action::Mkdir,
                    Action::Delete,
                    Action::PullDown,
                    Action::Quit,
                ];
                self.menu = None;
                self.run_action(ctx, a[n - 1].clone());
            }
            Screen::Output => match n {
                1 => self.run_action(ctx, Action::Help),
                10 => self.screen = Screen::Panels,
                _ => {}
            },
            Screen::Viewer(_) => self.viewer_fkey(ctx, n),
            Screen::Editor(_) => self.editor_fkey(ctx, n),
        }
    }
}

fn pointer_moved(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.pointer.delta() != Vec2::ZERO)
}

fn first_item(items: &[MenuItem]) -> usize {
    items.iter().position(|i| matches!(i, MenuItem::Item { .. })).unwrap_or(0)
}

pub fn ellipsize_mid(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max || max < 4 {
        return s.chars().take(max.max(1)).collect();
    }
    let keep = max - 1;
    let head = keep / 2;
    let tail = keep - head;
    let a: String = s.chars().take(head).collect();
    let b: String = s.chars().skip(n - tail).collect();
    format!("{a}~{b}")
}

pub fn ellipsize_left(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let b: String = s.chars().skip(n - max + 3).collect();
    format!("...{b}")
}

fn quick_lines(e: &crate::fsutil::Entry) -> Vec<String> {
    if e.is_dir {
        let mut v = vec![];
        if let Ok(list) = fsutil::read_dir(&e.path) {
            let dirs = list.iter().filter(|x| x.is_dir).count();
            v.push(format!("{} itens ({} pastas)", list.len(), dirs));
            v.push(String::new());
            let mut list = list;
            list.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            for x in list.iter().take(300) {
                v.push(format!("{}{}", x.prefix(), x.name));
            }
        } else {
            v.push("(sem acesso)".into());
        }
        return v;
    }
    use std::io::Read;
    let mut buf = vec![];
    if let Ok(f) = std::fs::File::open(&e.path) {
        let _ = f.take(64 * 1024).read_to_end(&mut buf);
    }
    if buf[..buf.len().min(4096)].contains(&0) {
        return (0..buf.len().div_ceil(16).min(200)).map(|r| crate::viewer::hex_line(&buf, r)).collect();
    }
    String::from_utf8_lossy(&buf).lines().take(400).map(|l| l.replace('\t', "    ")).collect()
}

#[allow(dead_code)]
pub fn vec_pos(v: Vec2) -> Pos2 {
    pos2(v.x, v.y)
}
