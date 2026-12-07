//! Telas de tela cheia: visualizador (F3), editor (F4) e saída de comandos (Ctrl+O).

use crate::app::{Action, App, Screen};
use crate::fsutil;
use crate::ui::{Metrics, ellipsize_left};
use crate::viewer::hex_line;
use crate::theme::b;
use eframe::egui::{self, Align2, Key, Modifiers, Rect, Sense, Stroke, pos2, vec2};

impl App {
    // -----------------------------------------------------------------------
    // Saída de comandos

    pub fn draw_output(&mut self, ui: &mut egui::Ui, mt: &Metrics, rect: Rect) {
        let t = self.theme;
        let p = ui.painter().clone();
        p.rect_filled(rect, 0.0, t.cmd_bg);
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), mt.rh));
        p.rect_filled(head, 0.0, t.fkey_lbl_bg);
        p.text(
            pos2(head.left() + mt.cw, head.center().y),
            Align2::LEFT_CENTER,
            "Saída dos comandos — Esc, Enter ou Ctrl+O voltam aos painéis",
            mt.font.clone(),
            t.fkey_lbl_fg,
        );
        let body = Rect::from_min_max(pos2(rect.left() + mt.cw * 0.5, head.bottom() + 2.0), rect.max);
        let rows = (body.height() / mt.rh).floor() as usize;
        let lines: Vec<&str> = self.output_log.lines().collect();
        let id = egui::Id::new("output_scroll");
        let resp = ui.interact(body, id.with("i"), Sense::hover());
        let mut off: usize = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(0);
        if self.output_scroll_to_end {
            off = 0;
            self.output_scroll_to_end = false;
        }
        if resp.hovered() {
            let dy = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.5 {
                let steps = (dy / mt.rh).round() as isize;
                off = (off as isize + steps).clamp(0, lines.len().saturating_sub(rows) as isize) as usize;
            }
        }
        ui.ctx().data_mut(|d| d.insert_temp(id, off));
        let end = lines.len().saturating_sub(off);
        let start = end.saturating_sub(rows);
        let maxc = (body.width() / mt.cw) as usize;
        for (k, l) in lines[start..end].iter().enumerate() {
            let s: String = l.chars().take(maxc).collect();
            p.text(pos2(body.left(), body.top() + k as f32 * mt.rh), Align2::LEFT_TOP, s, mt.font.clone(), t.cmd_fg);
        }
        if lines.is_empty() {
            p.text(body.center(), Align2::CENTER_CENTER, "(nenhum comando executado ainda)", mt.font.clone(), t.hint_fg);
        }
    }

    // -----------------------------------------------------------------------
    // Visualizador

    pub fn draw_viewer(&mut self, ui: &mut egui::Ui, mt: &Metrics, rect: Rect) {
        let t = self.theme;
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let Screen::Viewer(v) = &mut self.screen else { return };
        p.rect_filled(rect, 0.0, t.viewer_bg);
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), mt.rh));
        p.rect_filled(head, 0.0, t.cursor_bg);
        let body = Rect::from_min_max(pos2(rect.left() + mt.cw * 0.5, head.bottom() + 2.0), pos2(rect.right() - mt.cw * 0.5, rect.bottom()));
        let rows = ((body.height() / mt.rh).floor() as usize).max(1);
        let gutter = 0usize;
        let cols = ((body.width() / mt.cw).floor() as usize).saturating_sub(gutter).max(10);
        self.view_dims = (cols, rows);
        let total = v.total_rows(cols);
        let max_top = total.saturating_sub(rows);
        if v.top > max_top {
            v.top = max_top;
        }

        // rolagem com mouse
        let resp = ui.interact(body, egui::Id::new("viewer_body"), Sense::click());
        if resp.hovered() {
            let (dy, dx) = ctx.input(|i| (i.smooth_scroll_delta.y, i.smooth_scroll_delta.x));
            if dy.abs() > 0.5 {
                let acc = ctx.data_mut(|d| {
                    let a = d.get_temp_mut_or_default::<f32>(egui::Id::new("viewer_acc"));
                    *a += dy;
                    let s = (*a / mt.rh).trunc();
                    *a -= s * mt.rh;
                    s
                });
                v.top = (v.top as isize - acc as isize).clamp(0, max_top as isize) as usize;
            }
            if dx.abs() > 2.0 && !v.wrap && !v.hex {
                v.left = (v.left as isize - (dx / mt.cw).round() as isize).max(0) as usize;
            }
        }

        // cabeçalho
        let name = ellipsize_left(&fsutil::tilde(&v.path), (cols / 2).max(10));
        let pct = if total <= rows { 100 } else { ((v.top + rows).min(total) * 100) / total };
        let pos = if v.hex {
            format!("Offset 0x{:08X}  {} bytes", v.top * 16, fsutil::pretty_bytes(v.file_size))
        } else {
            format!("Linha {}-{}/{}  {} bytes", v.top + 1, (v.top + rows).min(total), total, fsutil::pretty_bytes(v.file_size))
        };
        let msg = v.message.clone().unwrap_or_default();
        p.text(pos2(head.left() + mt.cw, head.center().y), Align2::LEFT_CENTER, name, mt.font.clone(), t.cursor_fg);
        p.text(
            pos2(head.right() - mt.cw, head.center().y),
            Align2::RIGHT_CENTER,
            format!("{msg}   {pos}   {pct}%{}", if v.truncated { " (parcial)" } else { "" }),
            mt.font.clone(),
            t.cursor_fg,
        );

        // conteúdo
        if v.hex {
            for r in 0..rows {
                let row = v.top + r;
                if row >= v.hex_rows() {
                    break;
                }
                let y = body.top() + r as f32 * mt.rh;
                if let Some(mb) = v.match_byte {
                    if mb / 16 == row {
                        p.rect_filled(Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), mt.rh)), 0.0, t.viewer_hl);
                    }
                }
                p.text(pos2(body.left(), y), Align2::LEFT_TOP, hex_line(&v.data, row), mt.font.clone(), t.viewer_fg);
            }
        } else {
            let left = v.left;
            let wrap = v.wrap;
            let match_line = v.match_line;
            let search = v.search.to_lowercase();
            let vtop = v.top;
            let dl: Vec<(usize, usize)> = v.display_lines(cols).iter().skip(vtop).take(rows).cloned().collect();
            for (r, (li, start)) in dl.iter().enumerate() {
                let y = body.top() + r as f32 * mt.rh;
                let line = &v.lines[*li];
                let s: String = if wrap {
                    line.chars().skip(*start).take(cols).collect()
                } else {
                    line.chars().skip(left).take(cols).collect()
                };
                if match_line == Some(*li) && !search.is_empty() {
                    // destaca o trecho encontrado
                    let lower = s.to_lowercase();
                    if let Some(bi) = lower.find(&search) {
                        let ci = lower[..bi].chars().count();
                        let w = search.chars().count();
                        let r = Rect::from_min_size(pos2(body.left() + ci as f32 * mt.cw, y), vec2(w as f32 * mt.cw, mt.rh));
                        p.rect_filled(r, 0.0, t.viewer_hl);
                    }
                }
                p.text(pos2(body.left(), y), Align2::LEFT_TOP, s, mt.font.clone(), t.viewer_fg);
            }
        }

        // barra de busca / ir para
        let mut do_find = false;
        let mut close_search = false;
        let mut do_goto = false;
        let mut close_goto = false;
        if v.search_open || v.goto_open {
            let bar = Rect::from_min_size(pos2(rect.left(), rect.bottom() - mt.rh * 1.6), vec2(rect.width(), mt.rh * 1.6));
            egui::Area::new(egui::Id::new("viewer_bar")).fixed_pos(bar.min).order(egui::Order::Foreground).show(&ctx, |ui| {
                egui::Frame::new().fill(t.dialog_bg).stroke(Stroke::new(1.0, t.dialog_fg)).inner_margin(4.0).show(ui, |ui| {
                    ui.set_width(bar.width() - 10.0);
                    ui.horizontal(|ui| {
                        if v.search_open {
                            ui.label("Buscar:");
                            let r = ui.add(egui::TextEdit::singleline(&mut v.search).desired_width(bar.width() * 0.5).id(egui::Id::new("viewer_search")));
                            if v.search_focus {
                                r.request_focus();
                                v.search_focus = false;
                            }
                            if ui.button("Próximo").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                                do_find = true;
                            }
                            if ui.button("Fechar").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                                close_search = true;
                            }
                            if v.hex {
                                ui.label("(texto ou 0x41 42...)");
                            }
                        } else {
                            ui.label(if v.hex { "Ir para offset (hex):" } else { "Ir para linha:" });
                            let r = ui.add(egui::TextEdit::singleline(&mut v.goto_text).desired_width(160.0).id(egui::Id::new("viewer_goto")));
                            if v.search_focus {
                                r.request_focus();
                                v.search_focus = false;
                            }
                            if ui.button("Ir").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                                do_goto = true;
                            }
                            if ui.button("Fechar").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                                close_goto = true;
                            }
                        }
                    });
                });
            });
        }
        if do_find {
            v.find_next(cols, rows);
            v.search_focus = true;
        }
        if close_search {
            v.search_open = false;
        }
        if do_goto {
            let txt = v.goto_text.trim().trim_start_matches("0x").to_string();
            if v.hex {
                if let Ok(off) = usize::from_str_radix(&txt, 16) {
                    v.top = (off / 16).min(v.hex_rows().saturating_sub(1));
                }
            } else if let Ok(line) = txt.parse::<usize>() {
                let target = line.saturating_sub(1);
                let dl = v.display_lines(cols);
                v.top = dl.iter().position(|d| d.0 >= target).unwrap_or(dl.len().saturating_sub(1));
            }
            v.goto_open = false;
        }
        if close_goto {
            v.goto_open = false;
        }
    }

    pub fn handle_viewer_keys(&mut self, ctx: &egui::Context) {
        let (cols, rows) = self.view_dims;
        let events = ctx.input(|i| i.events.clone());
        let Screen::Viewer(v) = &mut self.screen else { return };
        if v.search_open || v.goto_open {
            return;
        }
        let mut close = false;
        let mut fk = None;
        for ev in events {
            match ev {
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    let total = v.total_rows(cols);
                    let max_top = total.saturating_sub(rows);
                    match key {
                        Key::ArrowDown | Key::J => v.top = (v.top + 1).min(max_top),
                        Key::ArrowUp | Key::K => v.top = v.top.saturating_sub(1),
                        Key::PageDown | Key::Space => v.top = (v.top + rows.saturating_sub(1)).min(max_top),
                        Key::PageUp | Key::B => v.top = v.top.saturating_sub(rows.saturating_sub(1)),
                        Key::Home | Key::G if !modifiers.shift => {
                            v.top = 0;
                            v.left = 0;
                        }
                        Key::End | Key::G => v.top = max_top,
                        Key::ArrowLeft if !v.wrap => v.left = v.left.saturating_sub(4),
                        Key::ArrowRight if !v.wrap => v.left += 4,
                        Key::Escape | Key::Q | Key::F3 | Key::F10 => close = true,
                        Key::F2 => fk = Some(2),
                        Key::F4 => fk = Some(4),
                        Key::F5 => fk = Some(5),
                        Key::F7 if modifiers.shift => fk = Some(17),
                        Key::F7 | Key::Slash => fk = Some(7),
                        Key::N => fk = Some(17),
                        Key::F9 => fk = Some(9),
                        Key::F1 => fk = Some(1),
                        Key::H => fk = Some(4),
                        Key::W => fk = Some(2),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        if close {
            self.screen = Screen::Panels;
            return;
        }
        if let Some(n) = fk {
            self.viewer_fkey(ctx, n);
        }
    }

    pub fn viewer_fkey(&mut self, ctx: &egui::Context, n: usize) {
        let (cols, rows) = self.view_dims;
        let Screen::Viewer(v) = &mut self.screen else { return };
        match n {
            1 => self.run_action(ctx, Action::Help),
            2 => {
                let w = !v.wrap;
                v.set_wrap(w);
            }
            3 | 10 => self.screen = Screen::Panels,
            4 => {
                v.hex = !v.hex;
                v.top = 0;
                v.match_byte = None;
                v.match_line = None;
            }
            5 => {
                v.goto_open = true;
                v.search_open = false;
                v.search_focus = true;
                v.goto_text.clear();
            }
            7 => {
                v.search_open = true;
                v.goto_open = false;
                v.search_focus = true;
            }
            17 => {
                if v.search.is_empty() {
                    v.search_open = true;
                    v.search_focus = true;
                } else {
                    v.find_next(cols, rows);
                }
            }
            9 => {
                let p = v.path.clone();
                let _ = fsutil::open_default(&p);
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Editor

    pub fn draw_editor(&mut self, ui: &mut egui::Ui, mt: &Metrics, rect: Rect) {
        let t = self.theme;
        let ctx = ui.ctx().clone();
        // teclas do editor (antes do campo de texto, para que ele não as receba)
        let modal_free = self.modal.is_none();
        let mut fk: Option<usize> = None;
        if modal_free {
            let editing_search = matches!(&self.screen, Screen::Editor(e) if e.search_open || e.confirm_quit);
            ctx.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::F2) || i.consume_key(Modifiers::COMMAND, Key::S) {
                    fk = Some(2);
                }
                if i.consume_key(Modifiers::NONE, Key::F7) || i.consume_key(Modifiers::COMMAND, Key::F) {
                    fk = Some(7);
                }
                if i.consume_key(Modifiers::SHIFT, Key::F7) || i.consume_key(Modifiers::COMMAND, Key::G) {
                    fk = Some(17);
                }
                if i.consume_key(Modifiers::NONE, Key::F1) {
                    fk = Some(1);
                }
                if i.consume_key(Modifiers::NONE, Key::F10) || (!editing_search && i.consume_key(Modifiers::NONE, Key::Escape)) {
                    fk = Some(10);
                }
            });
        }
        if let Some(n) = fk {
            self.editor_fkey(&ctx, n);
        }
        let Screen::Editor(ed) = &mut self.screen else { return };
        let p = ui.painter().clone();
        p.rect_filled(rect, 0.0, t.viewer_bg);
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), mt.rh));
        p.rect_filled(head, 0.0, t.cursor_bg);
        let modified = ed.modified();
        let cols = (rect.width() / mt.cw) as usize;
        p.text(
            pos2(head.left() + mt.cw, head.center().y),
            Align2::LEFT_CENTER,
            format!("{}{}", ellipsize_left(&fsutil::tilde(&ed.path), cols / 2), if modified { " [modificado]" } else { "" }),
            mt.font.clone(),
            t.cursor_fg,
        );
        let status = ed.status.clone().unwrap_or_default();
        p.text(
            pos2(head.right() - mt.cw, head.center().y),
            Align2::RIGHT_CENTER,
            format!("{status}   Linha {}  Col {}  {} bytes", ed.line, ed.col, fsutil::pretty_bytes(ed.text.len() as u64)),
            mt.font.clone(),
            t.cursor_fg,
        );
        let search_h = if ed.search_open { mt.rh * 1.8 } else { 0.0 };
        let body = Rect::from_min_max(pos2(rect.left() + 2.0, head.bottom() + 2.0), pos2(rect.right() - 2.0, rect.bottom() - search_h));
        let edit_id = egui::Id::new("editor_text");
        if let Some((a, b)) = ed.pending_select.take() {
            if let Some(mut st) = egui::text_edit::TextEditState::load(&ctx, edit_id) {
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b))));
                st.store(&ctx, edit_id);
            }
            ctx.memory_mut(|m| m.request_focus(edit_id));
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
        let out = egui::ScrollArea::both().auto_shrink([false, false]).id_salt("editor_scroll").show(&mut child, |ui| {
            let te = egui::TextEdit::multiline(&mut ed.text)
                .id(edit_id)
                .font(mt.font.clone())
                .code_editor()
                .frame(egui::Frame::NONE)
                .lock_focus(true)
                .desired_width(f32::INFINITY)
                .desired_rows(((body.height() / mt.rh) as usize).max(4))
                .text_color(t.viewer_fg);
            te.show(ui)
        });
        let output = out.inner;
        if !ed.search_open && !ed.confirm_quit && modal_free && ctx.memory(|m| m.focused()).is_none() {
            ctx.memory_mut(|m| m.request_focus(edit_id));
        }
        if let Some(range) = output.cursor_range {
            let idx = range.primary.index.0;
            let before: String = ed.text.chars().take(idx).collect();
            ed.line = before.matches('\n').count() + 1;
            ed.col = before.chars().rev().take_while(|c| *c != '\n').count() + 1;
        }

        // barra de busca
        let mut find = false;
        if ed.search_open {
            let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - search_h), rect.max);
            let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink(4.0)));
            p.rect_filled(bar, 0.0, t.dialog_bg);
            bui.horizontal(|ui| {
                ui.label("Buscar:");
                let r = ui.add(egui::TextEdit::singleline(&mut ed.search).desired_width(bar.width() * 0.4).id(egui::Id::new("editor_search")));
                if ed.search_focus {
                    r.request_focus();
                    ed.search_focus = false;
                }
                if ui.button("Próximo").clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                    find = true;
                }
                if ui.button("Fechar").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    ed.search_open = false;
                    ctx.memory_mut(|m| m.request_focus(edit_id));
                }
            });
        }
        if find {
            let from = output.cursor_range.map(|r| r.primary.index.0.max(r.secondary.index.0)).unwrap_or(0);
            editor_find(ed, from);
        }

        // confirmação ao sair
        if ed.confirm_quit {
            let mut choice = 0;
            egui::Modal::new(egui::Id::new("editor_quit")).show(&ctx, |ui| {
                ui.set_width(420.0);
                ui.heading("Editor");
                ui.add_space(6.0);
                ui.label(format!("O arquivo {} foi modificado.\nSalvar antes de fechar?", ed.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(b("Salvar")).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                        choice = 1;
                    }
                    if ui.button(b("Descartar")).clicked() {
                        choice = 2;
                    }
                    if ui.button(b("Cancelar")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        choice = 3;
                    }
                });
            });
            match choice {
                1 => {
                    let save_res = if let Some(sess) = &ed.ssh {
                        sess.write_file(&ed.path, ed.text.as_bytes())
                    } else {
                        std::fs::write(&ed.path, &ed.text).map_err(|e| e.to_string())
                    };
                    match save_res {
                        Ok(_) => {
                            self.screen = Screen::Panels;
                            self.reload_both();
                        }
                        Err(e) => {
                            ed.confirm_quit = false;
                            ed.status = Some(format!("Erro ao salvar: {e}"));
                        }
                    }
                }
                2 => {
                    self.screen = Screen::Panels;
                    self.reload_both();
                }
                3 => ed.confirm_quit = false,
                _ => {}
            }
        }
    }

    pub fn editor_fkey(&mut self, ctx: &egui::Context, n: usize) {
        let Screen::Editor(ed) = &mut self.screen else { return };
        match n {
            1 => self.run_action(ctx, Action::Help),
            2 => {
                let save_res = if let Some(sess) = &ed.ssh {
                    sess.write_file(&ed.path, ed.text.as_bytes())
                } else {
                    std::fs::write(&ed.path, &ed.text).map_err(|e| e.to_string())
                };
                match save_res {
                    Ok(_) => {
                        ed.original = ed.text.clone();
                        ed.status = Some(if ed.ssh.is_some() { "Salvo no servidor SSH".into() } else { "Salvo".into() });
                    }
                    Err(e) => ed.status = Some(format!("Erro ao salvar: {e}")),
                }
            }
            7 => {
                ed.search_open = true;
                ed.search_focus = true;
            }
            17 => {
                if ed.search.is_empty() {
                    ed.search_open = true;
                    ed.search_focus = true;
                } else {
                    let from = egui::text_edit::TextEditState::load(ctx, egui::Id::new("editor_text"))
                        .and_then(|s| s.cursor.char_range())
                        .map(|r| r.primary.index.0.max(r.secondary.index.0))
                        .unwrap_or(0);
                    editor_find(ed, from);
                }
            }
            10 => {
                if ed.modified() {
                    ed.confirm_quit = true;
                } else {
                    self.screen = Screen::Panels;
                    self.reload_both();
                }
            }
            _ => {}
        }
    }
}

fn editor_find(ed: &mut crate::app::Editor, from_char: usize) {
    if ed.search.is_empty() {
        return;
    }
    let needle: Vec<char> = ed.search.to_lowercase().chars().collect();
    let hay: Vec<char> = ed.text.chars().flat_map(|c| {
        let l: Vec<char> = c.to_lowercase().collect();
        if l.len() == 1 { l } else { vec![c] }
    }).collect();
    let find_from = |start: usize| -> Option<usize> {
        if needle.len() > hay.len() {
            return None;
        }
        (start..=hay.len() - needle.len()).find(|&i| hay[i..i + needle.len()] == needle[..])
    };
    let hit = find_from(from_char.min(hay.len())).or_else(|| find_from(0));
    match hit {
        Some(i) => {
            ed.pending_select = Some((i, i + needle.len()));
            ed.status = None;
        }
        None => ed.status = Some(format!("\"{}\" não encontrado", ed.search)),
    }
}
