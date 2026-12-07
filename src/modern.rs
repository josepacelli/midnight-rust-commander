//! Interface gráfica moderna: cabeçalho azul com botões, barra lateral de locais,
//! cartões brancos para os dois painéis e barra de status.

use crate::app::{Action, App, Screen};
use crate::fsutil::{self, FileKind};
use crate::panel::{ListMode, SortBy};
use crate::ui::{MenuItem, Metrics};
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Rect, RichText, Sense, Stroke, pos2, vec2};
use std::path::PathBuf;

pub const SEARCH_ID: &str = "sidebar_search";

const NAVY: Color32 = Color32::from_rgb(46, 78, 126);
const WHITE: Color32 = Color32::WHITE;

fn header_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(WHITE))
            .fill(Color32::from_white_alpha(10))
            .stroke(Stroke::new(1.0, Color32::from_white_alpha(170)))
            .corner_radius(4),
    )
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(label).color(WHITE)).fill(NAVY).corner_radius(4))
}

fn card_frame(t: &crate::theme::Theme) -> egui::Frame {
    egui::Frame::new().fill(t.panel_bg).stroke(Stroke::new(1.0, t.border)).corner_radius(6).inner_margin(Margin::symmetric(16, 12))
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

fn paint_icon(p: &egui::Painter, at: egui::Pos2, kind: FileKind, is_parent: bool, on_dark: bool) {
    match kind {
        FileKind::Dir => {
            let c = if on_dark { Color32::from_rgb(250, 214, 120) } else { Color32::from_rgb(226, 170, 60) };
            p.rect_filled(Rect::from_min_size(at + vec2(0.0, 0.0), vec2(7.0, 4.0)), 1.5, c);
            p.rect_filled(Rect::from_min_size(at + vec2(0.0, 2.5), vec2(16.0, 11.0)), 2.0, c);
            if is_parent {
                let m = at + vec2(8.0, 8.0);
                let col = if on_dark { NAVY } else { WHITE };
                p.line_segment([m + vec2(0.0, -3.5), m + vec2(0.0, 3.5)], Stroke::new(1.5, col));
                p.line_segment([m + vec2(-3.0, -0.5), m + vec2(0.0, -3.5)], Stroke::new(1.5, col));
                p.line_segment([m + vec2(3.0, -0.5), m + vec2(0.0, -3.5)], Stroke::new(1.5, col));
            }
        }
        _ => {
            let (fill, stroke) = match kind {
                FileKind::Archive => (Color32::from_rgb(222, 200, 240), Color32::from_rgb(140, 60, 150)),
                FileKind::Media => (Color32::from_rgb(200, 232, 236), Color32::from_rgb(0, 110, 130)),
                FileKind::Exec => (Color32::from_rgb(208, 236, 214), Color32::from_rgb(52, 125, 74)),
                FileKind::Doc => (Color32::from_rgb(214, 226, 246), NAVY),
                FileKind::Link => (Color32::from_rgb(210, 238, 240), Color32::from_rgb(0, 120, 130)),
                _ => (Color32::from_rgb(244, 245, 247), Color32::from_rgb(150, 155, 165)),
            };
            let r = Rect::from_min_size(at + vec2(2.0, -1.0), vec2(12.0, 15.0));
            p.rect_filled(r, 1.5, fill);
            p.rect_stroke(r, 1.5, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
            for k in 0..3 {
                let y = r.top() + 5.0 + k as f32 * 3.0;
                p.line_segment([pos2(r.left() + 3.0, y), pos2(r.right() - 3.0, y)], Stroke::new(1.0, stroke.gamma_multiply(0.6)));
            }
        }
    }
}

impl App {
    pub fn draw_main_modern(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mt = self.metrics(ui);
        let t = self.theme;
        let mut actions: Vec<Action> = vec![];

        // menus do botão "Mais"
        let menus: Vec<(&str, Vec<MenuItem>)> = vec![
            ("Arquivo", self.menu_items(1)),
            ("Comando", self.menu_items(2)),
            ("Opções", self.menu_items(3)),
            ("Painel esquerdo", self.menu_items(0)),
            ("Painel direito", self.menu_items(4)),
        ];

        // ---------------- cabeçalho
        let hdr = egui::Panel::top("m_header")
            .frame(egui::Frame::new().fill(NAVY).inner_margin(Margin { left: 16, right: 16, top: 10, bottom: 10 }))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    ui.label(RichText::new("Midnight Rust Commander").size(19.0).strong().color(WHITE));
                    ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).size(11.0).color(Color32::from_white_alpha(170)));
                    ui.add_space(14.0);
                    let tools: [(&str, &str, Action); 11] = [
                        ("SCP / SSH", "Conectar a servidor SCP/SSH estilo WinSCP (Cmd/Ctrl+K)", Action::SshConnect(self.active)),
                        ("Nova pasta", "Criar pasta (F7)", Action::Mkdir),
                        ("Novo arquivo", "Criar e editar um arquivo (Shift+F4)", Action::NewFile),
                        ("Copiar", "Copiar para o outro painel (F5)", Action::Copy),
                        ("Mover", "Mover ou renomear para o outro painel (F6)", Action::Move),
                        ("Apagar", "Enviar para a Lixeira (F8)", Action::Delete),
                        ("Buscar arquivos", "Buscar por nome ou conteúdo (Ctrl+F)", Action::FindFile),
                        ("Comparar pastas", "Marca as diferenças entre os painéis (Ctrl+X D)", Action::Compare),
                        ("Trocar painéis", "Troca os painéis de lado (Ctrl+U)", Action::Swap),
                        ("Terminal", "Abrir terminal na pasta ativa (Ctrl+X T)", Action::OpenTerminal),
                        ("Menu do usuário", "Comandos personalizados (F2)", Action::UserMenu),
                    ];
                    for (label, tip, a) in tools {
                        if header_button(ui, label).on_hover_text(tip).clicked() {
                            actions.push(a);
                        }
                    }
                    if header_button(ui, "Configurações").clicked() {
                        actions.push(Action::Config);
                    }
                    let more = egui::Button::new(RichText::new("Mais ▾").color(WHITE))
                        .fill(Color32::from_white_alpha(10))
                        .stroke(Stroke::new(1.0, Color32::from_white_alpha(170)))
                        .corner_radius(4);
                    egui::containers::menu::MenuButton::from_button(more).ui(ui, |ui| {
                        for (title, items) in &menus {
                            ui.menu_button(*title, |ui| {
                                for it in items {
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
                    });
                    if header_button(ui, "Ajuda").on_hover_text("F1").clicked() {
                        actions.push(Action::Help);
                    }
                });
            });
        self.header_bottom = hdr.response.rect.bottom();

        // ---------------- barra de status
        let (n_items, n_dirs, marked) = {
            let p = &self.panels[self.active];
            let n = p.entries.iter().filter(|e| !e.is_parent).count();
            let d = p.entries.iter().filter(|e| e.is_dir && !e.is_parent).count();
            (n, d, p.marked_summary())
        };
        let space = self.panels[self.active].space;
        let act_path = fsutil::tilde(&self.panels[self.active].path);
        egui::Panel::bottom("m_status")
            .frame(egui::Frame::new().fill(Color32::from_rgb(232, 234, 238)).inner_margin(Margin::symmetric(14, 6)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut s = format!("{} itens · {} pastas", n_items, n_dirs);
                    if let Some((bytes, count)) = marked {
                        s.push_str(&format!(" · {} selecionados ({})", count, fsutil::human_size(bytes)));
                    }
                    if self.cmd_job.is_some() {
                        s.push_str(" · executando comando...");
                    }
                    if self.dirsize.is_some() {
                        s.push_str(" · calculando tamanhos...");
                    }
                    ui.label(RichText::new(s).size(12.5).color(t.panel_fg));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let free = space
                            .map(|(f, tot)| format!("Livre: {} de {}  ·  ", fsutil::human_size(f), fsutil::human_size(tot)))
                            .unwrap_or_default();
                        ui.label(RichText::new(format!("{free}Pasta ativa: {act_path}")).size(12.0).color(t.muted_fg));
                    });
                });
            });

        // ---------------- barra lateral
        egui::Panel::left("m_side")
            .resizable(true)
            .default_size(260.0)
            .size_range(190.0..=420.0)
            .frame(egui::Frame::new().fill(WHITE).inner_margin(Margin::symmetric(12, 12)).stroke(Stroke::new(1.0, t.border)))
            .show(ui, |ui| {
                self.draw_sidebar(ui, &mut actions);
            });

        // ---------------- área central
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let full = ui.max_rect();
            ui.painter().rect_filled(full, 0.0, t.app_bg);
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(full.shrink2(vec2(14.0, 12.0))));
            self.draw_center_modern(&mut inner, &mt, &mut actions);
        });

        for a in actions {
            self.run_action(&ctx, a);
        }
        if self.menu.is_some() {
            let bar = Rect::from_min_size(pos2(0.0, self.header_bottom - mt.rh), vec2(ctx.content_rect().width(), mt.rh));
            self.draw_dropdown(&ctx, &mt, bar);
        }
        let at = pos2(ctx.content_rect().center().x, ctx.content_rect().bottom() - 80.0);
        self.draw_flash(&ctx, &mt, at);
    }

    fn draw_sidebar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let t = self.theme;
        ui.label(RichText::new("Locais").size(19.0).color(NAVY));
        ui.add_space(4.0);
        let resp = ui.add(
            egui::TextEdit::singleline(&mut self.side_search)
                .id(egui::Id::new(SEARCH_ID))
                .hint_text("Buscar pasta ou favorito")
                .desired_width(f32::INFINITY),
        );
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.side_search.clear();
            resp.surrender_focus();
        }
        ui.add_space(6.0);

        let q = self.side_search.trim().to_lowercase();
        let matches = |p: &PathBuf| q.is_empty() || p.to_string_lossy().to_lowercase().contains(&q);
        let mut sections: Vec<(&str, Vec<PathBuf>)> = vec![];
        sections.push(("FAVORITOS", self.cfg.hotlist.iter().filter(|p| matches(p)).cloned().collect()));
        sections.push(("VOLUMES", volumes().into_iter().filter(|p| matches(p)).collect()));
        let mut recent: Vec<PathBuf> = vec![];
        for p in self.panels[self.active].history.iter().rev() {
            if !recent.contains(p) && !self.cfg.hotlist.contains(p) {
                recent.push(p.clone());
            }
            if recent.len() >= 6 {
                break;
            }
        }
        sections.push(("RECENTES", recent.into_iter().filter(|p| matches(p)).collect()));

        // digitou um caminho existente: oferece ir direto
        let typed = crate::app::expand_tilde(self.side_search.trim());
        let typed_dir = !self.side_search.trim().is_empty() && typed.is_absolute() && typed.is_dir();
        let mut go: Option<PathBuf> = None;
        if enter {
            if typed_dir {
                go = Some(typed.clone());
            } else if let Some(p) = sections.iter().flat_map(|s| s.1.iter()).next() {
                go = Some(p.clone());
            }
        }

        let active_path = self.panels[self.active].path.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - 36.0).show(ui, |ui| {
            if typed_dir {
                if side_item(ui, &t, "Ir para esta pasta", &fsutil::tilde(&typed), false).clicked() {
                    go = Some(typed.clone());
                }
            }
            ui.add_space(4.0);
            ui.label(RichText::new("REMOTO (SCP / SSH)").size(11.0).strong().color(t.muted_fg));
            if side_item(ui, &t, "Conectar SCP / SSH...", "Gerenciador estilo WinSCP", false).clicked() {
                actions.push(Action::SshConnect(self.active));
            }
            if self.panels[self.active].is_remote() {
                let auth = self.panels[self.active].ssh.as_ref().map(|s| s.label()).unwrap_or_default();
                if side_item(ui, &t, "Desconectar SSH", &auth, true).clicked() {
                    actions.push(Action::SshDisconnect(self.active));
                }
            }
            for (title, list) in &sections {
                if list.is_empty() {
                    continue;
                }
                ui.add_space(6.0);
                ui.label(RichText::new(*title).size(11.0).color(t.muted_fg).strong());
                for p in list {
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().to_string());
                    let sub = fsutil::tilde(p);
                    if side_item(ui, &t, &name, &sub, *p == active_path).clicked() {
                        go = Some(p.clone());
                    }
                }
            }
        });
        ui.add_space(4.0);
        if ui.add_sized([ui.available_width(), 26.0], egui::Button::new("+ Favoritar pasta atual")).clicked() {
            actions.push(Action::AddHotlist);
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

    fn draw_center_modern(&mut self, ui: &mut egui::Ui, mt: &Metrics, actions: &mut Vec<Action>) {
        let t = self.theme;

        // cartão do item selecionado
        let cur = self.panels[self.active].current().cloned();
        card_frame(&t).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let title = match &cur {
                    Some(e) if e.is_parent => "Pasta acima".to_string(),
                    Some(e) => e.name.clone(),
                    None => "(pasta vazia)".to_string(),
                };
                let w = (ui.available_width() * 0.45).max(160.0);
                let font = FontId::proportional(22.0);
                let shown = fit(ui.painter(), &title, &font, w);
                ui.label(RichText::new(shown).font(font).color(t.panel_fg)).on_hover_text(&title);
                ui.add_space(10.0);
                let is_dir = cur.as_ref().map(|e| e.is_dir).unwrap_or(false);
                if primary_button(ui, if is_dir { "Abrir pasta" } else { "Abrir" }).clicked() {
                    if is_dir {
                        self.enter_current();
                    } else {
                        actions.push(Action::OpenDefault);
                    }
                }
                if ui.button("Ver").on_hover_text("F3").clicked() {
                    actions.push(Action::View);
                }
                if ui.add_enabled(!is_dir, egui::Button::new("Editar")).on_hover_text("F4").clicked() {
                    actions.push(Action::Edit);
                }
                if ui.button("Renomear").on_hover_text("Shift+F6").clicked() {
                    actions.push(Action::RenameHere);
                }
                if ui.button("Copiar caminho").clicked() {
                    actions.push(Action::CopyPath);
                }
                if ui.button("Permissões").clicked() {
                    actions.push(Action::Chmod);
                }
                if ui.button("Excluir").on_hover_text("F8").clicked() {
                    actions.push(Action::Delete);
                }
            });
            let sub = match &cur {
                Some(e) if e.is_parent => format!("Voltar para {}", fsutil::tilde(&e.path)),
                Some(e) => {
                    let kind = if e.is_link {
                        "Link".to_string()
                    } else if e.is_dir {
                        "Pasta".to_string()
                    } else if e.ext().is_empty() {
                        "Arquivo".to_string()
                    } else {
                        format!("Arquivo {}", e.ext().to_uppercase())
                    };
                    let size = if e.is_dir {
                        e.dir_size.map(fsutil::human_size).unwrap_or_else(|| "tamanho não calculado".into())
                    } else {
                        format!("{} ({} bytes)", fsutil::human_size(e.size), fsutil::pretty_bytes(e.size))
                    };
                    format!(
                        "{kind}  ·  {size}  ·  modificado em {}  ·  {}",
                        fsutil::format_time_full(e.modified),
                        fsutil::perm_string(e)
                    )
                }
                None => String::new(),
            };
            ui.label(RichText::new(sub).size(13.0).color(t.muted_fg));
        });
        ui.add_space(10.0);

        // abas + navegação
        ui.horizontal_wrapped(|ui| {
            let on_files = matches!(self.screen, Screen::Panels);
            if tab(ui, "Arquivos", on_files).clicked() {
                self.screen = Screen::Panels;
            }
            if tab(ui, "Saída de comandos", !on_files).clicked() {
                actions.push(Action::ShowOutput);
            }
            let info_on = self.panels[1 - self.active].mode == ListMode::Info;
            if tab(ui, "Informações", info_on).on_hover_text("Mostra detalhes do item no outro painel").clicked() {
                let side = 1 - self.active;
                let mode = if info_on { ListMode::Full } else { ListMode::Info };
                actions.push(Action::SetMode(side, mode));
            }
            let qv_on = self.panels[1 - self.active].mode == ListMode::QuickView;
            if tab(ui, "Visualização rápida", qv_on).clicked() {
                let side = 1 - self.active;
                let mode = if qv_on { ListMode::Full } else { ListMode::QuickView };
                actions.push(Action::SetMode(side, mode));
            }
            ui.add_space(14.0);
            let a = self.active;
            let can_back = self.panels[a].hist_pos > 0;
            let can_fwd = self.panels[a].hist_pos + 1 < self.panels[a].history.len();
            if ui.add_enabled(can_back, egui::Button::new("◀ Voltar")).clicked() {
                self.panels[a].history_back();
            }
            if ui.add_enabled(can_fwd, egui::Button::new("Avançar ▶")).clicked() {
                self.panels[a].history_forward();
            }
            if ui.button("Acima").on_hover_text("Pasta de cima (Backspace)").clicked() {
                self.panels[a].go_parent();
            }
            if ui.button("Atualizar").on_hover_text("Ctrl+R").clicked() {
                actions.push(Action::Reload);
            }
            let mut hidden = self.cfg.show_hidden;
            if ui.checkbox(&mut hidden, "Ocultos").changed() {
                actions.push(Action::ToggleHidden);
            }
        });
        ui.add_space(8.0);

        // cartões dos painéis + linha de comando
        let avail = ui.available_rect_before_wrap();
        let cmd_h = 40.0;
        let cards = Rect::from_min_max(avail.min, pos2(avail.right(), avail.bottom() - cmd_h - 10.0));
        let cmd = Rect::from_min_max(pos2(avail.left(), avail.bottom() - cmd_h), avail.max);
        match self.screen {
            Screen::Output => {
                let p = ui.painter().clone();
                p.rect_filled(cards, 6.0, t.panel_bg);
                p.rect_stroke(cards, 6.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
                self.draw_output(ui, mt, cards.shrink(8.0));
            }
            _ => {
                let gap = 12.0;
                let mid = cards.center().x;
                let left = Rect::from_min_max(cards.min, pos2(mid - gap / 2.0, cards.bottom()));
                let right = Rect::from_min_max(pos2(mid + gap / 2.0, cards.top()), cards.max);
                self.draw_panel_modern(ui, mt, left, 0);
                self.draw_panel_modern(ui, mt, right, 1);
            }
        }
        self.draw_cmd_modern(ui, cmd);
        ui.allocate_rect(avail, Sense::hover());
    }

    fn draw_cmd_modern(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let t = self.theme;
        let p = ui.painter().clone();
        p.rect_filled(rect, 6.0, t.panel_bg);
        let focused_box = self.modal.is_none() && ui.memory(|m| m.focused()).is_none();
        p.rect_stroke(rect, 6.0, Stroke::new(if focused_box { 1.5 } else { 1.0 }, if focused_box { NAVY } else { t.border }), egui::StrokeKind::Inside);
        let font = FontId::proportional(14.0);
        let mono = FontId::monospace(13.5);
        let x0 = rect.left() + 12.0;
        let label = p.text(pos2(x0, rect.center().y), Align2::LEFT_CENTER, "Comando", FontId::proportional(13.0), NAVY);
        let prompt = format!("{}", self.prompt());
        let pr = p.text(pos2(label.right() + 12.0, rect.center().y), Align2::LEFT_CENTER, prompt, mono.clone(), t.muted_fg);
        let room = rect.right() - pr.right() - 20.0;
        let text = if self.cmdline.is_empty() { String::new() } else { fit(&p, &self.cmdline, &mono, room) };
        let tr = p.text(pos2(pr.right() + 4.0, rect.center().y), Align2::LEFT_CENTER, &text, mono, t.panel_fg);
        let blink = (ui.ctx().input(|i| i.time) * 2.0) as i64 % 2 == 0 || self.screenshot.is_some();
        if blink && focused_box {
            let x = if text.is_empty() { pr.right() + 4.0 } else { tr.right() + 1.0 };
            p.line_segment([pos2(x, rect.center().y - 8.0), pos2(x, rect.center().y + 8.0)], Stroke::new(1.5, NAVY));
        }
        if self.cmdline.is_empty() {
            let hint = if self.cfg.show_hints {
                crate::ui::HINTS[self.hint_index].trim_start_matches("Dica: ").to_string()
            } else {
                "Digite um comando e tecle Enter".to_string()
            };
            let now = ui.ctx().input(|i| i.time);
            if self.screenshot.is_none() && now - self.hint_time > 20.0 {
                self.hint_time = now;
                self.hint_index = (self.hint_index + 1) % crate::ui::HINTS.len();
            }
            let room = rect.right() - pr.right() - 30.0;
            let h = fit(&p, &hint, &font, room);
            p.text(pos2(pr.right() + 14.0, rect.center().y), Align2::LEFT_CENTER, h, font, Color32::from_gray(160));
        }
        if self.screenshot.is_none() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        if ui.interact(rect, egui::Id::new("m_cmd"), Sense::click()).clicked() {
            ui.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
    }

    pub fn draw_panel_modern(&mut self, ui: &mut egui::Ui, mt: &Metrics, rect: Rect, idx: usize) {
        let t = self.theme;
        let p = ui.painter().clone();
        let active = idx == self.active;
        p.rect_filled(rect, 6.0, t.panel_bg);
        p.rect_stroke(
            rect,
            6.0,
            if active { Stroke::new(2.0, NAVY) } else { Stroke::new(1.0, t.border) },
            egui::StrokeKind::Inside,
        );
        let inner = rect.shrink2(vec2(14.0, 10.0));
        let title_font = FontId::proportional(17.0);
        let small = FontId::proportional(12.0);
        let row_font = FontId::proportional(14.0);
        let row_h = 24.0;

        // título: nome da pasta + caminho
        let path = self.panels[idx].path.clone();
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string_lossy().to_string());
        let count = self.panels[idx].entries.iter().filter(|e| !e.is_parent).count();
        let side = if idx == 0 { "Esquerdo" } else { "Direito" };
        let right_txt = format!("{side} · {count} itens");
        let rt = p.text(pos2(inner.right(), inner.top() + 10.0), Align2::RIGHT_CENTER, &right_txt, small.clone(), t.muted_fg);
        let tname = fit(&p, &name, &title_font, rt.left() - inner.left() - 12.0);
        p.text(pos2(inner.left(), inner.top() + 10.0), Align2::LEFT_CENTER, tname, title_font, NAVY);
        let tpath = fit(&p, &fsutil::tilde(&path), &small, inner.width());
        p.text(pos2(inner.left(), inner.top() + 30.0), Align2::LEFT_CENTER, tpath, small.clone(), t.muted_fg);
        let sep_y = inner.top() + 44.0;
        p.line_segment([pos2(inner.left(), sep_y), pos2(inner.right(), sep_y)], Stroke::new(1.0, t.border));

        let footer_h = 30.0;
        let body = Rect::from_min_max(pos2(inner.left(), sep_y + 6.0), pos2(inner.right(), inner.bottom() - footer_h));
        let mode = self.panels[idx].mode;
        if matches!(mode, ListMode::Info | ListMode::QuickView) {
            self.geom[idx] = crate::app::PanelGeom { rect, ..Default::default() };
            if mode == ListMode::Info {
                self.draw_info(ui, mt, body, idx);
            } else {
                self.draw_quickview(ui, mt, body, idx);
            }
            let resp = ui.interact(rect, egui::Id::new(("mpanel", idx)), Sense::click());
            if resp.clicked() && self.modal.is_none() {
                self.active = 1 - idx;
            }
            return;
        }

        // colunas
        let header = Rect::from_min_size(body.min, vec2(body.width(), 22.0));
        let list = Rect::from_min_max(pos2(body.left(), header.bottom() + 2.0), body.max);
        let rows = ((list.height() / row_h).floor() as usize).max(1);
        let brief = mode == ListMode::Brief;
        let long = mode == ListMode::Long;
        let cols = if brief { 2 } else { 1 };
        self.page_rows[idx] = rows;
        let date_w = 128.0;
        let size_w = 80.0;
        let perm_w = if long { 96.0 } else { 0.0 };
        let x_date = body.right() - date_w;
        let x_size_r = x_date - 14.0;
        let x_perm = x_size_r - size_w - 10.0 - perm_w;
        let name_right = if brief { body.center().x - 8.0 } else if long { x_perm - 8.0 } else { x_size_r - size_w - 8.0 };
        let hdr_font = FontId::proportional(12.5);
        let panel = &self.panels[idx];
        let mut header_cols: Vec<(String, Rect, Option<SortBy>)> = vec![];
        let arrow = |s: SortBy| if panel.sort == s { if panel.reverse { " ↓" } else { " ↑" } } else { "" };
        header_cols.push((format!("Nome{}", arrow(SortBy::Name)), Rect::from_min_max(header.min, pos2(name_right, header.bottom())), Some(SortBy::Name)));
        if !brief {
            if long {
                header_cols.push(("Permissões".into(), Rect::from_min_max(pos2(x_perm, header.top()), pos2(x_perm + perm_w, header.bottom())), None));
            }
            header_cols.push((format!("Tamanho{}", arrow(SortBy::Size)), Rect::from_min_max(pos2(x_size_r - size_w, header.top()), pos2(x_size_r, header.bottom())), Some(SortBy::Size)));
            header_cols.push((format!("Modificado{}", arrow(SortBy::Modified)), Rect::from_min_max(pos2(x_date, header.top()), header.max), Some(SortBy::Modified)));
        }
        for (label, r, _) in &header_cols {
            let align = if label.starts_with("Tamanho") { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
            let x = if align == Align2::RIGHT_CENTER { r.right() } else { r.left() + if label.starts_with("Nome") { 24.0 } else { 0.0 } };
            p.text(pos2(x, r.center().y), align, label, hdr_font.clone(), t.header_fg);
        }
        p.line_segment([pos2(body.left(), header.bottom() + 1.0), pos2(body.right(), header.bottom() + 1.0)], Stroke::new(1.0, Color32::from_gray(232)));

        let visible = rows * cols;
        self.panels[idx].ensure_visible(visible);
        let panel = &self.panels[idx];
        let n = panel.entries.len();
        let hover_pos = ui.ctx().pointer_hover_pos();
        let col_w = if brief { body.width() / 2.0 } else { body.width() };
        self.geom[idx] = crate::app::PanelGeom { rect, list, row_h, rows, cols };
        for slot in 0..visible {
            let i = panel.top + slot;
            if i >= n {
                break;
            }
            let e = &panel.entries[i];
            let (c, r) = (slot / rows, slot % rows);
            let row = Rect::from_min_size(pos2(list.left() + c as f32 * col_w, list.top() + r as f32 * row_h), vec2(col_w - if brief { 6.0 } else { 0.0 }, row_h));
            let is_cursor = i == panel.cursor;
            let marked = panel.marked.contains(&e.name);
            let kind = fsutil::file_kind(e);
            let mut fg = match kind {
                FileKind::Dir => t.dir_fg,
                FileKind::Link => t.link_fg,
                FileKind::Exec => t.exec_fg,
                FileKind::Archive => t.archive_fg,
                FileKind::Media => t.media_fg,
                FileKind::Temp => t.temp_fg,
                _ => t.panel_fg,
            };
            let mut sub_fg = t.muted_fg;
            let on_dark = is_cursor && active;
            if marked {
                p.rect_filled(row, 4.0, t.marked_bg);
                fg = t.marked_fg;
            }
            if on_dark {
                p.rect_filled(row, 4.0, t.cursor_bg);
                fg = if marked { Color32::from_rgb(255, 214, 120) } else { t.cursor_fg };
                sub_fg = Color32::from_rgb(214, 222, 236);
            } else if is_cursor {
                p.rect_filled(row, 4.0, t.cursor_inactive_bg);
            } else if hover_pos.map(|h| row.contains(h)).unwrap_or(false) && self.modal.is_none() {
                p.rect_filled(row, 4.0, Color32::from_rgb(243, 245, 249));
            }
            paint_icon(&p, pos2(row.left() + 4.0, row.top() + 5.0), if e.is_parent { FileKind::Dir } else { kind }, e.is_parent, on_dark);
            let label = if e.is_parent { "..".to_string() } else if let Some(lt) = &e.link_target { format!("{}  → {}", e.name, lt) } else { e.name.clone() };
            let max_w = (if brief { row.right() } else { name_right }) - row.left() - 30.0;
            let shown = fit(&p, &label, &row_font, max_w);
            let name_font = if e.is_dir { FontId::proportional(14.0) } else { row_font.clone() };
            p.text(pos2(row.left() + 26.0, row.center().y), Align2::LEFT_CENTER, shown, name_font, fg);
            if marked {
                p.text(pos2(row.left() + 1.0, row.center().y), Align2::LEFT_CENTER, "✔", FontId::proportional(10.0), fg);
            }
            if !brief {
                let size_s = if e.is_parent {
                    String::new()
                } else if let Some(ds) = e.dir_size {
                    fsutil::human_size(ds)
                } else if e.is_dir {
                    "pasta".to_string()
                } else {
                    fsutil::human_size(e.size)
                };
                p.text(pos2(x_size_r, row.center().y), Align2::RIGHT_CENTER, size_s, row_font.clone(), if e.is_dir && e.dir_size.is_none() { sub_fg } else { fg });
                p.text(pos2(x_date, row.center().y), Align2::LEFT_CENTER, fsutil::format_time(e.modified), FontId::proportional(13.0), sub_fg);
                if long {
                    p.text(pos2(x_perm, row.center().y), Align2::LEFT_CENTER, fsutil::perm_string(e), FontId::monospace(12.0), sub_fg);
                }
            }
        }
        if let Some(err) = &panel.error {
            p.text(list.center(), Align2::CENTER_CENTER, format!("Erro: {err}"), row_font.clone(), t.error_bg);
        } else if n == 0 {
            p.text(list.center(), Align2::CENTER_CENTER, "(pasta vazia)", row_font.clone(), t.muted_fg);
        }

        // rodapé: busca rápida / seleção / espaço em disco
        let fy = inner.bottom() - footer_h / 2.0 + 2.0;
        p.line_segment([pos2(inner.left(), inner.bottom() - footer_h + 2.0), pos2(inner.right(), inner.bottom() - footer_h + 2.0)], Stroke::new(1.0, Color32::from_gray(232)));
        let left_txt = if let Some(q) = &panel.quick_search {
            format!("Busca rápida: {q}▏")
        } else if let Some((bytes, cnt)) = panel.marked_summary() {
            format!("{cnt} selecionados · {}", fsutil::human_size(bytes))
        } else if !panel.filter.is_empty() {
            format!("Filtro: {}", panel.filter)
        } else {
            String::new()
        };
        let left_col = if panel.quick_search.is_some() { NAVY } else { t.marked_fg };
        p.text(pos2(inner.left(), fy), Align2::LEFT_CENTER, left_txt, small.clone(), left_col);
        if let Some((free, total)) = panel.space {
            let used = if total > 0 { 1.0 - free as f32 / total as f32 } else { 0.0 };
            let bar = Rect::from_min_size(pos2(inner.right() - 120.0, fy - 4.0), vec2(120.0, 8.0));
            p.rect_filled(bar, 4.0, Color32::from_gray(228));
            let fill = Rect::from_min_size(bar.min, vec2(bar.width() * used, bar.height()));
            let col = if used > 0.9 { Color32::from_rgb(200, 90, 40) } else { Color32::from_rgb(60, 130, 80) };
            p.rect_filled(fill, 4.0, col);
            p.text(pos2(bar.left() - 8.0, fy), Align2::RIGHT_CENTER, format!("{} livres", fsutil::human_size(free)), small.clone(), t.muted_fg);
        }

        // mouse
        let resp = ui.interact(rect, egui::Id::new(("mpanel", idx)), Sense::click_and_drag());
        if !self.modal.is_none() || self.menu.is_some() {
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
        if resp.clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                if header.contains(pp) {
                    self.active = idx;
                    for (_, r, sort) in &header_cols {
                        if r.contains(pp) {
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
            }
        }
        let ctx = ui.ctx().clone();
        self.panel_pointer(&ctx, &resp, idx);
    }
}

fn tab(ui: &mut egui::Ui, label: &str, on: bool) -> egui::Response {
    let b = if on {
        egui::Button::new(RichText::new(label).color(WHITE)).fill(NAVY).stroke(Stroke::new(1.0, NAVY))
    } else {
        egui::Button::new(RichText::new(label).color(Color32::from_rgb(34, 36, 40))).fill(WHITE).stroke(Stroke::new(1.0, Color32::from_rgb(204, 208, 214)))
    };
    ui.add(b.corner_radius(CornerRadius::same(4)))
}

fn side_item(ui: &mut egui::Ui, t: &crate::theme::Theme, name: &str, sub: &str, selected: bool) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 44.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 4.0, Color32::from_rgb(228, 234, 244));
        p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 1.0, NAVY);
    } else if resp.hovered() {
        p.rect_filled(rect, 4.0, Color32::from_rgb(244, 246, 249));
    }
    let nf = FontId::proportional(15.0);
    let sf = FontId::proportional(11.5);
    let n = fit(p, name, &nf, w - 20.0);
    let s = fit(p, sub, &sf, w - 20.0);
    p.text(pos2(rect.left() + 10.0, rect.top() + 14.0), Align2::LEFT_CENTER, n, nf, if selected { NAVY } else { t.panel_fg });
    p.text(pos2(rect.left() + 10.0, rect.top() + 32.0), Align2::LEFT_CENTER, s, sf, t.muted_fg);
    resp.on_hover_text(sub)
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
        for c in b'A'..=b'Z' {
            let p = PathBuf::from(format!("{}:\\", c as char));
            if p.exists() {
                v.push(p);
            }
        }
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
