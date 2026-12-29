//! Janelas de diálogo: confirmações, copiar/mover, criar pasta, buscar arquivo,
//! favoritos, históricos, permissões, menu do usuário, configuração e progresso.

use crate::app::{Action, App, FindDialog, Modal, Screen};
use crate::config::{UserMenuItem, default_user_menu};
use crate::fsutil;
use crate::jobs::{self, Control, ConflictAnswer, OpKind, Overwrite};
use crate::panel::SortBy;
use crate::theme::ThemeKind;
use crate::ui::ellipsize_left;
use crate::theme::b;
use eframe::egui::{self, Color32, Key, RichText, Stroke};
use std::path::PathBuf;

/// Ajuda com os nomes de teclas e programas do sistema atual.
fn help_text() -> String {
    if cfg!(target_os = "macos") {
        return HELP_TEXT.replace("Cmd/Ctrl", "Cmd");
    }
    HELP_TEXT
        .replace("Cmd/Ctrl", "Ctrl")
        .replace(" (Fn+Enter no Mac)", "")
        .replace("Finder", if cfg!(windows) { "Explorer" } else { "gerenciador de arquivos" })
}

const HELP_TEXT: &str = "\
TECLAS PRINCIPAIS
  F1  Ajuda               F2  Menu do usuário
  F3  Ver arquivo         F4  Editar arquivo (Shift+F4: novo arquivo)
  F5  Copiar              F6  Mover/renomear (Shift+F6: renomear aqui)
  F7  Criar pasta         F8  Apagar (Lixeira por padrão)
  F9  Menus               F10 Sair
  Esc + número (1..0) funciona como F1..F10.

NAVEGAÇÃO
  Setas, PgUp/PgDn, Home/End   mover o cursor
  Enter                        entrar na pasta / abrir arquivo com o app padrão
  Backspace ou ←               voltar à pasta de cima
  →                            entrar na pasta
  Tab                          alternar painel ativo
  Alt+← / Alt+→ (Alt+Y/Alt+U)  voltar/avançar no histórico de pastas
  Alt+H                        histórico de pastas
  Ctrl+S                       busca rápida pelo nome (Ctrl+S de novo: próximo)
  Ctrl+G / Alt+C               ir para uma pasta digitando o caminho
  Ctrl+D ou Ctrl+\\            pastas favoritas
  Clique no \"<\" do painel        voltar;  \".[^]>\" abre o histórico

SELEÇÃO
  Insert (Fn+Enter no Mac), Espaço ou Ctrl+T   marcar/desmarcar arquivo ou pasta
  Shift+↑/↓                    marcar enquanto anda
  Shift+PgUp/PgDn/Home/End     marcar em bloco
  Cmd/Ctrl+clique              marcar/desmarcar um item
  Shift+clique                 marcar do cursor até o item clicado
  Cmd/Ctrl+A                   marcar tudo   ·   Ctrl+Shift+A desmarcar tudo
  +   tela para selecionar por tipo ou padrão (ex.: *.jpg;*.png)
  -   tela para desmarcar por tipo ou padrão    *   inverter seleção

MOUSE
  Botão direito                menu com todas as ações do item ou seleção
  Arrastar para o outro painel copia (Shift = mover); soltar sobre uma
  pasta copia para dentro dela. Arquivos arrastados do Finder também
  podem ser soltos num painel.

COMPACTAR
  Ctrl+Z                       compactar em ZIP, 7Z, TAR, TAR.GZ, TAR.XZ, TAR.BZ2 ou GZIP
  Ctrl+Shift+Z                 extrair ZIP, JAR, RAR, 7Z, TAR e GZIP
  Na janela de copiar/mover/compactar: Alt+D destino, Alt+1/Alt+2 pasta
  deste/do outro painel, Alt+B iniciar em segundo plano.
  Durante a operação: Espaço pausa, Alt+P pula, Alt+B segundo plano
  (de novo para restaurar), Esc pede confirmação para cancelar.

COMANDOS
  Digite um comando e Enter: executa na pasta do painel ativo.
  Ctrl+Enter / Alt+Enter       insere o nome do arquivo na linha de comando
  Alt+P / Alt+N, Ctrl+↑/↓      comandos anteriores / seguintes
  Ctrl+E                       histórico de comandos
  Ctrl+O                       mostrar a saída dos comandos
  Macros: %f arquivo, %p caminho completo, %d pasta, %D pasta do outro painel,
          %s selecionados.  cd, clear e exit são internos.

OUTROS
  Cmd/Ctrl+K ou Ctrl+N         conectar a máquina remota via SCP / SSH (estilo WinSCP)
  Ctrl+R  reler painéis        Ctrl+U  trocar painéis
  Ctrl+H  mostrar ocultos      Alt+I   mesma pasta no outro painel
  Ctrl+F  buscar arquivos      Ctrl+Espaço  tamanho das pastas
  Ctrl+X D comparar pastas     Ctrl+X C permissões    Ctrl+X S link simbólico
  Ctrl+X H adicionar favorito  Ctrl+X T abrir terminal aqui
  Cmd/Ctrl+C copia o caminho do arquivo para a área de transferência

VISUALIZADOR (F3)
  F2 quebra de linha, F4 texto/hexadecimal, F5 ir para linha, F7 ou / buscar,
  n próximo resultado, F9 abrir com app padrão, Esc/F3/F10/q sair.

EDITOR (F4)
  F2 ou Cmd/Ctrl+S salvar, F7 ou Cmd/Ctrl+F buscar, Shift+F7 próximo, F10/Esc sair.
";

/// "\"nome\"" para um item, "N itens" para vários.
fn describe(items: &[PathBuf]) -> String {
    match items {
        [one] => format!("\"{}\"", ellipsize_left(&one.file_name().unwrap_or_default().to_string_lossy(), 40)),
        _ => format!("{} itens", items.len()),
    }
}

/// Pasta de origem e os primeiros nomes da seleção.
fn origin_label(items: &[PathBuf], ssh: Option<&crate::ssh::SshSession>) -> String {
    let dir = items.first().and_then(|p| p.parent()).map(|p| p.display().to_string()).unwrap_or_default();
    let server = ssh.map(|s| format!(" ({})", s.label())).unwrap_or_default();
    let mut text = format!("Origem{server}: {}", ellipsize_left(&dir, 68));
    if items.len() > 1 {
        let names: Vec<_> = items.iter().take(3).map(|p| p.file_name().unwrap_or_default().to_string_lossy()).collect();
        text.push_str(&format!("\nSeleção: {}", names.join(", ")));
        if items.len() > 3 {
            text.push_str(&format!(" e mais {}", items.len() - 3));
        }
    }
    text
}

fn mode_label(mode: Overwrite) -> &'static str {
    match mode {
        Overwrite::Ask => "Perguntar",
        Overwrite::All => "Substituir",
        Overwrite::Skip => "Pular",
        Overwrite::IfNewer => "Só se mais novo",
    }
}

/// Atalho Alt+tecla. Descarta o texto que o macOS gera com Option.
fn alt_key(ctx: &egui::Context, key: Key) -> bool {
    ctx.input_mut(|i| {
        let hit = i.consume_key(egui::Modifiers::ALT, key);
        if hit {
            i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
        }
        hit
    })
}

fn panel_shortcut(ctx: &egui::Context) -> Option<usize> {
    [Key::Num1, Key::Num2].into_iter().position(|k| alt_key(ctx, k))
}

/// Botões que preenchem o destino com a pasta deste ou do outro painel.
fn shortcut_buttons(ui: &mut egui::Ui, paths: &[Option<String>; 2], picked: Option<usize>, dest: &mut String) {
    ui.horizontal(|ui| {
        for (i, label) in ["Este painel (Alt+1)", "Outro painel (Alt+2)"].into_iter().enumerate() {
            let Some(path) = &paths[i] else { continue };
            if ui.small_button(label).clicked() || picked == Some(i) {
                *dest = path.clone();
            }
        }
    });
}

fn progress_percent(frac: f32, control: Control, completed: bool) -> String {
    if control == Control::Items {
        if completed { return "100%".into(); }
        if frac > 0.0 && frac < 0.01 { return "<1%".into(); }
        return format!("{}%", ((frac * 100.0) as u32).min(99));
    }
    format!("{:.0}%", frac * 100.0)
}

