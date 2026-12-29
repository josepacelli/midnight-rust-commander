//! Mouse nos painéis (comum aos três visuais): clique, Shift+clique (intervalo),
//! Cmd/Ctrl+clique (marcar), duplo clique, menu do botão direito, arrastar e
//! soltar entre painéis e soltar arquivos vindos do Finder/Explorer.

use crate::app::{Action, App, DragState, Modal};
use crate::jobs::{self, OpKind, Overwrite};
use crate::panel::ListMode;
use crate::ui::cmd;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, vec2};
use std::path::PathBuf;

impl App {
    /// Trata o mouse sobre o painel `idx` (a resposta deve ter `Sense::click_and_drag`).
    pub fn panel_pointer(&mut self, ctx: &egui::Context, resp: &egui::Response, idx: usize) {
        if !self.modal.is_none() || self.menu.is_some() {
            return;
        }
        let mods = ctx.input(|i| i.modifiers);

        // começar a arrastar
        if resp.drag_started_by(egui::PointerButton::Primary) {
            let origin = ctx.input(|i| i.pointer.press_origin());
            if let Some(i) = origin.and_then(|o| self.hit_row(idx, o)) {
                let p = &self.panels[idx];
                let e = p.entries[i].clone();
                if !e.is_parent {
                    let items: Vec<PathBuf> = if p.marked.contains(&e.name) {
                        p.entries.iter().filter(|x| p.marked.contains(&x.name)).map(|x| x.path.clone()).collect()
                    } else {
                        vec![e.path.clone()]
                    };
                    let label = if items.len() == 1 { e.name.clone() } else { format!("{} itens", items.len()) };
                    if !p.marked.contains(&e.name) {
                        self.panels[idx].cursor = i;
                    }
                    self.active = idx;
                    self.drag = Some(DragState { from: idx, items, label });
                }
            }
        }
        if resp.drag_stopped() {
            if let Some(d) = self.drag.take() {
                let pos = ctx.input(|i| i.pointer.latest_pos());
                self.drop_items(d, pos, mods);
            }
            return;
        }
        if resp.dragged() {
            return;
        }

        let pp = resp.interact_pointer_pos();
        if resp.double_clicked() {
            if let Some(i) = pp.and_then(|p| self.hit_row(idx, p)) {
                self.active = idx;
                self.panels[idx].cursor = i;
                self.enter_current();
            }
            return;
        }
        if resp.clicked() {
            self.active = idx;
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            if let Some(i) = pp.and_then(|p| self.hit_row(idx, p)) {
                let row_left = self.row_rect(idx, i).map(|r| r.left()).unwrap_or(0.0);
                let clicked_check = pp.map(|pt| pt.x <= row_left + 20.0).unwrap_or(false);
                let p = &mut self.panels[idx];
                if mods.shift {
                    let anchor = p.cursor;
                    p.mark_range(anchor, i, true);
                    p.cursor = i;
                } else if mods.command || mods.ctrl || clicked_check {
                    p.cursor = i;
                    p.toggle_mark_current();
                } else {
                    p.cursor = i;
                }
            }
        }
        if resp.secondary_clicked() {
            self.active = idx;
            if let Some(i) = pp.and_then(|p| self.hit_row(idx, p)) {
                let p = &mut self.panels[idx];
                p.cursor = i;
                let name = p.entries[i].name.clone();
                // botão direito sobre item não marcado: age só sobre ele
                if !p.marked.contains(&name) {
                    p.marked.clear();
                }
            }
        }
        let mut act = None;
        resp.context_menu(|ui| {
            act = self.context_menu_ui(ui, idx);
        });
        if let Some(a) = act {
            self.active = idx;
            self.run_action(ctx, a);
        }
    }

