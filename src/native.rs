//! Interface "nativa escura" no estilo macOS: cinco menus no topo, dois painéis
//! escuros com borda amarela no painel ativo, ícones, selo de permissões e
//! botões F1–F10 arredondados na base.

use crate::app::{Action, App, Screen};
use crate::fsutil::{self, Entry, FileKind};
use crate::modern::fit;
use crate::panel::ListMode;
use crate::ui::{MenuItem, Metrics};
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, pos2, vec2};

const TOP_TITLES: [&str; 5] = ["Esquerda", "Arquivo", "Comando", "Opções", "Direita"];
const BLUE: Color32 = Color32::from_rgb(66, 142, 240);

/// Tamanho no estilo do Finder: "185 bytes", "53 KB", "1,2 MB".
pub fn finder_size(n: u64) -> String {
    if n < 1000 {
        return format!("{n} bytes");
    }
    let units = ["KB", "MB", "GB", "TB"];
    let mut v = n as f64 / 1000.0;
    let mut u = 0;
    while v >= 1000.0 && u < units.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    if u == 0 || v >= 10.0 {
        format!("{:.0} {}", v, units[u])
    } else {
        format!("{:.1} {}", v, units[u]).replace('.', ",")
    }
}

fn date_str(t: Option<std::time::SystemTime>) -> String {
    match t {
        Some(t) => {
            let dt: chrono::DateTime<chrono::Local> = t.into();
            dt.format("%d/%m/%Y, %H:%M").to_string()
        }
        None => String::new(),
    }
}

fn owner_perm(e: &Entry) -> String {
    let b = (e.mode >> 6) & 7;
    format!(
        "{}{}{}",
        if b & 4 != 0 { 'r' } else { '-' },
        if b & 2 != 0 { 'w' } else { '-' },
        if b & 1 != 0 { 'x' } else { '-' }
    )
}

fn folder_icon(p: &egui::Painter, at: egui::Pos2, color: Color32) {
    p.rect_filled(Rect::from_min_size(at, vec2(7.0, 4.0)), 1.5, color);
    p.rect_filled(Rect::from_min_size(at + vec2(0.0, 2.5), vec2(16.0, 11.0)), 2.0, color);
    p.line_segment([at + vec2(0.5, 5.0), at + vec2(15.5, 5.0)], Stroke::new(1.0, color.gamma_multiply(0.7)));
}

fn file_icon(p: &egui::Painter, at: egui::Pos2, color: Color32) {
    let r = Rect::from_min_size(at + vec2(3.0, -1.5), vec2(11.0, 15.0));
    p.rect_filled(r, 1.5, color);
    // canto dobrado
    let c = pos2(r.right(), r.top());
    p.add(egui::Shape::convex_polygon(
        vec![c + vec2(-4.0, 0.0), c + vec2(0.0, 4.0), c + vec2(-4.0, 4.0)],
        Color32::from_gray(90),
        Stroke::NONE,
    ));
}

fn link_icon(p: &egui::Painter, at: egui::Pos2) {
    let c = at + vec2(8.0, 6.5);
    let pts = vec![c + vec2(0.0, -7.5), c + vec2(7.5, 0.0), c + vec2(0.0, 7.5), c + vec2(-7.5, 0.0)];
    p.add(egui::Shape::convex_polygon(pts, Color32::from_rgb(70, 190, 220), Stroke::NONE));
    p.line_segment([c + vec2(-2.5, 2.5), c + vec2(2.5, -2.5)], Stroke::new(1.6, Color32::WHITE));
    p.line_segment([c + vec2(-0.5, -2.5), c + vec2(2.5, -2.5)], Stroke::new(1.6, Color32::WHITE));
    p.line_segment([c + vec2(2.5, 0.5), c + vec2(2.5, -2.5)], Stroke::new(1.6, Color32::WHITE));
}