fn clock(s: u64) -> String {
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

impl App {
    fn dialog_frame(&self, error: bool) -> egui::Frame {
        let t = self.theme;
        if crate::theme::MODERN_UI.load(std::sync::atomic::Ordering::Relaxed) {
            return egui::Frame::new()
                .fill(if error { t.error_bg } else { t.dialog_bg })
                .stroke(Stroke::new(1.0, t.border))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(20, 16))
                .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(60) });
        }
        egui::Frame::new()
            .fill(if error { t.error_bg } else { t.dialog_bg })
            .stroke(Stroke::new(1.0, if error { Color32::WHITE } else { t.dialog_fg }))
            .inner_margin(egui::Margin::symmetric(18, 12))
            .shadow(egui::epaint::Shadow { offset: [8, 8], blur: 0, spread: 0, color: Color32::from_black_alpha(150) })
    }

    fn title(ui: &mut egui::Ui, title: &str) {
        if crate::theme::MODERN_UI.load(std::sync::atomic::Ordering::Relaxed) {
            let c = if ui.visuals().override_text_color == Some(Color32::WHITE) || ui.visuals().dark_mode { Color32::from_rgb(236, 236, 236) } else { Color32::from_rgb(46, 78, 126) };
            ui.label(RichText::new(title).size(18.0).color(c));
            ui.separator();
            return;
        }
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(format!(" {title} ")).strong());
        });
        ui.separator();
    }

    pub fn draw_modals(&mut self, ctx: &egui::Context) {
        if self.job.is_some() {
            let conflict = self.job.as_ref().map(|j| j.progress.lock().unwrap().conflict.is_some()).unwrap_or(false);
            if !self.job_bg || conflict {
                self.draw_job(ctx);
                return;
            }
            self.draw_job_mini(ctx);
        }
        if self.modal.is_none() {
            return;
        }
        let mut modal = std::mem::replace(&mut self.modal, Modal::None);
        let first = self.modal_new;
        self.modal_new = false;
        // com uma lista suspensa aberta, Enter e Esc são dela
        let popup = egui::Popup::is_any_open(ctx);
        let enter = !popup && ctx.input(|i| i.key_pressed(Key::Enter));
        let esc = !popup && ctx.input(|i| i.key_pressed(Key::Escape));
        let keep = self.draw_modal(ctx, &mut modal, first, enter, esc);
        if keep && self.modal.is_none() {
            self.modal = modal;
        }
        // nenhum widget fica com foco depois que o diálogo fecha
        if self.modal.is_none() {
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
    }

    fn show<R>(&self, ctx: &egui::Context, id: &str, error: bool, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let frame = self.dialog_frame(error);
        let resp = egui::Modal::new(egui::Id::new(id)).frame(frame).show(ctx, |ui| {
            ui.set_width(width.min(ctx.content_rect().width() - 60.0));
            if error {
                ui.visuals_mut().override_text_color = Some(Color32::WHITE);
            }
            add(ui)
        });
        resp.inner
    }

    /// Retorna true para manter o diálogo aberto.
    fn draw_modal(&mut self, ctx: &egui::Context, modal: &mut Modal, first: bool, enter: bool, esc: bool) -> bool {
        match modal {
            Modal::None => false,
            Modal::Help => {
                let mut close = esc || enter;
                self.show(ctx, "help", false, 760.0, |ui| {
                    Self::title(ui, "Ajuda");
                    egui::ScrollArea::vertical().max_height(ctx.content_rect().height() - 160.0).show(ui, |ui| {
                        ui.label(RichText::new(help_text()).monospace());
                    });
                    ui.separator();
                    ui.vertical_centered(|ui| {
                        if ui.button(b("OK")).clicked() {
                            close = true;
                        }
                    });
                });
                !close
            }
            Modal::About => {
                let mut close = esc || enter;
                self.show(ctx, "about", false, 520.0, |ui| {
                    Self::title(ui, "Sobre");
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Midnight Rust Commander").heading().strong());
                        ui.label(format!("versão {}", env!("CARGO_PKG_VERSION")));
                        ui.add_space(6.0);
                        ui.label("Gerenciador de arquivos de dois painéis,\nmultiplataforma (macOS, Linux e Windows).");
                        ui.add_space(6.0);
                        ui.label("Feito em Rust com egui.");
                        ui.add_space(8.0);
                        if ui.button(b("OK")).clicked() {
                            close = true;
                        }
                    });
                });
                !close
            }
            Modal::Update { tag, url } => {
                let (tag, url) = (tag.clone(), url.clone());
                let mut close = esc;
                self.show(ctx, "update", false, 520.0, |ui| {
                    Self::title(ui, "Nova versão disponível");
                    ui.vertical_centered(|ui| {
                        ui.label(format!("A versão {} está disponível (você usa a {}).", tag, env!("CARGO_PKG_VERSION")));
                        ui.add_space(8.0);
                        if ui.button(b("Abrir página de download")).clicked() {
                            let _ = crate::fsutil::open_default(std::path::Path::new(&url));
                            close = true;
                        }
                        if ui.button(b("Depois")).clicked() {
                            close = true;
                        }
                    });
                });
                !close
            }
            Modal::Message { title, text, error } => {
                let mut close = esc || enter;
                let (title, text, error) = (title.clone(), text.clone(), *error);
                self.show(ctx, "message", error, 560.0, |ui| {
                    Self::title(ui, &title);
                    egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                        ui.label(text);
                    });
                    ui.add_space(8.0);
                    ui.vertical_centered(|ui| {
                        if ui.button(b("OK")).clicked() {
                            close = true;
                        }
                    });
                });
                !close
            }
            Modal::ConfirmQuit => {
                let mut answer = None;
                if esc {
                    answer = Some(false);
                }
                self.show(ctx, "quit", false, 380.0, |ui| {
                    Self::title(ui, "Sair");
                    ui.vertical_centered(|ui| {
                        ui.label("Deseja realmente sair?");
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add_space(90.0);
                            let y = ui.button(b("Sim"));
                            if first {
                                y.request_focus();
                            }
                            if y.clicked() || enter {
                                answer = Some(true);
                            }
                            if ui.button(b("Não")).clicked() {
                                answer = Some(false);
                            }
                        });
                    });
                });
                match answer {
                    Some(true) => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::ConfirmDelete { items, to_trash } => {
                let mut answer = None;
                let n = items.len();
                let panel = &self.panels[self.active];
                let remote = panel.is_remote();
                let mut trash = *to_trash && !remote;
                self.show(ctx, "delete", false, 480.0, |ui| {
                    let title = if n == 1 { "Apagar este item?".to_string() } else { format!("Apagar {n} itens?") };
                    Self::title(ui, &title);
                    let path = panel.display_path();
                    ui.label(crate::ui::ellipsize_mid(&path, 56)).on_hover_text(path);
                    ui.add_space(4.0);
                    let row = ui.text_style_height(&egui::TextStyle::Body);
                    egui::ScrollArea::vertical().max_height(132.0).show_rows(ui, row, n, |ui, range| {
                        for path in &items[range] {
                            let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                            ui.add(egui::Label::new(RichText::new(name).strong()).truncate());
                        }
                    });
                    ui.add_space(8.0);
                    if !remote {
                        ui.checkbox(&mut trash, "Usar a Lixeira");
                    }
                    if trash {
                        ui.label("Você poderá restaurar os itens pela Lixeira.");
                    } else {
                        let warning = if remote { "Exclusão permanente no servidor SSH. Esta ação não pode ser desfeita." }
                            else { "Esta ação não pode ser desfeita." };
                        ui.label(RichText::new(warning).strong());
                    }
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let button = if trash {
                            egui::Button::new(b("Mover para a Lixeira"))
                        } else {
                            egui::Button::new(RichText::new(b("Apagar permanentemente")).color(Color32::WHITE))
                                .fill(Color32::from_rgb(178, 39, 45))
                        };
                        let confirm = ui.add(button);
                        let cancel = ui.button(b("Cancelar"));
                        if esc || cancel.clicked() {
                            answer = Some(false);
                        } else if confirm.clicked() || (enter && !ui.memory(|m| m.focused().is_some())) {
                            answer = Some(true);
                        }
                    });
                });
                *to_trash = trash;
                match answer {
                    Some(true) => {
                        let items = std::mem::take(items);
                        self.start_delete(ctx, items, trash);
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::CopyMove { kind, items, src_ssh, dest, dst_ssh, mode } => {
                let is_scp = src_ssh.is_some() || dst_ssh.is_some();
                let verb = match (src_ssh.is_some(), dst_ssh.is_some(), *kind) {
                    (false, true, OpKind::Copy) => "Enviar via SCP",
                    (false, true, OpKind::Move) => "Mover via SCP",
                    (true, false, OpKind::Copy) => "Baixar via SCP",
                    (true, false, OpKind::Move) => "Mover do servidor SCP",
                    (_, _, OpKind::Copy) => "Copiar",
                    (_, _, OpKind::Move) => "Mover",
                };
                let title = format!("{verb} {}", describe(items));
                let origin = origin_label(items, src_ssh.as_deref());
                // atalhos só para painéis no mesmo lugar (local ou servidor) do destino
                let shortcuts = [self.active, self.other()].map(|k| {
                    let p = &self.panels[k];
                    let same = match (&p.ssh, &*dst_ssh) {
                        (None, None) => p.archive.is_none(),
                        (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                        _ => false,
                    };
                    same.then(|| p.path.to_string_lossy().to_string())
                });
                let focus_dest = first || alt_key(ctx, Key::D);
                let mut bg = self.start_bg ^ alt_key(ctx, Key::B);
                let picked = panel_shortcut(ctx);
                let mut answer = esc.then_some(false);
                self.show(ctx, "copymove", false, 640.0, |ui| {
                    Self::title(ui, &title);
                    ui.label(RichText::new(origin).small());
                    ui.add_space(6.0);
                    ui.label(match dst_ssh {
                        Some(s) => format!("Destino ({}):", s.label()),
                        None => "Destino:".into(),
                    });
                    let r = ui.add(egui::TextEdit::singleline(dest).desired_width(f32::INFINITY));
                    if focus_dest {
                        r.request_focus();
                    }
                    if items.len() == 1 && !is_scp {
                        ui.label(RichText::new("Para renomear, acrescente o novo nome ao destino.").small());
                    }
                    shortcut_buttons(ui, &shortcuts, picked, dest);
                    ui.add_space(6.0);
                    // Enter nestes controles age sobre eles, sem confirmar o diálogo
                    let mut busy = false;
                    if is_scp {
                        ui.label("Via SCP, arquivos existentes no destino são substituídos sem perguntar.");
                    } else {
                        ui.horizontal(|ui| {
                            ui.label("Se o arquivo já existir:");
                            busy |= egui::ComboBox::from_id_salt("conflict_mode")
                                .width(200.0)
                                .selected_text(mode_label(*mode))
                                .show_ui(ui, |ui| {
                                    for m in [Overwrite::Ask, Overwrite::All, Overwrite::Skip, Overwrite::IfNewer] {
                                        ui.selectable_value(mode, m, mode_label(m));
                                    }
                                })
                                .response
                                .has_focus();
                        });
                    }
                    busy |= ui.checkbox(&mut bg, "Iniciar em segundo plano (Alt+B)").has_focus();
                    if *kind == OpKind::Move {
                        ui.add_space(4.0);
                        ui.label(RichText::new("Atenção: os itens sairão da origem.").strong());
                    }
                    self.footer(ui, verb.split(' ').next().unwrap_or(verb), "Alt+D destino · Alt+1 este painel · Alt+2 outro painel", enter && !busy, &mut answer);
                });
                self.start_bg = bg;
                match answer {
                    Some(true) => {
                        let items = std::mem::take(items);
                        let (k, ss, d, ds, m) = (*kind, src_ssh.clone(), dest.clone(), dst_ssh.clone(), *mode);
                        self.start_copy_move_endpoints(ctx, k, items, ss, d, ds, m);
                        self.job_bg |= bg && self.job.is_some();
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::Mkdir { name } => {
                let r = self.input_dialog(ctx, "mkdir", "Criar pasta", "Nome da nova pasta:", name, first, enter, esc);
                match r {
                    Some(true) => {
                        let nm = name.trim().to_string();
                        if nm.is_empty() {
                            return false;
                        }
                        if let Some(sess) = self.panels[self.active].ssh.clone() {
                            let target = crate::ssh::join_remote(&crate::ssh::to_posix_str(&self.panels[self.active].path), &nm);
                            match sess.mkdir(&target) {
                                Ok(_) => {
                                    self.reload_both();
                                    let first_comp = nm.split('/').find(|s| !s.is_empty()).unwrap_or(&nm).to_string();
                                    self.act().select_name(&first_comp);
                                }
                                Err(e) => self.message("Erro SSH", format!("Não foi possível criar a pasta remota:\n{e}"), true),
                            }
                            return false;
                        }
                        let path = crate::app::expand_tilde(&nm);
                        let path = if path.is_absolute() { path } else { self.panels[self.active].path.join(path) };
                        match std::fs::create_dir_all(&path) {
                            Ok(_) => {
                                self.reload_both();
                                let first_comp = PathBuf::from(&nm).components().next().map(|c| c.as_os_str().to_string_lossy().to_string()).unwrap_or(nm.clone());
                                self.act().select_name(&first_comp);
                            }
                            Err(e) => self.message("Erro", format!("Não foi possível criar a pasta:\n{e}"), true),
                        }
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::NewFile { name } => {
                let r = self.input_dialog(ctx, "newfile", "Novo arquivo", "Nome do arquivo:", name, first, enter, esc);
                match r {
                    Some(true) => {
                        let nm = name.trim().to_string();
                        if nm.is_empty() {
                            return false;
                        }
                        let path = if self.panels[self.active].is_remote() {
                            PathBuf::from(crate::ssh::join_remote(&crate::ssh::to_posix_str(&self.panels[self.active].path), &nm))
                        } else {
                            self.panels[self.active].path.join(&nm)
                        };
                        self.edit_path(path);
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::Rename { from, name } => {
                let r = self.input_dialog(ctx, "rename", "Renomear", "Novo nome:", name, first, enter, esc);
                match r {
                    Some(true) => {
                        let nm = name.trim().to_string();
                        if nm.is_empty() {
                            return false;
                        }
                        if let Some(sess) = self.panels[self.active].ssh.clone() {
                            let from_s = crate::ssh::to_posix_str(from);
                            let parent_s = match from_s.trim_end_matches('/').rfind('/') {
                                Some(0) | None => "/".to_string(),
                                Some(i) => from_s[..i].to_string(),
                            };
                            let to_s = crate::ssh::join_remote(&parent_s, &nm);
                            match sess.rename(&from_s, &to_s) {
                                Ok(_) => {
                                    self.reload_both();
                                    self.act().select_name(&nm);
                                }
                                Err(e) => self.message("Erro SSH", format!("Não foi possível renomear:\n{e}"), true),
                            }
                            return false;
                        }
                        let to = from.parent().map(|p| p.join(&nm)).unwrap_or_else(|| PathBuf::from(&nm));
                        if to.exists() && &to != from && !jobs::is_case_rename(from, &to) {
                            self.message("Renomear", format!("Já existe um item chamado \"{nm}\"."), true);
                        } else if let Err(e) = std::fs::rename(&*from, &to) {
                            self.message("Erro", format!("Não foi possível renomear:\n{e}"), true);
                        } else {
                            self.reload_both();
                            self.act().select_name(&nm);
                        }
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::QuickCd { path } => {
                let r = self.input_dialog(ctx, "quickcd", "Ir para pasta", "Caminho (aceita ~):", path, first, enter, esc);
                match r {
                    Some(true) => {
                        let p = if self.panels[self.active].is_remote() {
                            PathBuf::from(path.trim())
                        } else {
                            crate::app::expand_tilde(path.trim())
                        };
                        self.open_place(self.active, p);
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::Pattern { select, pattern, dirs } => {
                let mut answer = None;
                if esc {
                    answer = Some(false);
                }
                let is_sel = *select;
                let title = if is_sel {
                    "Selecionar por tipo / padrão (+)"
                } else {
                    "Desmarcar por tipo / padrão (−)"
                };

                // Tipos (extensões) encontrados no painel ativo
                let panel_ref = &self.panels[self.active];
                let mut ext_counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
                let mut no_ext_count = 0usize;
                let mut dir_count = 0usize;
                let mut match_count = 0usize;
                let filter_marked_only = !is_sel && !panel_ref.marked.is_empty();
                for e in &panel_ref.entries {
                    if e.is_parent {
                        continue;
                    }
                    let is_marked = panel_ref.marked.contains(&e.name);
                    if e.is_dir {
                        if !filter_marked_only || is_marked {
                            dir_count += 1;
                        }
                    } else if !filter_marked_only || is_marked {
                        match std::path::Path::new(&e.name)
                            .extension()
                            .and_then(|x| x.to_str())
                            .map(|x| x.to_lowercase())
                            .filter(|x| !x.is_empty())
                        {
                            Some(ext) => *ext_counts.entry(ext).or_insert(0) += 1,
                            None => no_ext_count += 1,
                        }
                    }
                    if (!e.is_dir || *dirs) && fsutil::glob_match(pattern, &e.name, false) {
                        if is_sel || is_marked {
                            match_count += 1;
                        }
                    }
                }
                let mut exts: Vec<(String, usize)> = ext_counts.into_iter().collect();
                exts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                exts.truncate(16);

                self.show(ctx, "pattern", false, 520.0, |ui| {
                    Self::title(ui, title);

                    ui.label("Categorias rápidas:");
                    ui.horizontal_wrapped(|ui| {
                        let presets: [(&str, &str); 6] = [
                            ("Tudo (*)", "*"),
                            ("Imagens", "*.png;*.jpg;*.jpeg;*.gif;*.webp;*.svg;*.bmp;*.heic;*.ico"),
                            ("Documentos", "*.pdf;*.doc;*.docx;*.xls;*.xlsx;*.ppt;*.pptx;*.txt;*.md;*.rtf;*.csv"),
                            ("Compactados", "*.zip;*.jar;*.tar;*.gz;*.gzip;*.tgz;*.7z;*.rar;*.bz2;*.tbz;*.tbz2;*.xz;*.txz;*.dmg;*.pkg"),
                            ("Áudio / Vídeo", "*.mp3;*.wav;*.m4a;*.flac;*.ogg;*.mp4;*.mov;*.mkv;*.avi;*.webm"),
                            ("Código", "*.rs;*.swift;*.py;*.js;*.ts;*.tsx;*.go;*.c;*.cpp;*.h;*.java;*.json;*.toml;*.yaml;*.yml;*.html;*.css;*.sh"),
                        ];
                        for (lbl, pat) in presets {
                            let active_preset = pattern.trim() == pat;
                            if ui.selectable_label(active_preset, lbl).clicked() {
                                *pattern = pat.to_string();
                            }
                        }
                    });

                    if !exts.is_empty() || no_ext_count > 0 {
                        ui.add_space(4.0);
                        ui.label(if filter_marked_only {
                            "Tipos marcados nesta pasta (clique para alternar):"
                        } else {
                            "Tipos nesta pasta (clique para alternar):"
                        });
                        ui.horizontal_wrapped(|ui| {
                            for (ext, cnt) in &exts {
                                let tok = format!("*.{ext}");
                                let parts: Vec<String> = pattern
                                    .split([';', ','])
                                    .map(|s| s.trim().to_string())
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                let has_tok = parts.iter().any(|p| p.eq_ignore_ascii_case(&tok));
                                if ui.selectable_label(has_tok, format!(".{ext} ({cnt})")).clicked() {
                                    let mut next: Vec<String> = parts
                                        .into_iter()
                                        .filter(|p| p != "*" && !p.eq_ignore_ascii_case(&tok))
                                        .collect();
                                    if !has_tok {
                                        next.push(tok);
                                    }
                                    *pattern = if next.is_empty() { "*".into() } else { next.join(";") };
                                }
                            }
                            if no_ext_count > 0 {
                                if ui.button(format!("Sem extensão ({no_ext_count})")).clicked() {
                                    *pattern = "*".into();
                                }
                            }
                        });
                    }

                    ui.add_space(6.0);
                    ui.label("Padrão (ex.: *.txt;*.pdf):");
                    let r = ui.add(egui::TextEdit::singleline(pattern).desired_width(f32::INFINITY));
                    if first {
                        r.request_focus();
                        let mut st = egui::text_edit::TextEditState::load(ui.ctx(), r.id).unwrap_or_default();
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(pattern.chars().count()),
                        )));
                        st.store(ui.ctx(), r.id);
                    }
                    let dir_label = if dir_count > 0 {
                        format!("Incluir pastas ({dir_count})")
                    } else {
                        "Incluir pastas".to_string()
                    };
                    ui.checkbox(dirs, dir_label);
                    ui.label(
                        RichText::new(if is_sel {
                            format!("Itens correspondentes para selecionar: {match_count}")
                        } else {
                            format!("Itens marcados que serão desmarcados: {match_count}")
                        })
                        .small(),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(130.0);
                        let confirm_lbl = if is_sel { "Selecionar" } else { "Desmarcar" };
                        if ui.button(b(confirm_lbl)).clicked() || enter {
                            answer = Some(true);
                        }
                        if ui.button(b("Cancelar")).clicked() {
                            answer = Some(false);
                        }
                    });
                });
                match answer {
                    Some(true) => {
                        let (p, s, d) = (pattern.clone(), *select, *dirs);
                        self.act().mark_pattern(&p, s, d);
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::Filter { side, pattern } => {
                let r = self.input_dialog(ctx, "filter", "Filtro", "Mostrar só arquivos que casam (vazio = todos):", pattern, first, enter, esc);
                match r {
                    Some(true) => {
                        let s = *side;
                        self.panels[s].filter = pattern.trim().to_string();
                        self.panels[s].reload();
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::Sort { side, sort, reverse } => {
                let mut answer = None;
                if esc {
                    answer = Some(false);
                }
                self.show(ctx, "sort", false, 360.0, |ui| {
                    Self::title(ui, "Ordenação");
                    for s in SortBy::ALL {
                        ui.radio_value(sort, s, s.label());
                    }
                    ui.separator();
                    ui.checkbox(reverse, "Ordem inversa");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(60.0);
                        if ui.button(b("OK")).clicked() || enter {
                            answer = Some(true);
                        }
                        if ui.button(b("Cancelar")).clicked() {
                            answer = Some(false);
                        }
                    });
                });
                match answer {
                    Some(true) => {
                        let p = &mut self.panels[*side];
                        p.sort = *sort;
                        p.reverse = *reverse;
                        p.resort();
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::Hotlist { sel } => self.draw_hotlist(ctx, sel, enter, esc),
            Modal::DirHistory { sel } => {
                let hist: Vec<String> = self.panels[self.active].history.iter().map(|p| fsutil::tilde(p)).collect();
                let r = self.list_dialog(ctx, "dirhist", "Histórico de pastas", &hist, sel, enter, esc);
                match r {
                    Some(Some(i)) => {
                        let p = self.panels[self.active].history[i].clone();
                        let panel = self.act();
                        let hist = panel.history.clone();
                        panel.chdir(p);
                        panel.history = hist;
                        panel.hist_pos = i;
                        false
                    }
                    Some(None) => false,
                    None => true,
                }
            }
            Modal::CmdHistory { sel } => {
                let hist = self.cfg.cmd_history.clone();
                let r = self.list_dialog(ctx, "cmdhist", "Histórico de comandos", &hist, sel, enter, esc);
                match r {
                    Some(Some(i)) => {
                        self.cmdline = hist[i].clone();
                        false
                    }
                    Some(None) => false,
                    None => true,
                }
            }
            Modal::Find(fd) => self.draw_find(ctx, fd, first, enter, esc),
            Modal::Chmod { items, mode, readonly } => {
                let mut answer = None;
                if esc {
                    answer = Some(false);
                }
                let n = items.len();
                let name = items.first().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                self.show(ctx, "chmod", false, 440.0, |ui| {
                    Self::title(ui, "Permissões");
                    if n == 1 {
                        ui.label(format!("Arquivo: {name}"));
                    } else {
                        ui.label(format!("{n} itens selecionados"));
                    }
                    ui.add_space(6.0);
                    if cfg!(unix) {
                        egui::Grid::new("chmod_grid").num_columns(4).spacing([18.0, 6.0]).show(ui, |ui| {
                            ui.label("");
                            ui.label("Ler");
                            ui.label("Escrever");
                            ui.label("Executar");
                            ui.end_row();
                            for (who, shift) in [("Dono", 6), ("Grupo", 3), ("Outros", 0)] {
                                ui.label(who);
                                for bit in [4u32, 2, 1] {
                                    let mask = bit << shift;
                                    let mut on = *mode & mask != 0;
                                    if ui.checkbox(&mut on, "").changed() {
                                        if on {
                                            *mode |= mask;
                                        } else {
                                            *mode &= !mask;
                                        }
                                    }
                                }
                                ui.end_row();
                            }
                        });
                        ui.label(format!("Octal: {:04o}", *mode & 0o7777));
                    } else {
                        ui.checkbox(readonly, "Somente leitura");
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(110.0);
                        if ui.button(b("Aplicar")).clicked() || enter {
                            answer = Some(true);
                        }
                        if ui.button(b("Cancelar")).clicked() {
                            answer = Some(false);
                        }
                    });
                });
                match answer {
                    Some(true) => {
                        if let Some(sess) = self.panels[self.active].ssh.clone() {
                            if let Err(e) = sess.chmod_many(items, *mode) {
                                self.message("Permissões SSH", e, true);
                            } else {
                                self.reload_both();
                            }
                            return false;
                        }
                        let mut errs = vec![];
                        for p in items.iter() {
                            if let Err(e) = set_mode(p, *mode, *readonly) {
                                errs.push(format!("{}: {}", p.display(), e));
                            }
                        }
                        self.reload_both();
                        if !errs.is_empty() {
                            self.message("Permissões", errs.join("\n"), true);
                        }
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::Symlink { target, link } => {
                let mut answer = None;
                if esc {
                    answer = Some(false);
                }
                self.show(ctx, "symlink", false, 620.0, |ui| {
                    Self::title(ui, "Link simbólico");
                    ui.label("Apontar para (destino existente):");
                    ui.add(egui::TextEdit::singleline(target).desired_width(f32::INFINITY));
                    ui.label("Criar o link em:");
                    let r = ui.add(egui::TextEdit::singleline(link).desired_width(f32::INFINITY));
                    if first {
                        r.request_focus();
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(200.0);
                        if ui.button(b("Criar")).clicked() || enter {
                            answer = Some(true);
                        }
                        if ui.button(b("Cancelar")).clicked() {
                            answer = Some(false);
                        }
                    });
                });
                match answer {
                    Some(true) => {
                        let t = PathBuf::from(target.trim());
                        let l = crate::app::expand_tilde(link.trim());
                        if let Err(e) = make_symlink(&t, &l) {
                            self.message("Erro", format!("Não foi possível criar o link:\n{e}"), true);
                        }
                        self.reload_both();
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::UserMenu { sel, editing } => self.draw_user_menu(ctx, sel, editing, enter, esc),
            Modal::ArchiveLoad { rx, cancel } => {
                match rx.try_recv() {
                    Ok(result) => { self.finish_archive_load(result); return false; }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.message("Arquivo compactado", "Leitura interrompida", true);
                        return false;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                }
                let stop = self.show(ctx, "archive_load", false, 340., |ui| {
                    ui.horizontal(|ui| { ui.spinner(); ui.label("Lendo arquivo compactado…"); });
                    ui.button(b("Cancelar")).clicked()
                });
                if esc || stop { cancel.store(true, std::sync::atomic::Ordering::Relaxed); }
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
                !esc && !stop
            }
            Modal::Compress { items, name, dest, format } => {
                let title = format!("Compactar {}", describe(items));
                let origin = origin_label(items, None);
                let other = &self.panels[self.other()];
                let shortcuts = [
                    items.first().and_then(|p| p.parent()).map(|p| p.to_string_lossy().to_string()),
                    (!other.is_remote() && other.archive.is_none()).then(|| other.path.to_string_lossy().to_string()),
                ];
                let focus_dest = alt_key(ctx, Key::D);
                let mut bg = self.start_bg ^ alt_key(ctx, Key::B);
                let picked = panel_shortcut(ctx);
                let mut answer = esc.then_some(false);
                self.show(ctx, "compress", false, 640.0, |ui| {
                    Self::title(ui, &title);
                    ui.label(RichText::new(origin).small());
                    ui.add_space(6.0);
                    ui.label("Nome do arquivo:");
                    let r = ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY));
                    if first {
                        r.request_focus();
                        let end = egui::text::CCursor::new(jobs::archive_stem(name).chars().count());
                        let mut st = egui::text_edit::TextEditState::load(ui.ctx(), r.id).unwrap_or_default();
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), end)));
                        st.store(ui.ctx(), r.id);
                    }
                    let mut busy = false;
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Formato:");
                        let before = *format;
                        for f in jobs::ArchiveFormat::WRITABLE {
                            let gzip = f == jobs::ArchiveFormat::Gzip;
                            let label = if gzip { "GZIP".into() } else { f.ext()[1..].to_ascii_uppercase() };
                            let enabled = !gzip || (items.len() == 1 && items[0].is_file());
                            ui.add_enabled_ui(enabled, |ui| {
                                busy |= ui.selectable_value(format, f, label).has_focus();
                            }).response.on_disabled_hover_text("GZIP aceita só um arquivo. Para pastas, use TAR.GZ.");
                        }
                        if *format != before {
                            let stem = jobs::archive_stem(name);
                            *name = format!("{stem}{}", format.ext());
                        }
                    });
                    ui.label("Salvar na pasta:");
                    let r = ui.add(egui::TextEdit::singleline(dest).desired_width(f32::INFINITY));
                    if focus_dest {
                        r.request_focus();
                    }
                    shortcut_buttons(ui, &shortcuts, picked, dest);
                    ui.add_space(6.0);
                    busy |= ui.checkbox(&mut bg, "Iniciar em segundo plano (Alt+B)").has_focus();
                    self.footer(ui, "Compactar", "Alt+D destino · Alt+1 este painel · Alt+2 outro painel", enter && !busy, &mut answer);
                });
                self.start_bg = bg;
                match answer {
                    Some(true) => {
                        let mut nm = name.trim().to_string();
                        if nm.is_empty() {
                            return false;
                        }
                        if !nm.to_lowercase().ends_with(format.ext()) && jobs::archive_kind(&nm) != Some(*format) {
                            nm.push_str(format.ext());
                        }
                        let dir = crate::app::expand_tilde(dest.trim());
                        let mut archive = dir.join(&nm);
                        let mut k = 2;
                        while archive.exists() {
                            archive = dir.join(format!("{} {k}{}", jobs::archive_stem(&nm), format.ext()));
                            k += 1;
                        }
                        let items = std::mem::take(items);
                        let f = *format;
                        self.start_compress(ctx, items, archive, f);
                        self.job_bg |= bg && self.job.is_some();
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::Extract { archive, dest, mode } => {
                let mut answer = None;
                if esc {
                    answer = Some(false);
                }
                let name = archive.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                let here = archive.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                let other = &self.panels[self.other()];
                let stem = jobs::archive_stem(&name);
                self.show(ctx, "extract", false, 600.0, |ui| {
                    Self::title(ui, "Extrair");
                    ui.label(format!("Extrair \"{name}\" para a pasta:"));
                    let r = ui.add(egui::TextEdit::singleline(dest).desired_width(f32::INFINITY));
                    if first {
                        r.request_focus();
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button(format!("Nova pasta \"{stem}\"")).clicked() {
                            *dest = here.join(&stem).to_string_lossy().to_string();
                        }
                        if ui.small_button("Aqui mesmo").clicked() {
                            *dest = here.to_string_lossy().to_string();
                        }
                        if !other.is_remote() && other.archive.is_none() && ui.small_button("Pasta do outro painel").clicked() {
                            *dest = other.path.to_string_lossy().to_string();
                        }
                    });
                    ui.label("Se o arquivo já existir:");
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(mode, Overwrite::Ask, "Perguntar");
                        ui.radio_value(mode, Overwrite::All, "Substituir");
                        ui.radio_value(mode, Overwrite::Skip, "Pular");
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(200.0);
                        if ui.button(b("Extrair")).clicked() || enter {
                            answer = Some(true);
                        }
                        if ui.button(b("Cancelar")).clicked() {
                            answer = Some(false);
                        }
                    });
                });
                match answer {
                    Some(true) => {
                        let d = crate::app::expand_tilde(dest.trim());
                        let d = if d.is_absolute() { d } else { here.join(d) };
                        let a = archive.clone();
                        let m = *mode;
                        self.start_extract(ctx, a, d, m);
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Modal::SshConnect(dlg) => self.draw_ssh_connect(ctx, dlg, first, enter, esc),
            Modal::Config => {
                let mut close = esc;
                let mut theme = self.cfg.theme;
                let mut font = self.cfg.font_size;
                let mut save = false;
                let mut cfg = self.cfg.clone();
                self.show(ctx, "config", false, 560.0, |ui| {
                    Self::title(ui, "Configuração");
                    ui.columns(2, |cols| {
                        let ui = &mut cols[0];
                        ui.label(RichText::new("Confirmações").strong());
                        ui.checkbox(&mut cfg.confirm_delete, "Confirmar ao apagar");
                        ui.checkbox(&mut cfg.confirm_overwrite, "Perguntar ao substituir");
                        ui.checkbox(&mut cfg.confirm_exit, "Confirmar ao sair");
                        ui.add_space(6.0);
                        ui.label(RichText::new("Arquivos").strong());
                        ui.checkbox(&mut cfg.use_trash, "Apagar = enviar para Lixeira");
                        ui.checkbox(&mut cfg.show_hidden, "Mostrar arquivos ocultos");
                        ui.checkbox(&mut cfg.external_editor, "Usar editor externo (F4)");
                        ui.checkbox(&mut cfg.external_viewer, "Usar visualizador externo (F3)");
                        let ui = &mut cols[1];
                        ui.label(RichText::new("Aparência").strong());
                        for k in [ThemeKind::Native, ThemeKind::Modern, ThemeKind::ModernDark, ThemeKind::Classic, ThemeKind::Dark, ThemeKind::Light] {
                            ui.radio_value(&mut theme, k, k.label());
                        }
                        ui.add(egui::Slider::new(&mut font, 10.0..=22.0).step_by(1.0).text("fonte"));
                        ui.add_space(6.0);
                        ui.label(RichText::new("Comportamento").strong());
                        ui.checkbox(&mut cfg.lynx_motion, "Setas ←/→ navegam pastas");
                        ui.checkbox(&mut cfg.show_hints, "Mostrar dicas");
                        ui.checkbox(&mut cfg.check_updates, "Verificar atualizações ao iniciar");
                        ui.checkbox(&mut cfg.save_on_exit, "Salvar ao sair");
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(150.0);
                        if ui.button(b("Salvar")).clicked() {
                            save = true;
                            close = true;
                        }
                        if ui.button(b("Fechar")).clicked() || enter {
                            close = true;
                        }
                    });
                });
                let hidden_changed = cfg.show_hidden != self.cfg.show_hidden;
                cfg.theme = self.cfg.theme;
                cfg.font_size = self.cfg.font_size;
                self.cfg = cfg;
                if hidden_changed {
                    for p in self.panels.iter_mut() {
                        p.show_hidden = self.cfg.show_hidden;
                        p.reload();
                    }
                }
                if theme != self.cfg.theme {
                    self.set_theme(ctx, theme);
                }
                if (font - self.cfg.font_size).abs() > 0.1 {
                    self.cfg.font_size = font;
                    self.apply_font_size(ctx);
                }
                if save {
                    self.store_panel_config();
                    if let Err(e) = self.cfg.save() {
                        self.message("Erro", format!("Não foi possível salvar: {e}"), true);
                    } else {
                        self.flash(ctx, "Configuração salva");
                    }
                }
                !close
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn input_dialog(&self, ctx: &egui::Context, id: &str, title: &str, label: &str, value: &mut String, first: bool, enter: bool, esc: bool) -> Option<bool> {
        let mut answer = None;
        if esc {
            answer = Some(false);
        }
        self.show(ctx, id, false, 520.0, |ui| {
            Self::title(ui, title);
            ui.label(label);
            let r = ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY));
            if first {
                r.request_focus();
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(150.0);
                if ui.button(b("OK")).clicked() || enter {
                    answer = Some(true);
                }
                if ui.button(b("Cancelar")).clicked() {
                    answer = Some(false);
                }
            });
        });
        answer
    }

    /// Lista simples com seleção. Some(Some(i)) = escolhido, Some(None) = cancelado.
    #[allow(clippy::too_many_arguments)]
    fn list_dialog(&self, ctx: &egui::Context, id: &str, title: &str, items: &[String], sel: &mut usize, enter: bool, esc: bool) -> Option<Option<usize>> {
        let mut answer = None;
        if esc {
            answer = Some(None);
        }
        let n = items.len();
        ctx.input(|i| {
            if i.key_pressed(Key::ArrowDown) && n > 0 {
                *sel = (*sel + 1).min(n - 1);
            }
            if i.key_pressed(Key::ArrowUp) {
                *sel = sel.saturating_sub(1);
            }
        });
        if enter && n > 0 {
            answer = Some(Some((*sel).min(n - 1)));
        }
        self.show(ctx, id, false, 600.0, |ui| {
            Self::title(ui, title);
            if items.is_empty() {
                ui.label("(vazio)");
            }
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (i, it) in items.iter().enumerate() {
                    let r = ui.add_sized([ui.available_width(), 18.0], egui::Button::selectable(*sel == i, it.as_str()));
                    if *sel == i {
                        r.scroll_to_me(None);
                    }
                    if r.clicked() {
                        *sel = i;
                    }
                    if r.double_clicked() {
                        answer = Some(Some(i));
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(b("Ir")).clicked() && n > 0 {
                    answer = Some(Some((*sel).min(n - 1)));
                }
                if ui.button(b("Cancelar")).clicked() {
                    answer = Some(None);
                }
            });
        });
        answer
    }

    fn draw_hotlist(&mut self, ctx: &egui::Context, sel: &mut usize, enter: bool, esc: bool) -> bool {
        let mut close = esc;
        let mut go = None;
        let mut add = false;
        let mut remove = None;
        let n = self.cfg.hotlist.len();
        ctx.input(|i| {
            if i.key_pressed(Key::ArrowDown) && n > 0 {
                *sel = (*sel + 1).min(n - 1);
            }
            if i.key_pressed(Key::ArrowUp) {
                *sel = sel.saturating_sub(1);
            }
            if i.key_pressed(Key::Insert) {
                add = true;
            }
            if i.key_pressed(Key::Delete) && n > 0 {
                remove = Some(*sel);
            }
        });
        if enter && n > 0 {
            go = Some((*sel).min(n - 1));
        }
        let list: Vec<String> = self.cfg.hotlist.iter().map(|p| fsutil::tilde(p)).collect();
        self.show(ctx, "hotlist", false, 600.0, |ui| {
            Self::title(ui, "Pastas favoritas");
            egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                for (i, it) in list.iter().enumerate() {
                    let r = ui.add_sized([ui.available_width(), 18.0], egui::Button::selectable(*sel == i, it.as_str()));
                    if r.clicked() {
                        *sel = i;
                    }
                    if r.double_clicked() {
                        go = Some(i);
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(b("Ir")).clicked() && n > 0 {
                    go = Some((*sel).min(n - 1));
                }
                if ui.button(b("Adicionar atual")).clicked() {
                    add = true;
                }
                if ui.button(b("Remover")).clicked() && n > 0 {
                    remove = Some(*sel);
                }
                if ui.button(b("Fechar")).clicked() {
                    close = true;
                }
            });
            ui.label(RichText::new("Insert adiciona, Delete remove, Enter abre.").small());
        });
        if add {
            let p = self.panels[self.active].real_dir();
            if !self.cfg.hotlist.contains(&p) {
                self.cfg.hotlist.push(p);
            }
        }
        if let Some(i) = remove {
            if i < self.cfg.hotlist.len() {
                self.cfg.hotlist.remove(i);
                *sel = (*sel).min(self.cfg.hotlist.len().saturating_sub(1));
            }
        }
        if let Some(i) = go {
            let p = self.cfg.hotlist[i].clone();
            if !self.act().chdir(p) {
                let e = self.panels[self.active].error.take().unwrap_or_default();
                self.message("Favoritos", e, true);
            }
            return false;
        }
        !close
    }

    fn draw_find(&mut self, ctx: &egui::Context, fd: &mut FindDialog, first: bool, enter: bool, esc: bool) -> bool {
        let mut close = esc;
        let mut start = false;
        let mut stop = false;
        let mut goto: Option<PathBuf> = None;
        let mut view: Option<PathBuf> = None;
        let mut edit: Option<PathBuf> = None;
        let mut panelize = false;
        let (results, scanned, current, finished) = match &fd.job {
            Some(j) => {
                let s = j.state.lock().unwrap();
                (s.results.clone(), s.scanned, s.current_dir.clone(), s.finished)
            }
            None => (vec![], 0, String::new(), true),
        };
        let running = fd.job.is_some() && !finished;
        if enter && !running && fd.job.is_none() {
            start = true;
        } else if enter {
            if let Some(i) = fd.sel {
                if let Some(p) = results.get(i) {
                    goto = Some(p.clone());
                }
            }
        }
        let n = results.len();
        if n > 0 {
            ctx.input(|i| {
                if i.key_pressed(Key::ArrowDown) {
                    fd.sel = Some(fd.sel.map(|s| (s + 1).min(n - 1)).unwrap_or(0));
                }
                if i.key_pressed(Key::ArrowUp) {
                    fd.sel = Some(fd.sel.map(|s| s.saturating_sub(1)).unwrap_or(0));
                }
            });
        }
        let start_dir = PathBuf::from(&fd.start);
        self.show(ctx, "find", false, 720.0, |ui| {
            Self::title(ui, "Buscar arquivo");
            egui::Grid::new("find_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Começar em:");
                ui.add(egui::TextEdit::singleline(&mut fd.start).desired_width(520.0));
                ui.end_row();
                ui.label("Nome do arquivo:");
                let r = ui.add(egui::TextEdit::singleline(&mut fd.pattern).desired_width(520.0));
                if first {
                    r.request_focus();
                }
                ui.end_row();
                ui.label("Contendo o texto:");
                ui.add(egui::TextEdit::singleline(&mut fd.content).desired_width(520.0).hint_text("(opcional)"));
                ui.end_row();
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut fd.case, "Diferenciar maiúsculas");
                ui.checkbox(&mut fd.hidden, "Incluir ocultos");
            });
            ui.separator();
            let status = if running {
                format!("Buscando... {} itens verificados — {}", scanned, ellipsize_left(&current, 50))
            } else if fd.job.is_some() {
                format!("Concluído: {} encontrados em {} itens verificados", n, scanned)
            } else {
                "Pronto para buscar.".to_string()
            };
            ui.label(status);
            let row_h = 18.0;
            egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show_rows(ui, row_h, n, |ui, range| {
                for i in range {
                    let p = &results[i];
                    let rel = p.strip_prefix(&start_dir).map(|r| r.display().to_string()).unwrap_or_else(|_| p.display().to_string());
                    let r = ui.add_sized([ui.available_width(), row_h], egui::Button::selectable(fd.sel == Some(i), rel));
                    if r.clicked() {
                        fd.sel = Some(i);
                    }
                    if r.double_clicked() {
                        goto = Some(p.clone());
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if running {
                    if ui.button(b("Parar")).clicked() {
                        stop = true;
                    }
                } else if ui.button(b("Buscar")).clicked() {
                    start = true;
                }
                let has_sel = fd.sel.and_then(|i| results.get(i)).cloned();
                if ui.add_enabled(has_sel.is_some(), egui::Button::new(b("Ir para"))).clicked() {
                    goto = has_sel.clone();
                }
                if ui.add_enabled(has_sel.is_some(), egui::Button::new(b("Ver"))).clicked() {
                    view = has_sel.clone();
                }
                if ui.add_enabled(has_sel.is_some(), egui::Button::new(b("Editar"))).clicked() {
                    edit = has_sel.clone();
                }
                if ui.add_enabled(n > 0, egui::Button::new(b("Marcar no painel"))).on_hover_text("Marca, no painel ativo, os resultados que estão na pasta atual").clicked() {
                    panelize = true;
                }
                if ui.button(b("Fechar")).clicked() {
                    close = true;
                }
            });
        });
        if stop {
            if let Some(j) = &fd.job {
                j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        if start {
            if let Some(j) = &fd.job {
                j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            let sd = crate::app::expand_tilde(fd.start.trim());
            let pat = if fd.pattern.trim().is_empty() { "*".to_string() } else { fd.pattern.trim().to_string() };
            fd.sel = None;
            let archive = self.panels[self.active].archive.clone().filter(|a| sd.starts_with(&a.file));
            fd.job = match archive {
                Some(_) if !fd.content.is_empty() => {
                    self.message("Buscar arquivo", "Dentro de arquivos compactados a busca é só por nome.", true);
                    return false;
                }
                Some(a) => Some(a.find(&sd, &pat, fd.case, fd.hidden)),
                None => Some(jobs::start_find(sd, pat, fd.content.clone(), fd.case, fd.hidden, ctx.clone())),
            };
        }
        if running {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let cancel_job = |fd: &mut FindDialog| {
            if let Some(j) = &fd.job {
                j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        };
        if let Some(p) = goto {
            cancel_job(fd);
            if let Some(parent) = p.parent() {
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if self.act().chdir(parent.to_path_buf()) {
                    self.act().select_name(&name);
                }
            }
            return false;
        }
        if let Some(p) = view {
            if crate::archive::is_inside(&p) {
                cancel_job(fd);
                self.view_archived(&p);
                // o diálogo fecha; uma mensagem de erro aberta por view_archived permanece
                return false;
            }
            match crate::viewer::Viewer::open(p) {
                Ok(v) => {
                    cancel_job(fd);
                    self.screen = crate::app::Screen::Viewer(Box::new(v));
                    return false;
                }
                Err(e) => {
                    self.message("Erro", e, true);
                    return false;
                }
            }
        }
        if let Some(p) = edit {
            cancel_job(fd);
            self.edit_path(p);
            return false;
        }
        if panelize {
            let dir = self.panels[self.active].path.clone();
            let names: Vec<String> = results
                .iter()
                .filter(|p| p.parent() == Some(dir.as_path()))
                .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
                .collect();
            let panel = self.act();
            panel.marked.clear();
            for nm in names {
                panel.marked.insert(nm);
            }
        }
        if close {
            cancel_job(fd);
        }
        !close
    }

    fn draw_user_menu(&mut self, ctx: &egui::Context, sel: &mut usize, editing: &mut Option<(Option<usize>, UserMenuItem)>, enter: bool, esc: bool) -> bool {
        let mut close = false;
        let mut run: Option<usize> = None;
        if let Some((idx, item)) = editing {
            let mut answer = None;
            if esc {
                answer = Some(false);
            }
            let idx = *idx;
            self.show(ctx, "usermenu_edit", false, 620.0, |ui| {
                Self::title(ui, if idx.is_some() { "Editar item do menu" } else { "Novo item do menu" });
                egui::Grid::new("um_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Tecla:");
                    ui.add(egui::TextEdit::singleline(&mut item.key).desired_width(40.0).char_limit(1));
                    ui.end_row();
                    ui.label("Nome:");
                    ui.add(egui::TextEdit::singleline(&mut item.name).desired_width(460.0));
                    ui.end_row();
                    ui.label("Comando:");
                    ui.add(egui::TextEdit::singleline(&mut item.command).desired_width(460.0));
                    ui.end_row();
                });
                ui.label(RichText::new("Macros: %f arquivo, %p caminho, %d pasta, %D outra pasta, %s selecionados").small());
                ui.horizontal(|ui| {
                    ui.add_space(180.0);
                    if ui.button(b("Salvar")).clicked() || enter {
                        answer = Some(true);
                    }
                    if ui.button(b("Cancelar")).clicked() {
                        answer = Some(false);
                    }
                });
            });
            match answer {
                Some(true) => {
                    let it = item.clone();
                    match idx {
                        Some(i) if i < self.cfg.user_menu.len() => self.cfg.user_menu[i] = it,
                        _ => self.cfg.user_menu.push(it),
                    }
                    *editing = None;
                }
                Some(false) => *editing = None,
                None => {}
            }
            return true;
        }
        if esc {
            return false;
        }
        let items = self.cfg.user_menu.clone();
        let n = items.len();
        // atalhos por letra
        let typed: Vec<String> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None })
                .collect()
        });
        for t in typed {
            if let Some(i) = items.iter().position(|it| !it.key.is_empty() && it.key.eq_ignore_ascii_case(&t)) {
                run = Some(i);
            }
        }
        ctx.input(|i| {
            if i.key_pressed(Key::ArrowDown) && n > 0 {
                *sel = (*sel + 1).min(n - 1);
            }
            if i.key_pressed(Key::ArrowUp) {
                *sel = sel.saturating_sub(1);
            }
        });
        if enter && n > 0 {
            run = Some((*sel).min(n - 1));
        }
        let mut edit = None;
        let mut add = false;
        let mut remove = None;
        let mut reset = false;
        self.show(ctx, "usermenu", false, 640.0, |ui| {
            Self::title(ui, "Menu do usuário");
            egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                for (i, it) in items.iter().enumerate() {
                    let text = format!("{:<2} {}", it.key, it.name);
                    let r = ui.add_sized([ui.available_width(), 18.0], egui::Button::selectable(*sel == i, text)).on_hover_text(&it.command);
                    if r.clicked() {
                        *sel = i;
                    }
                    if r.double_clicked() {
                        run = Some(i);
                    }
                }
            });
            if let Some(it) = items.get(*sel) {
                ui.label(RichText::new(format!("$ {}", it.command)).small());
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(b("Executar")).clicked() && n > 0 {
                    run = Some((*sel).min(n - 1));
                }
                if ui.button(b("Editar")).clicked() && n > 0 {
                    edit = Some(*sel);
                }
                if ui.button(b("Novo")).clicked() {
                    add = true;
                }
                if ui.button(b("Remover")).clicked() && n > 0 {
                    remove = Some(*sel);
                }
                if ui.button(b("Padrão")).on_hover_text("Restaurar os itens originais").clicked() {
                    reset = true;
                }
                if ui.button(b("Fechar")).clicked() {
                    close = true;
                }
            });
        });
        if let Some(i) = edit {
            *editing = Some((Some(i), items[i].clone()));
        }
        if add {
            *editing = Some((None, UserMenuItem { key: String::new(), name: "Novo comando".into(), command: String::new() }));
        }
        if let Some(i) = remove {
            if i < self.cfg.user_menu.len() {
                self.cfg.user_menu.remove(i);
                *sel = (*sel).min(self.cfg.user_menu.len().saturating_sub(1));
            }
        }
        if reset {
            self.cfg.user_menu = default_user_menu();
        }
        if let Some(i) = run {
            match items[i].command.as_str() {
                ":extrair" => self.run_action(ctx, Action::Extract),
                ":zip" | ":tar.gz" => {
                    self.run_action(ctx, Action::Compress);
                    if items[i].command == ":tar.gz" && let Modal::Compress { name, format, .. } = &mut self.modal {
                        *format = jobs::ArchiveFormat::TarGz;
                        *name = format!("{}{}", jobs::archive_stem(name), format.ext());
                    }
                }
                command => self.run_command(ctx, self.expand_macros(command)),
            }
            return false;
        }
        !close
    }

    /// Botões comuns dos diálogos de operação: o verbo e "Cancelar".
    fn footer(&self, ui: &mut egui::Ui, verb: &str, hint: &str, enter: bool, answer: &mut Option<bool>) {
        ui.add_space(10.0);
        let mut cancel_focused = false;
        ui.horizontal(|ui| {
            let go = egui::Button::new(RichText::new(b(verb)).strong().color(self.theme.cursor_fg)).fill(self.theme.cursor_bg);
            let go = ui.add(go).clicked();
            let cancel = ui.button(b("Cancelar"));
            cancel_focused = cancel.has_focus();
            if cancel.clicked() {
                *answer = Some(false);
            } else if answer.is_none() && (go || (enter && !cancel_focused)) {
                *answer = Some(true);
            }
        });
        ui.label(RichText::new(format!("Enter confirma · Esc cancela · {hint}")).small());
    }

    fn draw_job(&mut self, ctx: &egui::Context) {
        if self.confirm_cancel {
            self.draw_confirm_cancel(ctx);
        } else if !self.draw_conflict(ctx) {
            self.draw_progress(ctx);
        }
    }

    fn cancel_job(&mut self) {
        self.confirm_cancel = false;
        let Some(job) = &self.job else { return };
        job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        job.pause.store(false, std::sync::atomic::Ordering::Relaxed);
        // libera a tarefa que espera a resposta de um conflito
        if let Some(c) = job.progress.lock().unwrap().conflict.take() {
            let _ = c.reply.send(ConflictAnswer::Cancel);
        }
    }

    fn draw_confirm_cancel(&mut self, ctx: &egui::Context) {
        let mut answer = ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false);
        self.show(ctx, "cancel_job", false, 420.0, |ui| {
            Self::title(ui, "Cancelar a operação?");
            ui.label("O que já foi processado não será desfeito.");
            if self.job.as_ref().is_some_and(|j| j.control == Control::Items) {
                ui.label("Arquivos incompletos podem permanecer no destino.");
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let keep = ui.button(b("Continuar operação"));
                if ui.memory(|m| m.focused()).is_none() {
                    keep.request_focus();
                }
                if keep.clicked() {
                    answer = Some(false);
                }
                if ui.button(b("Cancelar operação")).clicked() {
                    answer = Some(true);
                }
            });
        });
        match answer {
            Some(true) => self.cancel_job(),
            Some(false) => {
                self.confirm_cancel = false;
                self.conflict_focus = None;
            }
            None => {}
        }
    }

    /// Pergunta de sobrescrita, se houver. Retorna true se desenhou.
    fn draw_conflict(&mut self, ctx: &egui::Context) -> bool {
        let Some(job) = &self.job else { return false };
        let info = job.progress.lock().unwrap().conflict.as_ref().map(|c| {
            (c.src.clone(), c.dst.clone(), [c.src_size, c.dst_size], [c.src_time.clone(), c.dst_time.clone()])
        });
        let Some((src, dst, sizes, times)) = info else { return false };
        let focus = self.conflict_focus.as_ref() != Some(&dst);
        let mut reply = None;
        let mut ask_cancel = ctx.input(|i| i.key_pressed(Key::Escape));
        self.show(ctx, "conflict", false, 640.0, |ui| {
            Self::title(ui, "O arquivo já existe");
            egui::Grid::new("conflict_grid").num_columns(3).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
                ui.label("");
                ui.label(RichText::new("Origem (novo)").strong());
                ui.label(RichText::new("Destino (atual)").strong());
                ui.end_row();
                ui.label("Nome");
                for p in [&src, &dst] {
                    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    ui.label(ellipsize_left(&name, 28)).on_hover_text(name);
                }
                ui.end_row();
                ui.label("Pasta");
                for p in [&src, &dst] {
                    let dir = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
                    ui.label(ellipsize_left(&dir, 28)).on_hover_text(dir);
                }
                ui.end_row();
                ui.label("Tamanho");
                for n in sizes {
                    ui.label(format!("{} bytes", fsutil::pretty_bytes(n)));
                }
                ui.end_row();
                ui.label("Modificado");
                for t in &times {
                    ui.label(t);
                }
                ui.end_row();
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let skip = ui.button(b("Pular"));
                if focus {
                    skip.request_focus();
                }
                if skip.clicked() {
                    reply = Some(ConflictAnswer::No);
                }
                if ui.button(b("Substituir")).clicked() {
                    reply = Some(ConflictAnswer::Yes);
                }
                if ui.button(b("Cancelar operação")).clicked() {
                    ask_cancel = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button(b("Pular todos")).clicked() {
                    reply = Some(ConflictAnswer::NoAll);
                }
                if ui.button(b("Substituir todos")).clicked() {
                    reply = Some(ConflictAnswer::YesAll);
                }
                if ui.button(b("Substituir se mais novo (todos)")).clicked() {
                    reply = Some(ConflictAnswer::NewerAll);
                }
            });
        });
        self.conflict_focus = Some(dst);
        if ask_cancel {
            self.confirm_cancel = true;
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            ctx.request_repaint();
        } else if let Some(r) = reply {
            let c = job.progress.lock().unwrap().conflict.take();
            if let Some(c) = c {
                let _ = c.reply.send(r);
            }
            self.conflict_focus = None;
        }
        true
    }

    fn draw_progress(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        let (title, current, dest, db, tb, df, tf, fdone, ftot, counting, skipped, errors) = {
            let p = job.progress.lock().unwrap();
            (p.title.clone(), p.current.clone(), p.dest.clone(), p.done_bytes, p.total_bytes, p.done_files, p.total_files, p.file_done, p.file_total, p.counting, p.skipped, p.errors.len())
        };
        let control = job.control;
        let paused = job.is_paused();
        let can_control = control != Control::Fixed;
        let can_skip = matches!(control, Control::Files | Control::Items);
        let secs = job.active_time().as_secs_f64().max(0.001);
        let speed = db as f64 / secs;
        let has_sample = control != Control::Items || fdone > 0;
        let eta = (has_sample && speed > 1.0 && tb > db).then(|| ((tb - db) as f64 / speed) as u64);
        let frac = if tb > 0 { db as f32 / tb as f32 } else { df as f32 / tf.max(1) as f32 };
        let skip_label = if control == Control::Items { "Pular próximo item" } else { "Pular" };
        // as teclas são consumidas antes dos botões para não acionar o que tiver foco
        let space = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Space));
        let mut pause_toggle = can_control && space;
        let mut skip = alt_key(ctx, Key::P) && can_skip;
        let mut to_bg = alt_key(ctx, Key::B);
        let mut ask_cancel = ctx.input(|i| i.key_pressed(Key::Escape));
        self.show(ctx, "job", false, 640.0, |ui| {
            Self::title(ui, if paused { format!("{title} (pausado)") } else { title.clone() }.as_str());
            if counting {
                ui.label("Contando arquivos…");
            } else {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(progress_percent(frac, control, df == tf && tf > 0)).size(30.0).strong());
                    if let Some(e) = eta {
                        ui.label(RichText::new(format!("restam ~{}", clock(e))).size(18.0));
                    }
                });
                ui.add(egui::ProgressBar::new(frac));
                let mut info = if tb > 0 {
                    format!("{} de {}", fsutil::human_size(db), fsutil::human_size(tb))
                } else {
                    format!("{df} de {tf} itens")
                };
                if db > 0 && has_sample {
                    info.push_str(&format!("  ·  {}/s", fsutil::human_size(speed as u64)));
                }
                ui.label(info);
            }
            if errors > 0 {
                ui.label(RichText::new(format!("{errors} erros até agora")).strong());
            }
            ui.label(RichText::new(ellipsize_left(&current, 70)).small().weak());
            egui::CollapsingHeader::new("Detalhes").id_salt("job_details").show(ui, |ui| {
                ui.label(format!("Destino: {}", ellipsize_left(&dest, 62)));
                if ftot > 0 {
                    ui.label(RichText::new(if control == Control::Items { "Item atual" } else { "Arquivo atual" }).small());
                    ui.add(egui::ProgressBar::new(fdone as f32 / ftot as f32).text(format!("{} de {}", fsutil::human_size(fdone), fsutil::human_size(ftot))));
                }
                ui.label(format!("{df} de {tf} arquivos  ·  {skipped} pulados  ·  decorrido {}", clock(secs as u64)));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if can_control {
                    if ui.button(b(if paused { "Continuar" } else { "Pausar" })).on_hover_text("Espaço").clicked() {
                        pause_toggle = true;
                    }
                    if can_skip && ui.button(b(skip_label)).on_hover_text("Alt+P").clicked() {
                        skip = true;
                    }
                }
                if ui.button(b("Segundo plano")).on_hover_text("Alt+B").clicked() {
                    to_bg = true;
                }
                if ui.button(b("Cancelar")).on_hover_text("Esc").clicked() {
                    ask_cancel = true;
                }
            });
            let keys = if can_skip { "Espaço pausa · Alt+P pula · " } else if can_control { "Espaço pausa · " } else { "" };
            ui.label(RichText::new(format!("{keys}Alt+B segundo plano · Esc cancela")).small());
        });
        if skip {
            job.skip.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if pause_toggle {
            if let Some(j) = self.job.as_mut() {
                j.set_paused(!paused);
            }
        }
        self.job_bg |= to_bg;
        if ask_cancel {
            self.confirm_cancel = true;
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    /// Indicador pequeno da operação em segundo plano.
    fn draw_job_mini(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        let (title, db, tb, df, tf) = {
            let p = job.progress.lock().unwrap();
            (p.title.clone(), p.done_bytes, p.total_bytes, p.done_files, p.total_files)
        };
        let frac = if tb > 0 { db as f32 / tb as f32 } else { df as f32 / tf.max(1) as f32 };
        let paused = job.is_paused();
        let screen = ctx.content_rect();
        // só nos painéis: no editor o Option+B do macOS digitaria um caractere
        let mut show = matches!(self.screen, Screen::Panels) && self.modal.is_none() && self.menu.is_none() && alt_key(ctx, Key::B);
        let mut cancel = false;
        egui::Area::new(egui::Id::new("job_mini"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(screen.right() - 330.0, screen.bottom() - 120.0))
            .show(ctx, |ui| {
                self.dialog_frame(false).show(ui, |ui| {
                    ui.set_width(280.0);
                    ui.label(RichText::new(if paused { format!("{title} (pausado)") } else { title }).strong());
                    let bar = format!("{}  ·  {df}/{tf}", progress_percent(frac, job.control, df == tf && tf > 0));
                    ui.add(egui::ProgressBar::new(frac).text(bar));
                    ui.horizontal(|ui| {
                        if ui.button(b("Mostrar (Alt+B)")).clicked() {
                            show = true;
                        }
                        if ui.button(b("Cancelar")).clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        if show || cancel {
            self.job_bg = false;
            self.confirm_cancel = cancel;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }

    fn draw_ssh_connect(
        &mut self,
        ctx: &egui::Context,
        dlg: &mut crate::app::SshConnectDialog,
        first: bool,
        enter: bool,
        esc: bool,
    ) -> bool {
        // Verifica resultado de conexão em segundo plano
        if let Some(slot) = dlg.connecting.clone() {
            let outcome = slot.lock().unwrap().take();
            if let Some(res) = outcome {
                dlg.connecting = None;
                match res {
                    Ok((sess, canon, entries, space)) => {
                        let auth = sess.label();
                        let side = dlg.side.min(1);
                        self.panels[side].activate_ssh(std::sync::Arc::new(sess), canon, entries, space);
                        self.active = side;
                        self.flash(ctx, format!("Conectado via SCP/SSH a {auth}"));
                        return false;
                    }
                    Err(e) => {
                        dlg.error = Some(e);
                    }
                }
            }
        }

        if esc && dlg.connecting.is_none() {
            return false;
        }

        let mut close = false;
        let mut do_connect = false;
        let mut save_profile = false;
        let mut delete_idx: Option<usize> = None;

        let saved_snapshot = self.cfg.ssh_profiles.clone();
        let side_is_connected = self.panels[dlg.side.min(1)].is_remote();
        let mut disconnect_now = false;

        self.show(ctx, "ssh_connect", false, 720.0, |ui| {
            Self::title(ui, "Conectar a servidor SCP / SSH (estilo WinSCP)");

            ui.columns(2, |cols| {
                // Coluna esquerda: sessões salvas + servidores do ~/.ssh/config
                cols[0].label(RichText::new("Sessões salvas").strong());
                cols[0].horizontal(|ui| {
                    if ui.small_button("+ Nova").clicked() {
                        dlg.selected = None;
                        dlg.profile = crate::ssh::SshProfile::default();
                        dlg.port_text = "22".into();
                        dlg.password.clear();
                        dlg.error = None;
                    }
                    if ui.small_button("Salvar sessão").clicked() {
                        save_profile = true;
                    }
                    if let Some(sel) = dlg.selected {
                        if sel < saved_snapshot.len() && ui.small_button("Remover").clicked() {
                            delete_idx = Some(sel);
                        }
                    }
                });
                cols[0].add_space(4.0);
                egui::Frame::new()
                    .fill(cols[0].visuals().extreme_bg_color)
                    .stroke(Stroke::new(1.0, cols[0].visuals().widgets.noninteractive.bg_stroke.color))
                    .corner_radius(4)
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(&mut cols[0], |ui| {
                        egui::ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                            if saved_snapshot.is_empty() && dlg.discovered.is_empty() {
                                ui.label(RichText::new("Nenhuma sessão salva ainda.\nPreencha os dados ao lado e clique em \"Salvar sessão\" ou \"Conectar\".").small());
                            }
                            for (i, prof) in saved_snapshot.iter().enumerate() {
                                let is_sel = dlg.selected == Some(i);
                                let resp = ui.selectable_label(is_sel, format!("🖥  {}", prof.display_name()));
                                if resp.clicked() {
                                    dlg.selected = Some(i);
                                    dlg.profile = prof.clone();
                                    dlg.port_text = prof.port.to_string();
                                    dlg.error = None;
                                }
                                if resp.double_clicked() {
                                    dlg.selected = Some(i);
                                    dlg.profile = prof.clone();
                                    dlg.port_text = prof.port.to_string();
                                    do_connect = true;
                                }
                            }
                            if !dlg.discovered.is_empty() {
                                ui.separator();
                                ui.label(RichText::new("Detectados em ~/.ssh/config").small());
                                for prof in &dlg.discovered {
                                    let resp = ui.selectable_label(false, format!("🔑  {}", prof.display_name()));
                                    if resp.clicked() {
                                        dlg.selected = None;
                                        dlg.profile = prof.clone();
                                        dlg.port_text = prof.port.to_string();
                                        dlg.error = None;
                                    }
                                    if resp.double_clicked() {
                                        dlg.selected = None;
                                        dlg.profile = prof.clone();
                                        dlg.port_text = prof.port.to_string();
                                        do_connect = true;
                                    }
                                }
                            }
                        });
                    });

                // Coluna direita: formulário WinSCP
                let right = &mut cols[1];
                right.label(RichText::new("Dados da conexão").strong());
                right.add_space(4.0);
                egui::Grid::new("ssh_form_grid")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(right, |ui| {
                        ui.label("Abrir no painel:");
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut dlg.side, 0, "Esquerdo");
                            ui.radio_value(&mut dlg.side, 1, "Direito");
                        });
                        ui.end_row();

                        ui.label("Nome (opcional):");
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.profile.name)
                                .hint_text("Ex.: Produção AWS")
                                .desired_width(f32::INFINITY),
                        );
                        ui.end_row();

                        ui.label("Servidor / IP:");
                        let host_resp = ui.add(
                            egui::TextEdit::singleline(&mut dlg.profile.host)
                                .hint_text("Ex.: 192.168.1.50 ou servidor.empresa.com")
                                .desired_width(f32::INFINITY),
                        );
                        if first {
                            host_resp.request_focus();
                        }
                        ui.end_row();

                        ui.label("Porta SSH:");
                        ui.add(egui::TextEdit::singleline(&mut dlg.port_text).desired_width(80.0));
                        ui.end_row();

                        ui.label("Usuário:");
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.profile.user)
                                .hint_text("Ex.: ubuntu, root, ec2-user")
                                .desired_width(f32::INFINITY),
                        );
                        ui.end_row();

                        ui.label("Senha:");
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.password)
                                .password(true)
                                .hint_text("Opcional se usar chave SSH / agente")
                                .desired_width(f32::INFINITY),
                        );
                        ui.end_row();

                        ui.label("Chave privada:");
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.profile.key_path)
                                .hint_text("Opcional (ex.: ~/.ssh/id_ed25519)")
                                .desired_width(f32::INFINITY),
                        );
                        ui.end_row();

                        ui.label("Pasta remota:");
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.profile.remote_path)
                                .hint_text("~ ou /var/www")
                                .desired_width(f32::INFINITY),
                        );
                        ui.end_row();
                    });

                right.add_space(4.0);
                right.checkbox(&mut dlg.profile.accept_new_host, "Aceitar automaticamente chave de novo servidor");
            });

            if let Some(err) = &dlg.error {
                ui.add_space(6.0);
                ui.colored_label(Color32::from_rgb(235, 100, 90), format!("Erro: {err}"));
            }

            ui.separator();
            ui.horizontal(|ui| {
                if dlg.connecting.is_some() {
                    ui.spinner();
                    ui.label("Conectando via SSH...");
                    if ui.button(b("Cancelar tentativa")).clicked() {
                        dlg.connecting = None;
                    }
                } else {
                    if ui.button(b("Conectar")).clicked() || enter {
                        do_connect = true;
                    }
                    if side_is_connected && ui.button(b("Desconectar painel")).clicked() {
                        disconnect_now = true;
                    }
                    if ui.button(b("Fechar")).clicked() {
                        close = true;
                    }
                }
            });
        });

        dlg.profile.port = dlg.port_text.trim().parse::<u16>().unwrap_or(22).max(1);

        if let Some(di) = delete_idx {
            if di < self.cfg.ssh_profiles.len() {
                self.cfg.ssh_profiles.remove(di);
                dlg.selected = None;
                let _ = self.cfg.save();
            }
        }
        if save_profile {
            if dlg.profile.host.trim().is_empty() {
                dlg.error = Some("Informe o Servidor / IP antes de salvar a sessão.".into());
            } else {
                if let Some(sel) = dlg.selected.filter(|&i| i < self.cfg.ssh_profiles.len()) {
                    self.cfg.ssh_profiles[sel] = dlg.profile.clone();
                } else {
                    self.cfg.ssh_profiles.push(dlg.profile.clone());
                    dlg.selected = Some(self.cfg.ssh_profiles.len() - 1);
                }
                let _ = self.cfg.save();
                dlg.error = None;
            }
        }
        if disconnect_now {
            let side = dlg.side.min(1);
            self.panels[side].disconnect_ssh();
            self.flash(ctx, "Desconectado da sessão SSH");
            return false;
        }
        if do_connect && dlg.connecting.is_none() {
            if dlg.profile.host.trim().is_empty() {
                dlg.error = Some("Informe o endereço (Host ou IP) do servidor.".into());
            } else {
                dlg.error = None;
                // Salva/atualiza automaticamente na lista de sessões se ainda não existir igual
                if !self.cfg.ssh_profiles.iter().any(|p| p.host == dlg.profile.host && p.user == dlg.profile.user && p.port == dlg.profile.port) {
                    self.cfg.ssh_profiles.push(dlg.profile.clone());
                    let _ = self.cfg.save();
                }
                let prof = dlg.profile.clone();
                let pw = if dlg.password.is_empty() { None } else { Some(dlg.password.clone()) };
                let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
                let slot_bg = slot.clone();
                let c2 = ctx.clone();
                std::thread::spawn(move || {
                    let res = crate::ssh::SshSession::connect(prof, pw);
                    *slot_bg.lock().unwrap() = Some(res);
                    c2.request_repaint();
                });
                dlg.connecting = Some(slot);
            }
        }

        !close
    }
}

fn set_mode(p: &std::path::Path, mode: u32, readonly: bool) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = readonly;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode & 0o7777))
    }
    #[cfg(not(unix))]
    {
        let _ = mode;
        let mut perm = std::fs::metadata(p)?.permissions();
        perm.set_readonly(readonly);
        std::fs::set_permissions(p, perm)
    }
}

fn make_symlink(target: &std::path::Path, link: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link)
    }
    #[cfg(windows)]
    {
        if target.is_dir() {
            std::os::windows::fs::symlink_dir(target, link)
        } else {
            std::os::windows::fs::symlink_file(target, link)
        }
    }
}
