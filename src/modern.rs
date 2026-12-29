//! Tema moderno. As áreas de interação usam os mesmos retângulos do desenho.
mod icons;

use crate::app::{Action, App, Screen};
use crate::fsutil;
use crate::native::finder_size;
use crate::panel::{ListMode, SortBy};
use crate::ui::{Metrics, cmd};
use eframe::egui::{self, Align2, Color32, FontId, Id, Margin, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use icons::{Icon, file_icon};
use std::path::{Path, PathBuf};

pub const SEARCH_ID: &str = "sidebar_search";
const WHITE: Color32 = Color32::WHITE;
struct ModernColors {
    ink: Color32,
    tint: Color32,
    selected: Color32,
    hover: Color32,
    disabled: Color32,
    sidebar: Color32,
    title: Color32,
    key: Color32,
    danger: Color32,
    danger_bg: Color32,
}

fn colors(ui: &egui::Ui) -> ModernColors {
    if ui.visuals().dark_mode {
        ModernColors {
            ink: rgb(207, 220, 240), tint: rgb(34, 55, 87), selected: rgb(160, 202, 255),
            hover: rgb(45, 72, 112), disabled: rgb(107, 126, 152), sidebar: rgb(19, 28, 43),
            title: rgb(29, 47, 74), key: rgb(34, 55, 87),
            danger: rgb(255, 154, 161), danger_bg: rgb(77, 36, 48),
        }
    } else {
        ModernColors {
            ink: rgb(49, 68, 94), tint: rgb(228, 238, 255), selected: rgb(26, 82, 187),
            hover: rgb(213, 229, 255), disabled: rgb(151, 163, 181), sidebar: rgb(249, 251, 254),
            title: rgb(241, 246, 255), key: rgb(237, 243, 254),
            danger: rgb(176, 58, 58), danger_bg: rgb(255, 235, 235),
        }
    }
}
const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn area(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

fn divider(p: &egui::Painter, rect: Rect, color: Color32) {
    p.hline(rect.x_range(), rect.bottom(), Stroke::new(1., color));
}

/// Corta o texto para caber na largura, terminando em "…".
pub fn fit(painter: &egui::Painter, text: &str, font: &FontId, max_w: f32) -> String {
    let w = |s: &str| painter.layout_no_wrap(s.to_string(), font.clone(), WHITE).size().x;
    if w(text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        if w(&s) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

/// Mantém visível a parte mais recente do comando ou o fim de um caminho.
fn tail(p: &egui::Painter, text: &str, font: &FontId, width: f32) -> String {
    fit(p, &text.chars().rev().collect::<String>(), font, width).chars().rev().collect()
}

#[derive(Clone, Copy)]
enum Style {
    Plain,
    Muted,
    Selected,
    OnNavy,
    Primary,
}

fn tool(ui: &mut egui::Ui, r: Rect, icon: Icon, label: &str, tip: &str, style: Style) -> bool {
    let enabled = !matches!(style, Style::Muted);
    let resp = ui.interact(r, ui.id().with(("tool", tip)), if enabled { Sense::click() } else { Sense::hover() });
    let hover = resp.hovered();
    let clear = Color32::TRANSPARENT;
    let c = colors(ui);
    let (fg, bg) = match style {
        Style::Plain => (c.ink, if hover { c.tint } else { clear }),
        Style::Muted => (c.disabled, clear),
        Style::Selected => (c.selected, if hover { c.hover } else { c.tint }),
        Style::OnNavy => (WHITE, Color32::from_white_alpha(if hover { 45 } else { 21 })),
        Style::Primary => (WHITE, if hover { rgb(50, 120, 255) } else { rgb(35, 103, 231) }),
    };
    let p = ui.painter();
    p.rect_filled(r, 6, bg);
    let font = FontId::proportional(13.5);
    let w = if label.is_empty() { 0. } else { p.layout_no_wrap(label.into(), font.clone(), fg).size().x + 8. };
    let center = r.center() - vec2(w * 0.5, 0.);
    icon.draw(p, center, fg);
    if w > 0. {
        p.text(center + vec2(16., 0.), Align2::LEFT_CENTER, label, font, fg);
    }
    let resp = resp.on_hover_text(tip);
    enabled && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

impl App {
    pub fn draw_main_modern(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mt = self.metrics(ui);
        let t = self.theme;
        let full = ui.max_rect();
        let mut actions = vec![];
        let top = area(full.left(), full.top(), full.width(), 54.);
        let titles = self.modern_header(ui, top, &mut actions);
        let keys = area(full.left(), full.bottom() - 44., full.width(), 44.);
        let body = Rect::from_min_max(top.left_bottom(), keys.right_top());
        ui.painter().rect_filled(body, 0, t.app_bg);
        let mut content = ui.new_child(egui::UiBuilder::new().max_rect(body));
        if self.menu.is_some() || !self.modal.is_none() || self.job_blocks() {
            content.disable();
        }
        let side_id = Id::new("modern_sidebar");
        let wide = full.width() >= 1000.;
        let visible = ctx.data(|d| d.get_temp::<bool>(side_id.with(wide))).unwrap_or(wide);
        if visible {
            egui::Panel::left("modern_places")
                .resizable(true)
                .default_size(212.)
                .size_range(184.0..=(full.width() - 560.).min(340.))
                .frame(egui::Frame::new().fill(colors(ui).sidebar).inner_margin(Margin::symmetric(12, 12)))
                .show(&mut content, |ui| self.draw_sidebar(ui, &mut actions));
        } else {
            ctx.memory_mut(|m| m.surrender_focus(Id::new(SEARCH_ID)));
        }
        egui::CentralPanel::no_frame().show(&mut content, |ui| {
            let center = ui.max_rect().shrink2(vec2(12., 0.));
            let bar = area(center.left(), center.top(), center.width(), 54.);
            if self.modern_toolbar(ui, bar, visible, &mut actions) {
                ctx.data_mut(|d| d.insert_temp(side_id.with(wide), !visible));
            }
            let cmd = area(center.left(), center.bottom() - 48., center.width(), 38.);
            let mut cards = Rect::from_min_max(bar.left_bottom(), cmd.right_top() - vec2(0., 8.));
            if matches!(self.screen, Screen::Output) {
                ui.painter().rect_filled(cards, 8, t.panel_bg);
                self.draw_output(ui, &mt, cards.shrink(8.));
            } else {
                if cards.height() > 320. {
                    let detail = area(cards.left(), cards.bottom() - 48., cards.width(), 48.);
                    self.modern_selection(ui, detail, &mut actions);
                    cards.max.y -= 48.;
                }
                let w = (cards.width() - 12.) / 2.;
                for idx in 0..2 {
                    let rect = area(cards.left() + idx as f32 * (w + 12.), cards.top(), w, cards.height());
                    ui.push_id(idx, |ui| self.draw_panel_modern(ui, &mt, rect, idx, &mut actions));
                }
            }
            self.draw_cmd_modern(ui, cmd);
        });
        let key = self.modern_keys(ui, keys);
        if self.menu.is_none() && self.modal.is_none() && !self.job_blocks() {
            if let Some(n) = key {
                self.fkey(&ctx, n);
            }
            for a in actions {
                self.run_action(&ctx, a);
            }
        }
        if self.menu.is_some() {
            self.draw_dropdown(&ctx, &mt, titles);
        }
        self.draw_flash(&ctx, &mt, pos2(full.center().x, full.bottom() - 110.));
    }

    fn modern_header(&mut self, ui: &mut egui::Ui, r: Rect, actions: &mut Vec<Action>) -> Rect {
        let t = self.theme;
        let p = ui.painter().clone();
        p.rect_filled(r, 0, t.menubar_bg);
        let mark = pos2(r.left() + 30., r.center().y);
        p.rect_filled(Rect::from_center_size(mark, vec2(30., 30.)), 8, rgb(42, 107, 230));
        Icon::Panels.draw(&p, mark, WHITE);
        let name = if r.width() < 950. { concat!("MRC v", env!("CARGO_PKG_VERSION")) } else { crate::APP_TITLE };
        let brand = p.text(mark + vec2(25., 0.), Align2::LEFT_CENTER, name, FontId::proportional(17.), WHITE);
        let menu = area(brand.right() + 24., r.top() + 12., 410., 30.);
        let titles = self.draw_menu_titles_gui(ui, menu, (WHITE, rgb(44, 65, 98), t.dialog_bg, t.panel_fg));
        let mut x = r.right() - 16.;
        let full = x - titles.right() > 355.;
        for (icon, label, w, tip, style, action) in [
            (Icon::Plus, "Nova pasta", 120., "Criar pasta (F7)", Style::Primary, Action::Mkdir),
            (Icon::Search, "Buscar", 96., "Buscar arquivos (Ctrl+F)", Style::OnNavy, Action::FindFile),
            (
                Icon::Server,
                "SCP / SSH",
                112.,
                concat!("Conectar via SCP / SSH (", cmd!("K"), ")"),
                Style::OnNavy,
                Action::SshConnect(self.active),
            ),
        ] {
            let width = if full { w } else { 36. };
            x -= width;
            if tool(ui, area(x, r.top() + 10., width, 34.), icon, if full { label } else { "" }, tip, style) {
                actions.push(action);
            }
            x -= 8.;
        }
        titles
    }

    fn modern_toolbar(&mut self, ui: &mut egui::Ui, r: Rect, visible: bool, actions: &mut Vec<Action>) -> bool {
        let mut x = r.left();
        let mut slot = |w| {
            let rect = area(x, r.top() + 11., w, 32.);
            x += w + 3.;
            rect
        };
        let toggle =
            tool(ui, slot(32.), Icon::Side, "", if visible { "Recolher barra lateral" } else { "Mostrar barra lateral" }, Style::Plain);
        let a = self.active;
        let nav = |enabled| if enabled { Style::Plain } else { Style::Muted };
        let p = &mut self.panels[a];
        if tool(ui, slot(32.), Icon::Back, "", "Voltar (Alt+Y)", nav(p.hist_pos > 0)) {
            p.history_back();
        }
        if tool(ui, slot(32.), Icon::Next, "", "Avançar (Alt+U)", nav(p.hist_pos + 1 < p.history.len())) {
            p.history_forward();
        }
        if tool(ui, slot(32.), Icon::Up, "", "Pasta acima (Backspace)", Style::Plain) {
            p.go_parent();
        }
        if tool(ui, slot(32.), Icon::Reload, "", "Atualizar (Ctrl+R)", Style::Plain) {
            actions.push(Action::Reload);
        }
        if tool(ui, slot(32.), Icon::Swap, "", "Trocar painéis (Ctrl+U)", Style::Plain) {
            actions.push(Action::Swap);
        }
        let selected = |on| if on { Style::Selected } else { Style::Plain };
        let wide = r.width() >= 744.;
        if tool(
            ui,
            slot(if wide { 95. } else { 32. }),
            Icon::Eye,
            if wide { "Ocultos" } else { "" },
            "Mostrar arquivos ocultos (Ctrl+H)",
            selected(self.cfg.show_hidden),
        ) {
            actions.push(Action::ToggleHidden);
        }
        let other = 1 - a;
        let mode = self.panels[other].mode;
        let output = matches!(self.screen, Screen::Output);
        let mut right = r.right();
        for (icon, label, w, tip, target) in [
            (Icon::Terminal, "Saída", 82., "Saída dos comandos (Ctrl+O)", None),
            (Icon::Preview, "Prévia", 88., "Visualização rápida", Some(ListMode::QuickView)),
            (Icon::Info, "Informações", 126., "Informações do item", Some(ListMode::Info)),
            (Icon::Panels, "Arquivos", 106., "Exibir os dois painéis", Some(ListMode::Full)),
        ] {
            let on = match target {
                None => output,
                Some(ListMode::Full) => !output && !matches!(mode, ListMode::Info | ListMode::QuickView),
                Some(m) => !output && mode == m,
            };
            let width = if wide { w } else { 36. };
            right -= width;
            if tool(ui, area(right, r.top() + 11., width, 32.), icon, if wide { label } else { "" }, tip, selected(on)) {
                if let Some(m) = target {
                    self.screen = Screen::Panels;
                    if m != ListMode::Full || matches!(mode, ListMode::Info | ListMode::QuickView) {
                        actions.push(Action::SetMode(other, if on { ListMode::Full } else { m }));
                    }
                } else {
                    actions.push(Action::ShowOutput);
                }
            }
            right -= 3.;
        }
        toggle
    }

    fn draw_sidebar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let t = self.theme;
        let (search, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::hover());
        let id = Id::new(SEARCH_ID);
        let focused = ui.memory(|m| m.has_focus(id));
        ui.painter().rect_filled(search, 7, t.panel_bg);
        ui.painter().rect_stroke(search, 7, Stroke::new(1., if focused { t.accent } else { t.border }), StrokeKind::Inside);
        Icon::Search.draw(ui.painter(), search.left_center() + vec2(17., 0.), t.muted_fg);
        let resp = ui.put(
            search.shrink2(vec2(6., 7.)).with_min_x(search.left() + 32.),
            egui::TextEdit::singleline(&mut self.side_search)
                .frame(egui::Frame::NONE)
                .font(FontId::proportional(13.))
                .id(id)
                .hint_text("Filtrar locais")
                .desired_width(f32::INFINITY),
        );
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (focused || resp.has_focus()) && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.side_search.clear();
            resp.surrender_focus();
        }
        let q = self.side_search.trim().to_lowercase();
        let home = fsutil::home_dir();
        let matches = |p: &PathBuf| {
            q.is_empty() || p.to_string_lossy().to_lowercase().contains(&q) || place(p, home.as_deref()).1.to_lowercase().contains(&q)
        };
        let mut recent: Vec<PathBuf> = vec![];
        for path in self.panels[self.active].history.iter().rev() {
            if !recent.contains(path) && !self.cfg.hotlist.contains(path) && matches(path) {
                recent.push(path.clone());
            }
            if recent.len() == 6 {
                break;
            }
        }
        let sections = [
            ("FAVORITOS", self.cfg.hotlist.iter().filter(|p| matches(p)).cloned().collect::<Vec<_>>()),
            ("VOLUMES", volumes().into_iter().filter(matches).collect()),
            ("RECENTES", recent),
        ];
        let typed = crate::app::expand_tilde(self.side_search.trim());
        let typed_dir = !q.is_empty() && typed.is_absolute() && typed.is_dir();
        let mut go = None;
        if enter {
            go = if typed_dir { Some(typed.clone()) } else { sections.iter().flat_map(|s| s.1.iter()).next().cloned() };
        }
        let panel = &self.panels[self.active];
        let height = ui.available_height() - 46.;
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(height).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            if typed_dir && side_item(ui, &t, Icon::Folder, "Ir para esta pasta", &fsutil::tilde(&typed), false).clicked() {
                go = Some(typed.clone());
            }
            for (title, paths) in &sections {
                if paths.is_empty() && *title != "FAVORITOS" {
                    continue;
                }
                ui.add_space(12.);
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::hover());
                ui.painter().text(r.left_center() + vec2(9., 0.), Align2::LEFT_CENTER, title, FontId::proportional(11.5), t.muted_fg);
                if *title == "FAVORITOS"
                    && tool(
                        ui,
                        area(r.right() - 28., r.top(), 28., 28.),
                        Icon::Plus,
                        "",
                        "Adicionar pasta atual aos favoritos",
                        Style::Plain,
                    )
                {
                    actions.push(Action::AddHotlist);
                }
                for path in paths {
                    let (icon, mut name) = place(path, home.as_deref());
                    let icon = match *title {
                        "VOLUMES" => {
                            if path == Path::new("/") {
                                name = "Disco local".into();
                            }
                            Icon::Drive
                        }
                        "RECENTES" => Icon::Clock,
                        _ => icon,
                    };
                    if side_item(ui, &t, icon, &name, &fsutil::tilde(path), *path == panel.path).clicked() {
                        go = Some(path.clone());
                    }
                }
            }
            if !typed_dir && sections.iter().all(|s| s.1.is_empty()) {
                ui.weak("Nenhum local encontrado");
            }
        });
        ui.add_space(6.);
        if let Some(ssh) = &panel.ssh {
            if side_item(ui, &t, Icon::Server, "Desconectar SSH", &ssh.label(), true).clicked() {
                actions.push(Action::SshDisconnect(self.active));
            }
        } else if side_item(ui, &t, Icon::Settings, "Configurações", crate::APP_TITLE, false)
            .clicked()
        {
            actions.push(Action::Config);
        }
        if let Some(p) = go {
            self.side_search.clear();
            ui.memory_mut(|m| m.surrender_focus(egui::Id::new(SEARCH_ID)));
            if !self.act().chdir(p) {
                let e = self.panels[self.active].error.take().unwrap_or_default();
                self.message("Abrir pasta", e, true);
            }
        }
    }

    fn modern_selection(&mut self, ui: &mut egui::Ui, r: Rect, actions: &mut Vec<Action>) {
        let t = self.theme;
        let Some(e) = self.panels[self.active].current() else { return };
        let wide = r.width() > 930.;
        let mut right = r.right();
        let mut open = false;
        for (icon, label, w, tip, action) in [
            (Icon::Lock, if cfg!(windows) { "Só leitura" } else { "Permissões" }, 114., "Permissões do item", Some(Action::Chmod)),
            (Icon::Copy, "Copiar caminho", 143., "Copiar caminho", Some(Action::CopyPath)),
            (Icon::Edit, "Renomear", 109., "Renomear aqui (Shift+F6)", Some(Action::RenameHere)),
            (Icon::Link, "Abrir", 82., "Abrir (Enter)", None),
        ] {
            let width = if wide || action.is_none() { w } else { 34. };
            right -= width;
            let style = if e.is_parent && matches!(action, Some(Action::Chmod | Action::RenameHere)) { Style::Muted } else { Style::Plain };
            if tool(ui, area(right, r.top() + 9., width, 30.), icon, if width > 34. { label } else { "" }, tip, style) {
                if let Some(a) = action {
                    actions.push(a);
                } else {
                    open = true;
                }
            }
            right -= 3.;
        }
        let p = ui.painter();
        file_icon(p, r.left_center() + vec2(14., 0.), e, t.accent);
        let title = if e.is_parent { "Pasta acima" } else { &e.name };
        let details = if e.is_parent {
            fsutil::tilde(&e.path)
        } else {
            let size = if e.is_dir { e.dir_size.map(finder_size).unwrap_or_else(|| "Pasta".into()) } else { finder_size(e.size) };
            format!("{size}   ·   {}   ·   {}", fsutil::format_time_full(e.modified), fsutil::perm_string(e))
        };
        for (text, dy, size, fg) in [(title, -9., 14., t.panel_fg), (details.as_str(), 9., 12., t.muted_fg)] {
            let font = FontId::proportional(size);
            p.text(r.left_center() + vec2(33., dy), Align2::LEFT_CENTER, fit(p, text, &font, right - r.left() - 42.), font, fg);
        }
        if open {
            self.enter_current();
        }
    }

    fn modern_keys(&self, ui: &mut egui::Ui, r: Rect) -> Option<usize> {
        let t = self.theme;
        let p = ui.painter();
        let c = colors(ui);
        p.rect_filled(r, 0, t.panel_bg);
        p.hline(r.x_range(), r.top(), Stroke::new(1., t.border));
        let w = (r.width() - 16.) / 10.;
        let mut clicked = None;
        for (i, mut label) in self.fkey_labels().into_iter().enumerate() {
            if label.is_empty() {
                continue;
            }
            if i == 6 {
                label = if w > 106. { "Nova pasta" } else { "Pasta" };
            }
            let n = i + 1;
            let key = format!("F{n}");
            let cell = area(r.left() + 8. + i as f32 * w, r.top() + 5., w - 1., 34.);
            let resp = ui.interact(cell, Id::new(("modern_key", n)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.hovered() {
                p.rect_filled(cell, 6, c.tint);
            }
            if resp.clicked() {
                clicked = Some(n);
            }
            let fg = if i == 7 { c.danger } else { t.accent };
            let compact = w < 90.;
            let font = FontId::proportional(if compact { 11.5 } else { 13.5 });
            let gap = if compact { 3. } else { 7. };
            let label_w = p.layout_no_wrap(label.to_owned(), font.clone(), c.ink).size().x;
            let cap = if compact { 23. } else { 28. };
            let start = cell.center().x - (label_w + cap + gap) * 0.5;
            let badge = area(start, cell.center().y - 10., cap, 20.);
            p.rect_filled(badge, 4, if i == 7 { c.danger_bg } else { c.key });
            p.text(badge.center(), Align2::CENTER_CENTER, key, FontId::monospace(11.5), fg);
            p.text(badge.right_center() + vec2(gap, 0.), Align2::LEFT_CENTER, label, font, if i == 7 { fg } else { c.ink });
        }
        clicked
    }

    fn draw_cmd_modern(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let t = self.theme;
        let p = ui.painter().with_clip_rect(rect);
        let focused = self.modal.is_none() && self.menu.is_none() && !ui.memory(|m| m.has_focus(Id::new(SEARCH_ID)));
        p.rect_filled(rect, 7, t.cmd_bg);
        p.rect_stroke(rect, 7, Stroke::new(1., if focused && !self.cmdline.is_empty() { t.accent } else { t.border }), StrokeKind::Inside);
        Icon::Terminal.draw(&p, rect.left_center() + vec2(20., 0.), t.accent);
        let mono = FontId::monospace(13.);
        let prompt = tail(&p, &self.prompt(), &mono, rect.width() * 0.4);
        let pr = p.text(rect.left_center() + vec2(39., 0.), Align2::LEFT_CENTER, prompt, mono.clone(), colors(ui).ink);
        let text = tail(&p, &self.cmdline, &mono, rect.right() - pr.right() - 20.);
        let tr = p.text(pr.right_center() + vec2(4., 0.), Align2::LEFT_CENTER, text, mono, t.cmd_fg);
        let now = ui.input(|i| i.time);
        if focused && ((now * 2.) as i64 % 2 == 0 || self.screenshot.is_some()) {
            p.vline(tr.right() + 1., rect.center().y - 8. ..=rect.center().y + 8., Stroke::new(1.5, t.accent));
        }
        if self.cmdline.is_empty() {
            let hint = if self.cmd_job.is_some() {
                "Executando comando…"
            } else if self.dirsize.is_some() {
                "Calculando tamanhos…"
            } else if self.cfg.show_hints {
                crate::ui::HINTS[self.hint_index].trim_start_matches("Dica: ")
            } else {
                "Digite um comando e pressione Enter"
            };
            if self.screenshot.is_none() && now - self.hint_time > 20. {
                self.hint_time = now;
                self.hint_index = (self.hint_index + 1) % crate::ui::HINTS.len();
            }
            let font = FontId::proportional(13.);
            p.text(
                pr.right_center() + vec2(15., 0.),
                Align2::LEFT_CENTER,
                fit(&p, hint, &font, rect.right() - pr.right() - 30.),
                font,
                t.muted_fg,
            );
        }
        if self.screenshot.is_none() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        if ui.interact(rect, Id::new("m_cmd"), Sense::click()).clicked() {
            ui.memory_mut(|m| m.surrender_focus(Id::new(SEARCH_ID)));
        }
    }

    fn draw_panel_modern(&mut self, ui: &mut egui::Ui, mt: &Metrics, rect: Rect, idx: usize, actions: &mut Vec<Action>) {
        let t = self.theme;
        let active = idx == self.active;
        let p = ui.painter().with_clip_rect(rect);
        let panel = &self.panels[idx];
        let mode = panel.mode;
        let preview = matches!(mode, ListMode::Info | ListMode::QuickView);
        let title_h = if rect.height() < 340. { 48. } else { 60. };
        let title = area(rect.left(), rect.top(), rect.width(), title_h);
        let border = if active { t.accent } else { t.border };
        let c = colors(ui);
        p.rect_filled(rect, 9, t.panel_bg);
        p.rect_filled(title, egui::CornerRadius { nw: 9, ne: 9, sw: 0, se: 0 }, if active { c.title } else { t.panel_bg });
        divider(&p, title, t.border);
        p.rect_stroke(rect, 9, Stroke::new(if active { 1.5 } else { 1. }, border), StrokeKind::Inside);
        let body = rect.shrink(9.).with_min_y(title.bottom() + 1.);
        let path = if panel.is_remote() { panel.display_path() } else { fsutil::tilde(&panel.path) };
        let name = if preview {
            mode.label().into()
        } else {
            panel.path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone())
        };
        let icon = match mode {
            ListMode::Info => Icon::Info,
            ListMode::QuickView => Icon::Eye,
            _ if panel.is_remote() => Icon::Server,
            _ => Icon::Folder,
        };
        let tint = if active { t.accent } else { c.ink };
        let at = title.left_center() + vec2(28., 0.);
        p.rect_filled(Rect::from_center_size(at, vec2(32., 32.)), 8, if active { c.tint } else { t.app_bg });
        icon.draw(&p, at, tint);
        let mut end = title.right() - 12.;
        if !preview {
            end -= 30.;
            if tool(
                ui,
                area(end, title.center().y - 15., 30., 30.),
                Icon::Filter,
                "",
                "Filtrar por padrão",
                if panel.filter.is_empty() { Style::Plain } else { Style::Selected },
            ) {
                self.active = idx;
                actions.push(Action::Filter(idx));
            }
            end -= 32.;
            if crate::ui::quick_cd_button(ui, idx, area(end, title.center().y - 15., 30., 30.), c.ink) {
                self.active = idx;
                actions.push(Action::QuickCd);
            }
        }
        if active && title.width() > 340. {
            let badge = area(end - 68., title.center().y - 11., 62., 22.);
            p.rect_filled(badge, 11, c.tint);
            p.circle_filled(badge.left_center() + vec2(12., 0.), 3., t.accent);
            p.text(badge.center() + vec2(5., 0.), Align2::CENTER_CENTER, "Ativo", FontId::proportional(12.), t.accent);
            end = badge.left();
        }
        let sub = if preview { self.panels[1 - idx].current().map(|e| e.name.clone()).unwrap_or_default() } else { path };
        for (text, y, font, fg) in [(&name, -9., 17., tint), (&sub, 10., 12., t.muted_fg)] {
            let f = FontId::proportional(font);
            let width = end - title.left() - 62.;
            let shown = if y > 0. && !panel.is_remote() { tail(&p, text, &f, width) } else { fit(&p, text, &f, width) };
            p.text(title.left_center() + vec2(55., y), Align2::LEFT_CENTER, shown, f, fg);
        }
        let title_resp = ui.interact(title.with_max_x(end), Id::new(("mpath", idx)), Sense::click()).on_hover_text(&sub);
        if title_resp.clicked() && !preview && self.modal.is_none() && self.menu.is_none() {
            self.active = idx;
        }
        if preview {
            self.geom[idx] = crate::app::PanelGeom { rect, ..Default::default() };
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
            child.set_clip_rect(body);
            if mode == ListMode::Info {
                self.draw_info(&mut child, mt, body, idx);
            } else {
                self.draw_quickview(&mut child, mt, body, idx);
            }
            return;
        }
        let brief = mode == ListMode::Brief;
        let cols = if brief { 2 } else { 1 };
        let row_font = FontId::proportional(self.cfg.font_size.clamp(10., 24.));
        let row_h = (row_font.size + 10.).max(24.);
        let header = area(body.left(), body.top(), body.width(), 28.);
        let footer = area(body.left(), rect.bottom() - 35., body.width(), 34.);
        let list = Rect::from_min_max(header.left_bottom() + vec2(0., 3.), footer.right_top() - vec2(0., 2.));
        let rows = ((list.height() / row_h).floor() as usize).max(1);
        self.page_rows[idx] = rows;
        let columns = Columns::new(header, mode);
        let mut header_cols = vec![(SortBy::Name, columns.name, "Nome")];
        if let Some(r) = columns.size {
            header_cols.push((SortBy::Size, r, "Tamanho"));
        }
        if let Some(r) = columns.date {
            header_cols.push((SortBy::Modified, r, "Modificado"));
        }
        let small = FontId::proportional(12.5);
        let hover_pos = ui.ctx().pointer_hover_pos();
        let free = self.modal.is_none() && self.menu.is_none() && !self.job_blocks();
        for &(sort, r, label) in &header_cols {
            let sorted = panel.sort == sort;
            let fg = if sorted { t.accent } else { t.header_fg };
            if free && hover_pos.is_some_and(|pt| r.contains(pt)) {
                p.rect_filled(r, 4, c.tint);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let at = match sort {
                SortBy::Name => r.left_center() + vec2(46., 0.),
                SortBy::Size => r.right_center() - vec2(if sorted { 15. } else { 0. }, 0.),
                _ => r.left_center(),
            };
            let align = if sort == SortBy::Size { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
            let text = p.text(at, align, label, small.clone(), fg);
            if sorted {
                let center = text.right_center() + vec2(9., 0.);
                let dy = if panel.reverse { -2. } else { 2. };
                p.add(egui::Shape::line(vec![center + vec2(-4., dy), center - vec2(0., dy), center + vec2(4., dy)], Stroke::new(1.5, fg)));
            }
        }
        if let Some(r) = columns.perm {
            p.text(r.left_center(), Align2::LEFT_CENTER, "Permissões", small.clone(), t.header_fg);
        }
        divider(&p, header, t.border);
        let visible = rows * cols;
        self.panels[idx].ensure_visible(visible);
        self.geom[idx] = crate::app::PanelGeom { rect, list, row_h, rows, cols };
        let panel = &self.panels[idx];
        let n = panel.entries.len();
        for i in panel.top..(panel.top + visible).min(n) {
            let e = &panel.entries[i];
            let row = self.row_rect(idx, i).unwrap().shrink2(vec2(if brief { 1. } else { 0. }, 0.));
            let marked = panel.marked.contains(&e.name);
            let cursor = i == panel.cursor;
            let hovered = free && hover_pos.is_some_and(|pt| row.contains(pt));
            let dark = active && cursor;
            let (bg, fg, secondary) = if dark {
                (t.cursor_bg, WHITE, rgb(230, 240, 255))
            } else if marked {
                (t.marked_bg, t.marked_fg, t.marked_fg)
            } else {
                (
                    if cursor {
                        t.cursor_inactive_bg
                    } else if hovered {
                        t.app_bg
                    } else {
                        t.panel_bg
                    },
                    t.panel_fg,
                    t.muted_fg,
                )
            };
            p.rect_filled(row, 5, bg);
            let check = Rect::from_center_size(row.left_center() + vec2(10., 0.), vec2(14., 14.));
            if marked {
                p.rect_filled(check, 4, rgb(255, 190, 62));
                Icon::Check.draw(&p, check.center(), rgb(87, 51, 0));
            } else if !e.is_parent && (hovered || !panel.marked.is_empty()) {
                p.rect_stroke(check, 4, Stroke::new(1., if dark { WHITE } else { rgb(161, 176, 197) }), StrokeKind::Inside);
            }
            file_icon(&p, row.left_center() + vec2(31., 0.), e, if dark { WHITE } else { t.muted_fg });
            let label = if e.is_parent {
                "Pasta acima".into()
            } else if let Some(link) = &e.link_target {
                format!("{} -> {link}", e.name)
            } else {
                e.name.clone()
            };
            let end = if brief { row.right() } else { columns.name.right() };
            let shown = fit(&p, &label, &row_font, end - row.left() - 50.);
            if hovered && shown != label {
                ui.interact(row, Id::new(("modern_full_name", idx, i)), Sense::hover()).on_hover_text(label);
            }
            p.text(row.left_center() + vec2(46., 0.), Align2::LEFT_CENTER, shown, row_font.clone(), fg);
            if let Some(r) = columns.size {
                let size = if e.is_dir { e.dir_size.map(finder_size).unwrap_or_default() } else { finder_size(e.size) };
                p.text(pos2(r.right(), row.center().y), Align2::RIGHT_CENTER, size, FontId::proportional(13.), secondary);
            }
            if let Some(r) = columns.date.filter(|_| !e.is_parent) {
                p.text(
                    pos2(r.left(), row.center().y),
                    Align2::LEFT_CENTER,
                    fsutil::format_time(e.modified),
                    FontId::proportional(13.),
                    secondary,
                );
            }
            if let Some(r) = columns.perm.filter(|_| !e.is_parent) {
                p.text(pos2(r.left(), row.center().y), Align2::LEFT_CENTER, fsutil::perm_string(e), FontId::monospace(12.), secondary);
            }
        }
        if let Some(err) = &panel.error {
            p.text(list.center(), Align2::CENTER_CENTER, fit(&p, err, &small, list.width()), small.clone(), c.danger);
        } else if n == 0 {
            p.text(list.center(), Align2::CENTER_CENTER, "Pasta vazia", small.clone(), t.muted_fg);
        }
        if n > visible {
            let h = (list.height() * visible as f32 / n as f32).max(22.);
            let y = list.top() + (list.height() - h) * panel.top as f32 / (n - visible) as f32;
            p.rect_filled(area(list.right() + 2., y, 4., h), 2, rgb(176, 193, 216));
        }
        p.hline(footer.x_range(), footer.top(), Stroke::new(1., t.border));
        let count = n - usize::from(panel.entries.first().is_some_and(|e| e.is_parent));
        let (summary, color) = if let Some(q) = &panel.quick_search {
            (format!("Busca rápida: {q}"), t.accent)
        } else if !panel.marked.is_empty() {
            // Uma pasta sem tamanho calculado não deve entrar no total com o tamanho da entrada.
            let cnt = panel.marked.len();
            let noun = if cnt == 1 { "marcado" } else { "marcados" };
            let total = panel
                .entries
                .iter()
                .filter(|e| panel.marked.contains(&e.name))
                .map(|e| if e.is_dir { e.dir_size } else { Some(e.size) })
                .sum::<Option<u64>>();
            let size = total.map(finder_size).unwrap_or_else(|| "tamanho não calculado".into());
            (format!("{cnt} {noun}  ·  {size}"), t.marked_fg)
        } else if !panel.filter.is_empty() {
            (format!("Filtro: {}", panel.filter), t.accent)
        } else {
            let noun = if count == 1 { "item" } else { "itens" };
            (format!("{count} {noun}"), t.muted_fg)
        };
        let mut end = footer.right() - 4.;
        if let Some((free, total)) = panel.space.filter(|_| footer.width() > 360. || color == t.muted_fg) {
            if footer.width() > 390. && total > 0 {
                let used = (1. - free as f32 / total as f32).clamp(0., 1.);
                let track = area(end - 64., footer.center().y - 2.5, 64., 5.);
                p.rect_filled(track, 3, t.border);
                p.rect_filled(track.with_max_x(track.left() + 64. * used), 3, if used > 0.9 { t.error_bg } else { rgb(39, 150, 141) });
                end -= 74.;
            }
            end = p
                .text(
                    pos2(end, footer.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{} livres", finder_size(free)),
                    small.clone(),
                    t.muted_fg,
                )
                .left()
                - 10.;
        }
        p.text(footer.left_center() + vec2(5., 0.), Align2::LEFT_CENTER, fit(&p, &summary, &small, end - footer.left() - 5.), small, color);

        let resp = ui.interact(rect.with_min_y(header.top()), Id::new(("mpanel", idx)), Sense::click_and_drag());
        if !free {
            return;
        }
        if resp.hovered() {
            let scroll = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.5 {
                let steps = ui.ctx().data_mut(|d| {
                    let a = d.get_temp_mut_or_default::<f32>(egui::Id::new(("mscroll", idx)));
                    *a += scroll;
                    let s = (*a / row_h).trunc();
                    *a -= s * row_h;
                    s
                });
                if steps != 0.0 {
                    let panel = &mut self.panels[idx];
                    let max_top = panel.entries.len().saturating_sub(visible);
                    let nt = (panel.top as isize - steps as isize).clamp(0, max_top as isize) as usize;
                    panel.top = nt;
                    if panel.cursor < nt {
                        panel.cursor = nt;
                    } else if panel.cursor >= nt + visible {
                        panel.cursor = nt + visible - 1;
                    }
                }
            }
        }
        if resp.clicked()
            && let Some(pt) = resp.interact_pointer_pos()
            && header.contains(pt)
        {
            self.active = idx;
            for (sort, r, _) in header_cols {
                if r.contains(pt) {
                    let panel = &mut self.panels[idx];
                    panel.reverse = panel.sort == sort && !panel.reverse;
                    panel.sort = sort;
                    panel.resort();
                    break;
                }
            }
            return;
        }
        self.panel_pointer(ui.ctx(), &resp, idx);
    }
}

/// A lista longa prioriza permissões. Em janelas pequenas, preserva o espaço dos nomes.
struct Columns {
    name: Rect,
    size: Option<Rect>,
    date: Option<Rect>,
    perm: Option<Rect>,
}

impl Columns {
    fn new(header: Rect, mode: ListMode) -> Self {
        let mut end = header.right() - 5.;
        let mut take = |w: f32| {
            let r = area(end - w, header.top(), w, header.height());
            end -= w + 14.;
            r
        };
        let brief = mode == ListMode::Brief;
        let long = mode == ListMode::Long;
        let date = (!brief && header.width() >= if long { 468. } else { 370. }).then(|| take(101.));
        let size = (!brief && header.width() >= if long { 330. } else { 230. }).then(|| take(78.));
        let perm = long.then(|| take(84.));
        let name = header.with_max_x(if brief { header.center().x } else { end });
        Self { name, size, date, perm }
    }
}

fn place(path: &Path, home: Option<&Path>) -> (Icon, String) {
    if Some(path) == home {
        return (Icon::Home, "Início".into());
    }
    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
    if path.parent() == home {
        match name.as_ref() {
            "Desktop" => return (Icon::Desktop, "Área de trabalho".into()),
            "Documents" => return (Icon::File, "Documentos".into()),
            "Downloads" => return (Icon::Download, "Downloads".into()),
            _ => {}
        }
    }
    #[cfg(target_os = "macos")]
    match path.to_str() {
        Some("/Applications") => return (Icon::Grid, "Aplicativos".into()),
        Some("/Volumes") => return (Icon::Drive, "Volumes".into()),
        _ => {}
    }
    if path.parent().is_none() {
        return (Icon::Drive, if path == Path::new("/") { "Raiz".into() } else { name.into_owned() });
    }
    (Icon::Folder, name.into_owned())
}

fn side_item(ui: &mut egui::Ui, t: &crate::theme::Theme, icon: Icon, name: &str, sub: &str, selected: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 33.), Sense::click());
    let p = ui.painter();
    if selected || resp.hovered() {
        p.rect_filled(r, 6, if selected { colors(ui).tint } else { t.cursor_inactive_bg });
    }
    icon.draw(p, r.left_center() + vec2(18., 0.), if selected { t.accent } else { t.muted_fg });
    let f = FontId::proportional(14.);
    p.text(
        r.left_center() + vec2(37., 0.),
        Align2::LEFT_CENTER,
        fit(p, name, &f, r.width() - 44.),
        f,
        if selected { t.accent } else { colors(ui).ink },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(sub)
}

/// Discos e volumes montados.
fn volumes() -> Vec<PathBuf> {
    let mut v = vec![];
    #[cfg(target_os = "macos")]
    {
        v.push(PathBuf::from("/"));
        if let Ok(rd) = std::fs::read_dir("/Volumes") {
            let mut list: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && !p.is_symlink()).collect();
            list.sort();
            v.extend(list);
        }
    }
    #[cfg(windows)]
    {
        // sem exists(): roda a cada quadro e travaria com unidade de rede fora do ar
        v.extend(fsutil::drives().into_iter().map(|c| PathBuf::from(format!("{c}:\\"))));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        v.push(PathBuf::from("/"));
        for base in ["/media", "/mnt", "/run/media"] {
            if let Ok(rd) = std::fs::read_dir(base) {
                for e in rd.flatten() {
                    if e.path().is_dir() {
                        v.push(e.path());
                    }
                }
            }
        }
    }
    v
}