    /// Conteúdo do menu do botão direito.
    fn context_menu_ui(&mut self, ui: &mut egui::Ui, idx: usize) -> Option<Action> {
        ui.set_min_width(260.0);
        let p = &self.panels[idx];
        let cur = p.current().cloned();
        let n_marked = p.marked.len();
        let cur_marked = cur.as_ref().map(|e| p.marked.contains(&e.name)).unwrap_or(false);
        let mut act = None;
        let mut item = |ui: &mut egui::Ui, label: &str, key: &str, a: Action| {
            if ui.add(egui::Button::new(label).shortcut_text(key)).clicked() {
                act = Some(a);
                ui.close();
            }
        };
        let title = if n_marked > 0 {
            format!("{n_marked} itens selecionados")
        } else {
            cur.as_ref().map(|e| if e.is_parent { "Pasta acima".to_string() } else { e.name.clone() }).unwrap_or_default()
        };
        ui.label(egui::RichText::new(title).strong());
        ui.separator();
        if let Some(e) = &cur {
            if e.is_dir {
                item(ui, "Abrir pasta", "Enter", Action::Open);
            } else {
                item(ui, "Abrir", "Enter", Action::Open);
                item(ui, "Ver", "F3", Action::View);
                item(ui, "Editar", "F4", Action::Edit);
            }
            if !e.is_parent {
                let reveal = if cfg!(target_os = "macos") {
                    "Mostrar no Finder"
                } else if cfg!(windows) {
                    "Mostrar no Explorer"
                } else {
                    "Abrir pasta no sistema"
                };
                item(ui, reveal, "", Action::Reveal);
            }
        }
        ui.separator();
        item(ui, "Copiar para o outro painel...", "F5", Action::Copy);
        item(ui, "Mover para o outro painel...", "F6", Action::Move);
        if n_marked <= 1 {
            item(ui, "Renomear...", "Shift+F6", Action::RenameHere);
            item(ui, "Duplicar...", "", Action::Duplicate);
        }
        item(ui, "Apagar...", "F8", Action::Delete);
        ui.separator();
        item(ui, "Compactar em ZIP...", "Ctrl+Z", Action::Compress);
        if let Some(e) = &cur {
            if !e.is_dir && jobs::archive_kind(&e.name).is_some() {
                item(ui, "Extrair...", "Ctrl+Shift+Z", Action::Extract);
            }
        }
        ui.separator();
        if let Some(e) = &cur {
            if !e.is_parent {
                item(ui, if cur_marked { "Desmarcar" } else { "Marcar" }, "Insert / Espaço", Action::ToggleMark);
            }
        }
        item(ui, "Selecionar tudo", cmd!("A"), Action::SelectAll);
        item(ui, "Selecionar por tipo...", "+", Action::SelectGroup);
        item(ui, "Desmarcar por tipo...", "-", Action::UnselectGroup);
        item(ui, "Inverter seleção", "*", Action::InvertSelection);
        if n_marked > 0 {
            item(ui, "Desmarcar tudo", "Ctrl+Shift+A", Action::UnselectAll);
        }
        ui.separator();
        item(ui, "Copiar caminho", cmd!("C"), Action::CopyPath);
        if cur.as_ref().map(|e| e.is_dir).unwrap_or(false) {
            item(ui, "Calcular tamanho", "Ctrl+Espaço", Action::DirSizes);
        }
        item(ui, if cfg!(windows) { "Somente leitura..." } else { "Permissões..." }, "Ctrl+X C", Action::Chmod);
        item(ui, "Informações", "", Action::ShowInfo);
        ui.separator();
        item(ui, "Nova pasta...", "F7", Action::Mkdir);
        item(ui, "Novo arquivo...", "Shift+F4", Action::NewFile);
        ui.separator();
        item(ui, "Conectar SCP / SSH...", cmd!("K"), Action::SshConnect(idx));
        if self.panels[idx].is_remote() {
            item(ui, "Desconectar SSH", "", Action::SshDisconnect(idx));
        }
        item(ui, "Abrir terminal aqui", "Ctrl+X T", Action::OpenTerminal);
        act
    }

    /// Para onde iria um arrasto solto em `pos`: (painel, pasta destino, sobre uma pasta?).
    fn drop_target(&self, pos: Pos2, from: Option<usize>, items: &[PathBuf]) -> Option<(usize, PathBuf, Option<usize>)> {
        let target = (0..2).find(|&k| self.geom[k].rect.contains(pos))?;
        if matches!(self.panels[target].mode, ListMode::Info | ListMode::QuickView) || self.panels[target].archive.is_some() {
            return None;
        }
        let mut dest = self.panels[target].path.clone();
        let mut row = None;
        if let Some(i) = self.hit_row(target, pos) {
            let e = &self.panels[target].entries[i];
            if e.is_dir && !(from == Some(target) && items.contains(&e.path)) {
                dest = e.path.clone();
                row = Some(i);
            }
        }
        if from == Some(target) && row.is_none() {
            return None;
        }
        let same_endpoint = match from {
            Some(f) => match (&self.panels[f].ssh, &self.panels[target].ssh) {
                (None, None) => true,
                (Some(a), Some(b)) => a.profile == b.profile,
                _ => false,
            },
            None => self.panels[target].ssh.is_none(),
        };
        if same_endpoint && items.iter().all(|it| it.parent() == Some(dest.as_path())) {
            return None;
        }
        Some((target, dest, row))
    }

    fn drop_kind(&self, from: Option<usize>, target: usize, mods: egui::Modifiers) -> OpKind {
        if from.is_some_and(|f| self.panels[f].archive.is_some()) {
            OpKind::Copy
        } else if from == Some(target) {
            if mods.alt { OpKind::Copy } else { OpKind::Move }
        } else if mods.shift || mods.command {
            OpKind::Move
        } else {
            OpKind::Copy
        }
    }

