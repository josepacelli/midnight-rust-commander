//! Midnight Rust Commander — gerenciador de arquivos de dois painéis, multiplataforma.
//!
//! Uso: midnight-rust-commander [pasta_esquerda] [pasta_direita] [--screenshot arquivo.png]

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![allow(deprecated)]

mod app;
mod archive;
mod config;
mod dialogs;
mod fsutil;
mod icon;
mod interact;
#[cfg(target_os = "macos")]
mod mac_keys;
mod jobs;
mod modern;
mod native;
mod panel;
mod screens;
mod ssh;
mod theme;
mod ui;
mod updates;
mod viewer;

use app::{App, Screen};
use eframe::egui;
use std::path::PathBuf;

const APP_TITLE: &str = concat!("Midnight Rust Commander v", env!("CARGO_PKG_VERSION"));

impl App {
    /// Um quadro da interface (sem a parte de captura de tela).
    pub fn frame_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.frame += 1;
        self.poll_jobs(&ctx);
        self.ensure_active_valid();

        let path_lbl = if self.panels[self.active].is_remote() {
            self.panels[self.active].display_path()
        } else {
            fsutil::tilde(&self.panels[self.active].path)
        };
        let title = format!("{APP_TITLE} — {path_lbl}");
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }

        let blocked = !self.modal.is_none() || self.job_blocks();
        if !blocked {
            if self.menu.is_some() {
                #[cfg(target_os = "macos")]
                mac_keys::set_panels_state(false, true);
                self.handle_menu_keys(&ctx);
            } else {
                match self.screen {
                    Screen::Panels | Screen::Output => {
                        // nenhum botão ou campo deve "roubar" as teclas dos painéis,
                        // exceto a caixa de busca da barra lateral enquanto está em uso
                        let search_id = egui::Id::new(modern::SEARCH_ID);
                        let search_focused = ctx.memory(|m| m.focused()) == Some(search_id);
                        #[cfg(target_os = "macos")]
                        {
                            let panels_open = matches!(self.screen, Screen::Panels)
                                && !search_focused
                                && self.panels[self.active].quick_search.is_none();
                            mac_keys::set_panels_state(panels_open, self.cmdline.is_empty());
                            let n_ins = mac_keys::take_pending_inserts();
                            for _ in 0..n_ins {
                                let a = self.active;
                                self.panels[a].insert_mark_step();
                            }
                        }
                        if !search_focused {
                            ctx.memory_mut(|m| {
                                if let Some(id) = m.focused() {
                                    m.surrender_focus(id);
                                }
                            });
                            self.handle_panel_keys(&ctx);
                        }
                    }
                    Screen::Viewer(_) => {
                        #[cfg(target_os = "macos")]
                        mac_keys::set_panels_state(false, true);
                        self.handle_viewer_keys(&ctx);
                    }
                    Screen::Editor(_) => {
                        #[cfg(target_os = "macos")]
                        mac_keys::set_panels_state(false, true);
                    }
                }
            }
        } else {
            #[cfg(target_os = "macos")]
            mac_keys::set_panels_state(false, true);
        }

        self.draw_main(ui);
        if matches!(self.screen, Screen::Panels) {
            self.draw_drag_and_drop(&ctx);
        }
        self.draw_modals(&ctx);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frame_ui(ui);

        if let Some(path) = self.screenshot.clone() {
            // modo de captura: continua desenhando mesmo sem foco
            ctx.request_repaint();
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            if self.frame >= 120 && !self.shot_requested {
                self.shot_requested = true;
                let c2 = ctx.clone();
                ctx.request_screenshot(move |img| {
                    let [w, h] = img.size();
                    let mut bytes = Vec::with_capacity(w * h * 4);
                    for px in img.pixels() {
                        bytes.extend_from_slice(&px.to_array());
                    }
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    match image::save_buffer(&path, &bytes, w as u32, h as u32, image::ColorType::Rgba8) {
                        Ok(_) => eprintln!("captura salva em {}", path.display()),
                        Err(e) => eprintln!("erro ao salvar captura: {e}"),
                    }
                    c2.send_viewport_cmd(egui::ViewportCommand::Close);
                    c2.request_repaint();
                });
            }
            if self.frame > 900 {
                eprintln!("tempo esgotado esperando a captura");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn on_exit(&mut self) {
        if self.screenshot.is_none() && self.cfg.save_on_exit {
            self.store_panel_config();
            let _ = self.cfg.save();
        }
    }
}

fn main() -> eframe::Result<()> {
    // Modo auxiliar interno de autenticação por senha (SSH_ASKPASS)
    if std::env::var_os("MRC_SSH_ASKPASS").is_some() {
        if let Ok(pw_file) = std::env::var("MRC_SSH_PW_FILE") {
            if let Ok(pw) = std::fs::read_to_string(&pw_file) {
                println!("{pw}");
            }
        }
        return Ok(());
    }

    let args: Vec<String> = std::env::args().collect();
    let mut screenshot: Option<PathBuf> = None;
    let mut dirs: Vec<PathBuf> = vec![];
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" => {
                screenshot = args.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--export-icon" => {
                if let Some(out) = args.get(i + 1) {
                    let out_path = PathBuf::from(out);
                    if let Some(dir) = out_path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let size = 1024u32;
                    let rgba = icon::render_rgba(size);
                    image::save_buffer(&out_path, &rgba, size, size, image::ColorType::Rgba8)
                        .expect("falha ao exportar ícone PNG");
                    return Ok(());
                }
                i += 2;
            }
            "-h" | "--help" => {
                println!(
                    "Uso: midnight-rust-commander [pasta_esquerda] [pasta_direita] [--screenshot arquivo.png]"
                );
                return Ok(());
            }
            a if a.starts_with("-psn_") => {
                i += 1;
            }
            "-NSDocumentRevisionsDebugMode" => {
                i += 2;
            }
            a if a.starts_with('-') => {
                i += 1;
            }
            a => {
                dirs.push(PathBuf::from(a));
                i += 1;
            }
        }
    }
    if let Some(p) = &screenshot {
        if p.is_relative() {
            screenshot = std::env::current_dir().ok().map(|d| d.join(p));
        }
    }

    let mut vb = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([760.0, 480.0])
        .with_title(APP_TITLE)
        .with_icon(icon::app_icon(256));
    if screenshot.is_some() {
        vb = vb.with_active(false);
        #[cfg(windows)]
        {
            vb = vb.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport: vb, ..Default::default() };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        "Midnight Rust Commander",
        options,
        Box::new(move |cc| {
            #[cfg(target_os = "macos")]
            if screenshot.is_none() {
                mac_keys::install_monitor(cc.egui_ctx.clone());
            }
            let mut app = App::new(cc, screenshot);
            for (k, d) in dirs.into_iter().take(2).enumerate() {
                let d = if d.is_absolute() { d } else { std::env::current_dir().unwrap_or_default().join(d) };
                app.panels[k].chdir(d);
            }
            // estado inicial opcional para capturas de verificação (só com --screenshot)
            if app.screenshot.is_some() {
                app.user = "demo".into();
                app.host = "desktop".into();
                if let Ok(state) = std::env::var("MCGUI_SHOT_STATE") {
                    let ctx = cc.egui_ctx.clone();
                    use app::Action;
                    match state.as_str() {
                        "help" => app.run_action(&ctx, Action::Help),
                        "menu" => {
                            app.menu = Some((1, 0));
                        }
                        "places-left" | "places-right" => {
                            app.set_theme(&ctx, theme::ThemeKind::Native);
                            app.menu = Some((if state == "places-left" { 0 } else { 4 }, 0));
                        }
                        "archive" => {
                            app.set_theme(&ctx, theme::ThemeKind::ModernDark);
                            app.panels[0].mark_pattern("*.pdf", true, false);
                        }
                        "copy" => {
                            app.panels[0].cursor = 1.min(app.panels[0].entries.len().saturating_sub(1));
                            app.run_action(&ctx, Action::Copy);
                        }
                        "find" => app.run_action(&ctx, Action::FindFile),
                        "config" => app.run_action(&ctx, Action::Config),
                        "ssh" => app.run_action(&ctx, Action::SshConnect(1)),
                        "usermenu" => app.run_action(&ctx, Action::UserMenu),
                        "info" => app.run_action(&ctx, Action::SetMode(1, panel::ListMode::Info)),
                        "modern" | "menu-modern" | "menu-classic" => {
                            let t = if state == "menu-classic" { theme::ThemeKind::Classic } else { theme::ThemeKind::Modern };
                            app.set_theme(&ctx, t);
                            if state != "modern" {
                                app.menu = Some((1, 0));
                            }
                        }
                        "modern-dark" | "config-modern-dark" => {
                            app.set_theme(&ctx, theme::ThemeKind::ModernDark);
                            if state == "config-modern-dark" {
                                app.run_action(&ctx, Action::Config);
                            }
                        }
                        "native" => app.set_theme(&ctx, theme::ThemeKind::Native),
                        "dark" => app.set_theme(&ctx, theme::ThemeKind::Dark),
                        "progress" => {
                            // cópia de teste numa pasta temporária, pausada para a captura
                            let d = std::env::temp_dir().join("mcgui-shot-progress");
                            let _ = std::fs::create_dir_all(d.join("destino"));
                            let f = d.join("video-exemplo.mov");
                            let _ = std::fs::write(&f, vec![0u8; 40_000_000]);
                            app.start_copy_move(&ctx, jobs::OpKind::Copy, vec![f], d.join("destino").to_string_lossy().to_string(), jobs::Overwrite::All);
                            if let Some(j) = app.job.as_mut() {
                                j.set_paused(true);
                            }
                        }
                        "conflict" => {
                            let d = std::env::temp_dir().join("mcgui-shot-conflict");
                            let _ = std::fs::create_dir_all(d.join("destino"));
                            let f = d.join("relatorio.txt");
                            let _ = std::fs::write(&f, "novo conteúdo");
                            let _ = std::fs::write(d.join("destino/relatorio.txt"), "atual");
                            app.start_copy_move(&ctx, jobs::OpKind::Copy, vec![f], d.join("destino").to_string_lossy().to_string(), jobs::Overwrite::Ask);
                        }
                        "compress" => {
                            app.panels[0].cursor = 1.min(app.panels[0].entries.len().saturating_sub(1));
                            app.run_action(&ctx, Action::Compress);
                        }
                        "viewer" => {
                            let p = std::env::var("MCGUI_SHOT_FILE").map(PathBuf::from).unwrap_or_default();
                            if let Ok(v) = viewer::Viewer::open(p) {
                                app.screen = Screen::Viewer(Box::new(v));
                            }
                        }
                        "editor" => {
                            let p = std::env::var("MCGUI_SHOT_FILE").map(PathBuf::from).unwrap_or_default();
                            app.edit_path(p);
                        }
                        _ => {}
                    }
                }
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests;