fn up_icon(p: &egui::Painter, at: egui::Pos2, color: Color32) {
    let c = at + vec2(8.0, 7.0);
    let s = Stroke::new(1.4, color);
    // seta curva para cima
    p.line_segment([c + vec2(-3.0, 5.0), c + vec2(-3.0, -1.0)], s);
    p.line_segment([c + vec2(-3.0, -1.0), c + vec2(3.0, -1.0)], s);
    p.line_segment([c + vec2(3.0, -1.0), c + vec2(0.5, -3.5)], s);
    p.line_segment([c + vec2(3.0, -1.0), c + vec2(0.5, 1.5)], s);
}

impl App {
    pub fn draw_main_native(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mt = self.metrics(ui);
        let t = self.theme;
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, t.app_bg);
        let mut actions: Vec<Action> = vec![];

        let full_screen = matches!(self.screen, Screen::Viewer(_) | Screen::Editor(_));
        let top_h = if full_screen { 0.0 } else { 30.0 };
        let fkey_h = 38.0;
        let show_cmd = !full_screen && (!self.cmdline.is_empty() || self.cmd_job.is_some() || matches!(self.screen, Screen::Output));
        let cmd_h = if show_cmd { 28.0 } else { 0.0 };
        let top = Rect::from_min_size(full.min, vec2(full.width(), top_h));
        let fkeys = Rect::from_min_max(pos2(full.left(), full.bottom() - fkey_h), full.max);
        let cmd = Rect::from_min_max(pos2(full.left() + 6.0, fkeys.top() - cmd_h), pos2(full.right() - 6.0, fkeys.top()));
        let center = Rect::from_min_max(pos2(full.left() + 6.0, top.bottom() + 6.0), pos2(full.right() - 6.0, cmd.top() - 4.0));

        match &self.screen {
            Screen::Viewer(_) => {
                let r = Rect::from_min_max(full.min, pos2(full.right(), fkeys.top()));
                self.draw_viewer(ui, &mt, r);
            }
            Screen::Editor(_) => {
                let r = Rect::from_min_max(full.min, pos2(full.right(), fkeys.top()));
                self.draw_editor(ui, &mt, r);
            }
            Screen::Output => {
                p.rect_filled(center, 6.0, t.panel_bg);
                self.draw_output(ui, &mt, center.shrink(6.0));
            }
            Screen::Panels => {
                let gap = 8.0;
                let mid = center.center().x;
                let left = Rect::from_min_max(center.min, pos2(mid - gap / 2.0, center.bottom()));
                let right = Rect::from_min_max(pos2(mid + gap / 2.0, center.top()), center.max);
                self.draw_panel_native(ui, &mt, left, 0);
                self.draw_panel_native(ui, &mt, right, 1);
            }
        }

        if !full_screen {
            self.draw_top_native(ui, top, &mut actions);
        }
        if show_cmd {
            self.draw_cmd_native(ui, cmd);
        }
        self.draw_fkeys_native(ui, fkeys);