    fn drop_items(&mut self, d: DragState, pos: Option<Pos2>, mods: egui::Modifiers) {
        let Some(pos) = pos else { return };
        let Some((target, dest, _)) = self.drop_target(pos, Some(d.from), &d.items) else { return };
        let kind = self.drop_kind(Some(d.from), target, mods);
        let mode = if self.cfg.confirm_overwrite { Overwrite::Ask } else { Overwrite::All };
        let src_ssh = self.panels[d.from].ssh.clone();
        let dst_ssh = self.panels[target].ssh.clone();
        self.active = d.from;
        self.open_modal(Modal::CopyMove {
            kind,
            items: d.items,
            src_ssh,
            dest: dest.to_string_lossy().to_string(),
            dst_ssh,
            mode,
        });
    }

    /// Desenha o que está sendo arrastado e trata arquivos soltos vindos de fora.
    pub fn draw_drag_and_drop(&mut self, ctx: &egui::Context) {
        let t = self.theme;
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("dnd")));
        let font = FontId::proportional(13.0);

        if let Some(d) = &self.drag {
            if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
                let mods = ctx.input(|i| i.modifiers);
                let tgt = self.drop_target(pos, Some(d.from), &d.items);
                let text = match &tgt {
                    Some((target, dest, row)) => {
                        let verb = if self.drop_kind(Some(d.from), *target, mods) == OpKind::Copy { "Copiar" } else { "Mover" };
                        let name = dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| dest.to_string_lossy().to_string());
                        if let Some(r) = row.and_then(|r| self.row_rect(*target, r)) {
                            painter.rect_stroke(r, 4.0, Stroke::new(2.0, t.accent), egui::StrokeKind::Inside);
                        } else {
                            painter.rect_stroke(self.geom[*target].rect.shrink(2.0), 6.0, Stroke::new(3.0, t.accent), egui::StrokeKind::Inside);
                        }
                        format!("{verb} {} → {name}", d.label)
                    }
                    None => format!("{}  (solte no outro painel ou numa pasta)", d.label),
                };
                let g = painter.layout_no_wrap(text.clone(), font.clone(), Color32::WHITE);
                let r = Rect::from_min_size(pos + vec2(16.0, 14.0), g.size() + vec2(18.0, 10.0));
                painter.rect_filled(r.translate(vec2(0.0, 2.0)), 6.0, Color32::from_black_alpha(80));
                painter.rect_filled(r, 6.0, Color32::from_rgb(38, 86, 152));
                painter.text(r.center(), Align2::CENTER_CENTER, text, font.clone(), Color32::WHITE);
                if tgt.is_some() {
                    painter.text(r.left_bottom() + vec2(2.0, 4.0), Align2::LEFT_TOP, "Shift = mover · Alt = copiar", FontId::proportional(11.0), t.muted_fg);
                }
                ctx.request_repaint();
            }
            // soltou fora de qualquer painel
            if !ctx.input(|i| i.pointer.any_down()) && !ctx.input(|i| i.pointer.any_released()) {
                self.drag = None;
            }
        }

        // arquivos arrastados do Finder/Explorer
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering {
            let pos = ctx.input(|i| i.pointer.latest_pos());
            let target = pos.and_then(|p| (0..2).find(|&k| self.geom[k].rect.contains(p))).unwrap_or(self.active);
            let r = self.geom[target].rect;
            painter.rect_filled(r, 6.0, Color32::from_rgba_unmultiplied(66, 142, 240, 40));
            painter.rect_stroke(r.shrink(2.0), 6.0, Stroke::new(3.0, t.accent), egui::StrokeKind::Inside);
            painter.text(r.center(), Align2::CENTER_CENTER, "Solte para copiar para esta pasta", FontId::proportional(18.0), t.panel_fg);
            ctx.request_repaint();
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if !dropped.is_empty() && self.modal.is_none() {
            let pos = ctx.input(|i| i.pointer.latest_pos());
            let target = pos.and_then(|p| (0..2).find(|&k| self.geom[k].rect.contains(p))).unwrap_or(self.active);
            if self.panels[target].archive.is_some() {
                self.read_only_message();
                return;
            }
            let mut dest = self.panels[target].path.clone();
            if let Some(i) = pos.and_then(|p| self.hit_row(target, p)) {
                let e = &self.panels[target].entries[i];
                if e.is_dir && !e.is_parent {
                    dest = e.path.clone();
                }
            }
            let mods = ctx.input(|i| i.modifiers);
            let kind = if mods.shift || mods.command { OpKind::Move } else { OpKind::Copy };
            let mode = if self.cfg.confirm_overwrite { Overwrite::Ask } else { Overwrite::All };
            let dst_ssh = self.panels[target].ssh.clone();
            self.active = target;
            self.open_modal(Modal::CopyMove {
                kind,
                items: dropped,
                src_ssh: None,
                dest: dest.to_string_lossy().to_string(),
                dst_ssh,
                mode,
            });
        }
    }
}