        for a in actions {
            self.run_action(&ctx, a);
        }
        if self.menu.is_some() {
            self.draw_dropdown(&ctx, &mt, top);
        }
        let at = pos2(full.center().x, fkeys.top() - 50.0);
        self.draw_flash(&ctx, &mt, at);
    }

    fn draw_top_native(&mut self, ui: &mut egui::Ui, rect: Rect, actions: &mut Vec<Action>) {
        let t = self.theme;
        let p = ui.painter().clone();
        p.rect_filled(rect, 0.0, t.menubar_bg);
        p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, Color32::from_gray(22)));
        let w = rect.width() / 5.0;
        let menus: Vec<Vec<MenuItem>> = (0..5).map(|i| self.menu_items(i)).collect();
        for (i, title) in TOP_TITLES.iter().enumerate() {
            let r = Rect::from_min_size(pos2(rect.left() + i as f32 * w, rect.top()), vec2(w, rect.height()));
            if i > 0 {
                p.line_segment([r.left_top() + vec2(0.0, 6.0), r.left_bottom() - vec2(0.0, 6.0)], Stroke::new(1.0, Color32::from_gray(58)));
            }
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(4.0, 3.0))));
            let btn = egui::Button::new(RichText::new(*title).color(t.menubar_fg))
                .right_text(RichText::new("⌄").color(Color32::from_gray(190)))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .min_size(vec2(r.width() - 8.0, r.height() - 6.0));
            egui::containers::menu::MenuButton::from_button(btn).ui(&mut child, |ui| {
                ui.set_min_width(240.0);
                for it in &menus[i] {
                    match it {
                        MenuItem::Sep => {
                            ui.separator();
                        }
                        MenuItem::Item { label, key, action, checked } => {
                            let text = if *checked { format!("✔ {label}") } else { label.clone() };
                            if ui.add(egui::Button::new(text).shortcut_text(*key)).clicked() {
                                actions.push(*action);
                                ui.close();
                            }
                        }
                    }
                }
            });
        }
    }

    fn draw_cmd_native(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let t = self.theme;
        let p = ui.painter().clone();
        p.rect_filled(rect, 5.0, t.cmd_bg);
        p.rect_stroke(rect, 5.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        let mono = FontId::monospace(13.0);
        let pr = p.text(pos2(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, self.prompt(), mono.clone(), t.muted_fg);
        let room = rect.right() - pr.right() - 30.0;
        let text = fit(&p, &self.cmdline, &mono, room);
        let tr = p.text(pos2(pr.right() + 2.0, rect.center().y), Align2::LEFT_CENTER, &text, mono, t.cmd_fg);
        let blink = (ui.ctx().input(|i| i.time) * 2.0) as i64 % 2 == 0 || self.screenshot.is_some();
        if blink && self.modal.is_none() {
            let x = if text.is_empty() { pr.right() + 2.0 } else { tr.right() + 1.0 };
            p.rect_filled(Rect::from_min_size(pos2(x, rect.center().y - 8.0), vec2(7.0, 16.0)), 1.0, t.cmd_fg.gamma_multiply(0.8));
        }
        if self.cmd_job.is_some() {
            p.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, "executando...", FontId::proportional(12.0), t.marked_fg);
        } else if matches!(self.screen, Screen::Output) && self.cmdline.is_empty() {
            p.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, "Esc ou Ctrl+O volta aos painéis", FontId::proportional(12.0), t.muted_fg);
        }
        if self.screenshot.is_none() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
    }

    fn draw_fkeys_native(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let t = self.theme;
        let p = ui.painter().clone();
        p.rect_filled(rect, 0.0, t.menubar_bg);
        p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, Color32::from_gray(22)));
        let labels = self.fkey_labels();
        let labels: Vec<&str> = labels
            .iter()
            .enumerate()
            .map(|(i, l)| match (i, *l) {
                (5, "Mover") => "Mover / Renomear",
                (6, "NvPasta") => "Nova Pasta",
                (7, "Apagar") => "Excluir",
                (8, "Menus") => "Menu Superior",
                (_, l) => l,
            })
            .collect();
        let gap = 6.0;
        let inner = rect.shrink2(vec2(6.0, 5.0));
        let w = (inner.width() - gap * 9.0) / 10.0;
        let mut clicked = None;
        for (i, label) in labels.iter().enumerate() {
            let r = Rect::from_min_size(pos2(inner.left() + i as f32 * (w + gap), inner.top()), vec2(w, inner.height()));
            let resp = ui.interact(r, egui::Id::new(("nfkey", i)), Sense::click());
            let enabled = !label.is_empty();
            let fill = if resp.is_pointer_button_down_on() && enabled {
                t.cursor_bg
            } else if resp.hovered() && enabled {
                Color32::from_gray(76)
            } else {
                t.fkey_lbl_bg
            };
            p.rect_filled(r, 6.0, fill);
            let fg = if enabled { t.fkey_lbl_fg } else { Color32::from_gray(95) };
            let num = format!("{}", i + 1);
            let small = FontId::proportional(11.0);
            let font = FontId::proportional(13.0);
            let num_w = if i == 9 { 18.0 } else { 14.0 };
            let lw = p.layout_no_wrap(label.to_string(), font.clone(), fg).size().x;
            let max_label = w - num_w - 16.0;
            let shown = fit(&p, label, &font, max_label);
            let total = num_w + 6.0 + lw.min(max_label);
            let x0 = r.center().x - total / 2.0;
            let badge = Rect::from_min_size(pos2(x0, r.center().y - 8.0), vec2(num_w, 16.0));
            p.rect_stroke(badge, 3.0, Stroke::new(1.0, if enabled { Color32::from_gray(130) } else { Color32::from_gray(80) }), egui::StrokeKind::Inside);
            p.text(badge.center(), Align2::CENTER_CENTER, num, small, fg);
            p.text(pos2(badge.right() + 6.0, r.center().y), Align2::LEFT_CENTER, shown, font, fg);
            if resp.clicked() && enabled {
                clicked = Some(i + 1);
            }
        }
        if let Some(n) = clicked {
            if self.modal.is_none() && !self.job_blocks() {
                self.fkey(&ui.ctx().clone(), n);
            }
        }
    }

    pub fn draw_panel_native(&mut self, ui: &mut egui::Ui, mt: &Metrics, rect: Rect, idx: usize) {
        let t = self.theme;
        let p = ui.painter().clone();
        let active = idx == self.active;
        let accent = t.accent;
        p.rect_filled(rect, 6.0, t.panel_bg);

        let header_h = 28.0;
        let footer_h = 24.0;
        let header = Rect::from_min_size(rect.min, vec2(rect.width(), header_h));
        let footer = Rect::from_min_max(pos2(rect.left(), rect.bottom() - footer_h), rect.max);
        let list_box = Rect::from_min_max(pos2(rect.left(), header.bottom()), pos2(rect.right(), footer.top()));
        if active {
            p.rect_stroke(rect, 6.0, Stroke::new(2.0, accent), egui::StrokeKind::Inside);
            p.rect_stroke(list_box.shrink2(vec2(0.0, 1.0)), 2.0, Stroke::new(2.0, accent), egui::StrokeKind::Inside);
        } else {
            p.rect_stroke(rect, 6.0, Stroke::new(1.0, Color32::from_gray(46)), egui::StrokeKind::Inside);
            p.line_segment([header.left_bottom(), header.right_bottom()], Stroke::new(1.0, Color32::from_gray(46)));
            p.line_segment([footer.left_top(), footer.right_top()], Stroke::new(1.0, Color32::from_gray(46)));
        }

        // cabeçalho: ponto, pasta, caminho, botão SSH e botão de histórico
        let cy = header.center().y;
        let dim = Color32::from_gray(120);
        let is_remote = self.panels[idx].is_remote();
        p.circle_filled(
            pos2(header.left() + 13.0, cy),
            3.2,
            if is_remote {
                Color32::from_rgb(72, 210, 170)
            } else if active {
                Color32::from_rgb(236, 206, 72)
            } else {
                dim
            },
        );
        folder_icon(
            &p,
            pos2(header.left() + 22.0, cy - 7.0),
            if is_remote {
                Color32::from_rgb(72, 210, 170)
            } else if active {
                Color32::from_rgb(236, 206, 72)
            } else {
                dim
            },
        );
        let hist = Rect::from_center_size(pos2(header.right() - 18.0, cy), vec2(16.0, 16.0));
        let hcol = if active { Color32::from_gray(190) } else { dim };
        p.circle_stroke(hist.center(), 7.0, Stroke::new(1.2, hcol));
        p.line_segment([hist.center() + vec2(-3.5, 0.0), hist.center() + vec2(3.5, 0.0)], Stroke::new(1.2, hcol));
        p.line_segment([hist.center() + vec2(1.0, -2.5), hist.center() + vec2(3.5, 0.0)], Stroke::new(1.2, hcol));
        p.line_segment([hist.center() + vec2(1.0, 2.5), hist.center() + vec2(3.5, 0.0)], Stroke::new(1.2, hcol));

        let ssh_w = if is_remote { 54.0 } else { 36.0 };
        let ssh_btn = Rect::from_center_size(pos2(hist.left() - 8.0 - ssh_w / 2.0, cy), vec2(ssh_w, 18.0));
        let ssh_bg = if is_remote {
            Color32::from_rgb(24, 96, 82)
        } else {
            Color32::from_gray(50)
        };
        let ssh_fg = if is_remote {
            Color32::from_rgb(150, 245, 215)
        } else if active {
            Color32::from_gray(205)
        } else {
            Color32::from_gray(145)
        };
        p.rect_filled(ssh_btn, 4.0, ssh_bg);
        p.rect_stroke(
            ssh_btn,
            4.0,
            Stroke::new(1.0, if is_remote { Color32::from_rgb(72, 210, 170) } else { Color32::from_gray(72) }),
            egui::StrokeKind::Inside,
        );
        p.text(
            ssh_btn.center(),
            Align2::CENTER_CENTER,
            if is_remote { "SSH x" } else { "SSH" },
            FontId::proportional(11.0),
            ssh_fg,
        );

        let path_font = FontId::monospace(13.0);
        let path = self.panels[idx].display_path();
        let shown = fit(&p, &path, &path_font, ssh_btn.left() - header.left() - 52.0);
        let path_col = if is_remote {
            Color32::from_rgb(130, 232, 204)
        } else if active {
            t.panel_fg
        } else {
            Color32::from_gray(160)
        };
        p.text(pos2(header.left() + 46.0, cy), Align2::LEFT_CENTER, shown, path_font, path_col);

        // rodapé
        let panel = &self.panels[idx];
        let n_files = panel.entries.iter().filter(|e| !e.is_parent).count();
        let mut foot = format!("{} {}", n_files, if n_files == 1 { "arquivo" } else { "arquivos" });
        let mut foot_col = t.muted_fg;
        if let Some(q) = &panel.quick_search {
            foot = format!("Busca: {q}▏");
            foot_col = Color32::from_rgb(236, 206, 72);
        } else if let Some((bytes, cnt)) = panel.marked_summary() {
            foot = format!("{foot}  ·  {cnt} selecionados ({})", finder_size(bytes));
            foot_col = t.marked_fg;
        } else if !panel.filter.is_empty() {
            foot = format!("{foot}  ·  filtro: {}", panel.filter);
        }
        let small = FontId::proportional(12.0);
        p.text(pos2(footer.left() + 10.0, footer.center().y), Align2::LEFT_CENTER, foot, small.clone(), foot_col);
        if let Some((free, total)) = panel.space {
            p.text(
                pos2(footer.right() - 10.0, footer.center().y),
                Align2::RIGHT_CENTER,
                format!("{} livres de {}", finder_size(free), finder_size(total)),
                small.clone(),
                Color32::from_gray(110),
            );
        }
        if self.dirsize.as_ref().map(|d| d.side) == Some(idx) {
            p.text(footer.center(), Align2::CENTER_CENTER, "calculando tamanhos...", small.clone(), t.marked_fg);
        }

        let list = list_box.shrink2(vec2(6.0, 6.0));
        let mode = panel.mode;
        if matches!(mode, ListMode::Info | ListMode::QuickView) {
            self.geom[idx] = crate::app::PanelGeom { rect, ..Default::default() };
            if mode == ListMode::Info {
                self.draw_info(ui, mt, list, idx);
            } else {
                self.draw_quickview(ui, mt, list, idx);
            }
            if ui.interact(rect, egui::Id::new(("npanel", idx)), Sense::click()).clicked() && self.modal.is_none() {
                self.active = 1 - idx;
            }
            return;
        }

        // linhas
        let row_h = 24.0;
        let rows = ((list.height() / row_h).floor() as usize).max(1);
        let brief = mode == ListMode::Brief;
        let long = mode == ListMode::Long;
        let cols = if brief { 2 } else { 1 };
        self.page_rows[idx] = rows;
        let visible = rows * cols;
        self.panels[idx].ensure_visible(visible);
        let panel = &self.panels[idx];
        let n = panel.entries.len();
        let need_scroll = n > visible;
        let sb_w = if need_scroll { 10.0 } else { 0.0 };
        let content = Rect::from_min_max(list.min, pos2(list.right() - sb_w, list.bottom()));
        self.geom[idx] = crate::app::PanelGeom { rect, list: content, row_h, rows, cols };
        let badge_w = if long { 86.0 } else { 36.0 };
        let x_badge = content.right() - badge_w - 6.0;
        let x_date_r = x_badge - 12.0;
        let date_font = FontId::proportional(13.0);
        let date_w = p.layout_no_wrap("24/11/2026, 12:22".into(), date_font.clone(), Color32::WHITE).size().x;
        let x_size_r = x_date_r - date_w - 20.0;
        let name_right = if brief { content.center().x - 8.0 } else { x_size_r - 70.0 };
        let name_font = FontId::proportional(14.0);
        let col_w = content.width() / cols as f32;
        let hover = ui.ctx().pointer_hover_pos();
        for slot in 0..visible {
            let i = panel.top + slot;
            if i >= n {
                break;
            }
            let e = &panel.entries[i];
            let (c, r) = (slot / rows, slot % rows);
            let row = Rect::from_min_size(pos2(content.left() + c as f32 * col_w, content.top() + r as f32 * row_h), vec2(col_w - if brief { 4.0 } else { 0.0 }, row_h));
            let is_cursor = i == panel.cursor;
            let marked = panel.marked.contains(&e.name);
            let kind = fsutil::file_kind(e);
            let sel = is_cursor && active;
            if sel {
                p.rect_filled(row, 5.0, t.cursor_bg);
            } else if is_cursor {
                p.rect_filled(row, 5.0, t.cursor_inactive_bg);
            } else if marked {
                p.rect_filled(row, 5.0, t.marked_bg);
            } else if hover.map(|h| row.contains(h)).unwrap_or(false) && self.modal.is_none() {
                p.rect_filled(row, 5.0, Color32::from_gray(38));
            }
            let icon_at = pos2(row.left() + 20.0, row.center().y - 6.5);
            if e.is_parent {
                up_icon(&p, icon_at, Color32::from_gray(170));
            } else if e.is_link && !e.is_dir {
                link_icon(&p, icon_at);
            } else if e.is_link {
                link_icon(&p, icon_at);
            } else if kind == FileKind::Dir {
                folder_icon(
                    &p,
                    icon_at,
                    if marked {
                        t.marked_fg
                    } else if sel {
                        Color32::from_rgb(150, 196, 255)
                    } else {
                        BLUE
                    },
                );
            } else {
                let c = match kind {
                    FileKind::Exec => Color32::from_rgb(120, 190, 120),
                    FileKind::Archive => Color32::from_rgb(190, 140, 210),
                    FileKind::Media => Color32::from_rgb(110, 180, 210),
                    _ => Color32::from_gray(if sel { 220 } else { 175 }),
                };
                file_icon(&p, icon_at, c);
            }
            let mut fg = if marked { t.marked_fg } else { t.panel_fg };
            if !marked && kind == FileKind::Temp {
                fg = t.temp_fg;
            }
            if sel && !marked {
                fg = Color32::WHITE;
            }
            let sub = if sel { Color32::from_gray(220) } else { Color32::from_gray(150) };
            let label = if e.is_parent { "..".to_string() } else { e.name.clone() };
            let max_w = (if brief { row.right() } else { name_right }) - row.left() - 50.0;
            p.text(pos2(row.left() + 46.0, row.center().y), Align2::LEFT_CENTER, fit(&p, &label, &name_font, max_w), name_font.clone(), if e.is_parent { sub } else { fg });
            let is_hovered = hover.map(|h| row.contains(h)).unwrap_or(false) && self.modal.is_none();
            if marked {
                p.text(
                    pos2(row.left() + 10.0, row.center().y),
                    Align2::CENTER_CENTER,
                    "✔",
                    FontId::proportional(12.0),
                    t.marked_fg,
                );
            } else if is_hovered && !e.is_parent {
                p.rect_stroke(
                    Rect::from_center_size(pos2(row.left() + 10.0, row.center().y), vec2(11.0, 11.0)),
                    2.0,
                    Stroke::new(1.0, Color32::from_gray(120)),
                    egui::StrokeKind::Inside,
                );
            }
            if brief || e.is_parent {
                continue;
            }
            let size_s = if let Some(ds) = e.dir_size {
                finder_size(ds)
            } else if e.is_dir {
                String::new()
            } else {
                finder_size(e.size)
            };
            p.text(pos2(x_size_r, row.center().y), Align2::RIGHT_CENTER, size_s, date_font.clone(), sub);
            p.text(pos2(x_date_r, row.center().y), Align2::RIGHT_CENTER, date_str(e.modified), date_font.clone(), sub);
            let badge = Rect::from_min_size(pos2(x_badge, row.center().y - 8.5), vec2(badge_w, 17.0));
            p.rect_filled(badge, 4.0, if sel { Color32::from_rgb(60, 110, 180) } else { Color32::from_gray(52) });
            let perm = if long { fsutil::perm_string(e)[1..].to_string() } else { owner_perm(e) };
            p.text(badge.center(), Align2::CENTER_CENTER, perm, FontId::monospace(11.0), Color32::from_gray(if sel { 235 } else { 200 }));
        }
        if let Some(err) = &panel.error {
            p.text(content.center(), Align2::CENTER_CENTER, format!("Erro: {err}"), name_font.clone(), Color32::from_rgb(230, 110, 100));
        } else if n == 0 {
            p.text(content.center(), Align2::CENTER_CENTER, "(pasta vazia)", name_font.clone(), t.muted_fg);
        }

        // barra de rolagem
        let mut drag_top: Option<usize> = None;
        if need_scroll {
            let track = Rect::from_min_max(pos2(list.right() - 7.0, list.top()), pos2(list.right() - 1.0, list.bottom()));
            let frac_h = (visible as f32 / n as f32).clamp(0.05, 1.0);
            let th = (track.height() * frac_h).max(24.0);
            let max_top = n.saturating_sub(visible).max(1);
            let ty = track.top() + (track.height() - th) * (panel.top as f32 / max_top as f32).min(1.0);
            let thumb = Rect::from_min_size(pos2(track.left(), ty), vec2(track.width(), th));
            let sresp = ui.interact(track.expand2(vec2(3.0, 0.0)), egui::Id::new(("nscroll_bar", idx)), Sense::click_and_drag());
            let col = if sresp.dragged() || sresp.hovered() { Color32::from_gray(140) } else { Color32::from_gray(96) };
            p.rect_filled(thumb, 3.0, col);
            if (sresp.dragged() || sresp.clicked()) && self.modal.is_none() {
                if let Some(pp) = sresp.interact_pointer_pos() {
                    let f = ((pp.y - track.top() - th / 2.0) / (track.height() - th).max(1.0)).clamp(0.0, 1.0);
                    drag_top = Some((f * max_top as f32).round() as usize);
                }
            }
        }
        if let Some(nt) = drag_top {
            let panel = &mut self.panels[idx];
            panel.top = nt.min(panel.entries.len().saturating_sub(visible));
            let top = panel.top;
            panel.cursor = panel.cursor.clamp(top, top + visible - 1).min(panel.entries.len().saturating_sub(1));
            self.active = idx;
            return;
        }

        // mouse
        let resp = ui.interact(Rect::from_min_max(rect.min, pos2(content.right(), rect.bottom())), egui::Id::new(("npanel", idx)), Sense::click_and_drag());
        if !self.modal.is_none() || self.menu.is_some() {
            return;
        }
        if resp.clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                if ssh_btn.expand(3.0).contains(pp) {
                    self.active = idx;
                    let act = if self.panels[idx].is_remote() {
                        Action::SshDisconnect(idx)
                    } else {
                        Action::SshConnect(idx)
                    };
                    self.run_action(&ui.ctx().clone(), act);
                    return;
                }
                if hist.expand(4.0).contains(pp) {
                    self.active = idx;
                    self.run_action(&ui.ctx().clone(), Action::DirHistory);
                    return;
                }
            }
        }
        if resp.hovered() {
            let scroll = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.5 {
                let steps = ui.ctx().data_mut(|d| {
                    let a = d.get_temp_mut_or_default::<f32>(egui::Id::new(("nscroll", idx)));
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
        let ctx = ui.ctx().clone();
        self.panel_pointer(&ctx, &resp, idx);
    }
}
