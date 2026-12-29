//! Cores dos temas. "Clássico" reproduz o visual azul de terminal dos gerenciadores
//! de arquivos de dois painéis; "Escuro" e "Claro" são variações modernas.

use eframe::egui::{self, Color32};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum ThemeKind {
    Native,
    Modern,
    ModernDark,
    Classic,
    Dark,
    Light,
}

impl ThemeKind {
    pub fn is_modern(self) -> bool {
        matches!(self, Self::Modern | Self::ModernDark)
    }

    pub fn is_graphical(self) -> bool {
        self.is_modern() || self == Self::Native
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeKind::Native => "Nativo escuro",
            ThemeKind::Modern => "Moderno Claro",
            ThemeKind::ModernDark => "Moderno Escuro",
            ThemeKind::Classic => "Clássico (azul)",
            ThemeKind::Dark => "Clássico escuro",
            ThemeKind::Light => "Clássico claro",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub panel_bg: Color32,
    pub panel_fg: Color32,
    pub border: Color32,
    pub header_fg: Color32,
    pub dir_fg: Color32,
    pub exec_fg: Color32,
    pub link_fg: Color32,
    pub archive_fg: Color32,
    pub media_fg: Color32,
    pub doc_fg: Color32,
    pub temp_fg: Color32,
    pub source_fg: Color32,
    pub marked_fg: Color32,
    pub cursor_bg: Color32,
    pub cursor_fg: Color32,
    pub cursor_inactive_bg: Color32,
    pub title_active_bg: Color32,
    pub title_active_fg: Color32,
    pub menubar_bg: Color32,
    pub menubar_fg: Color32,
    pub fkey_num_bg: Color32,
    pub fkey_num_fg: Color32,
    pub fkey_lbl_bg: Color32,
    pub fkey_lbl_fg: Color32,
    pub cmd_bg: Color32,
    pub cmd_fg: Color32,
    pub hint_fg: Color32,
    pub dialog_bg: Color32,
    pub dialog_fg: Color32,
    pub input_bg: Color32,
    pub error_bg: Color32,
    pub viewer_bg: Color32,
    pub viewer_fg: Color32,
    pub viewer_hl: Color32,
    pub app_bg: Color32,
    pub muted_fg: Color32,
    pub accent: Color32,
    pub marked_bg: Color32,
}

/// Indica se a interface moderna (gráfica) está ativa; usado para o texto dos botões.
pub static MODERN_UI: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Rótulo de botão: "[ OK ]" no visual clássico, "OK" no moderno.
pub fn b(label: &str) -> String {
    if MODERN_UI.load(std::sync::atomic::Ordering::Relaxed) {
        label.to_string()
    } else {
        format!("[ {label} ]")
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Theme {
    pub fn get(kind: ThemeKind) -> Theme {
        match kind {
            ThemeKind::Classic => Theme {
                panel_bg: rgb(0, 0, 170),
                panel_fg: rgb(170, 170, 170),
                border: rgb(170, 170, 170),
                header_fg: rgb(255, 255, 85),
                dir_fg: rgb(255, 255, 255),
                exec_fg: rgb(85, 255, 85),
                link_fg: rgb(85, 255, 255),
                archive_fg: rgb(255, 85, 255),
                media_fg: rgb(85, 255, 255),
                doc_fg: rgb(255, 255, 255),
                temp_fg: rgb(120, 120, 120),
                source_fg: rgb(170, 170, 170),
                marked_fg: rgb(255, 255, 85),
                cursor_bg: rgb(0, 170, 170),
                cursor_fg: rgb(0, 0, 0),
                cursor_inactive_bg: rgb(0, 0, 170),
                title_active_bg: rgb(0, 170, 170),
                title_active_fg: rgb(0, 0, 0),
                menubar_bg: rgb(0, 170, 170),
                menubar_fg: rgb(0, 0, 0),
                fkey_num_bg: rgb(0, 0, 0),
                fkey_num_fg: rgb(255, 255, 255),
                fkey_lbl_bg: rgb(0, 170, 170),
                fkey_lbl_fg: rgb(0, 0, 0),
                cmd_bg: rgb(0, 0, 0),
                cmd_fg: rgb(200, 200, 200),
                hint_fg: rgb(170, 170, 170),
                dialog_bg: rgb(190, 190, 190),
                dialog_fg: rgb(0, 0, 0),
                input_bg: rgb(0, 170, 170),
                error_bg: rgb(170, 0, 0),
                viewer_bg: rgb(0, 0, 170),
                viewer_fg: rgb(200, 200, 200),
                viewer_hl: rgb(0, 170, 170),
                app_bg: rgb(0, 0, 0),
                muted_fg: rgb(120, 120, 120),
                accent: rgb(0, 170, 170),
                marked_bg: rgb(0, 0, 170),
            },
            ThemeKind::Dark => Theme {
                panel_bg: rgb(30, 32, 38),
                panel_fg: rgb(200, 204, 212),
                border: rgb(70, 75, 88),
                header_fg: rgb(229, 192, 123),
                dir_fg: rgb(97, 175, 239),
                exec_fg: rgb(152, 195, 121),
                link_fg: rgb(86, 182, 194),
                archive_fg: rgb(198, 120, 221),
                media_fg: rgb(86, 182, 194),
                doc_fg: rgb(220, 220, 220),
                temp_fg: rgb(110, 115, 125),
                source_fg: rgb(200, 204, 212),
                marked_fg: rgb(229, 192, 123),
                cursor_bg: rgb(62, 68, 81),
                cursor_fg: rgb(255, 255, 255),
                cursor_inactive_bg: rgb(40, 44, 52),
                title_active_bg: rgb(97, 175, 239),
                title_active_fg: rgb(20, 20, 20),
                menubar_bg: rgb(40, 44, 52),
                menubar_fg: rgb(220, 223, 228),
                fkey_num_bg: rgb(30, 32, 38),
                fkey_num_fg: rgb(229, 192, 123),
                fkey_lbl_bg: rgb(48, 52, 62),
                fkey_lbl_fg: rgb(220, 223, 228),
                cmd_bg: rgb(22, 24, 28),
                cmd_fg: rgb(200, 204, 212),
                hint_fg: rgb(130, 137, 151),
                dialog_bg: rgb(44, 48, 58),
                dialog_fg: rgb(220, 223, 228),
                input_bg: rgb(30, 32, 38),
                error_bg: rgb(140, 40, 40),
                viewer_bg: rgb(30, 32, 38),
                viewer_fg: rgb(200, 204, 212),
                viewer_hl: rgb(80, 90, 120),
                app_bg: rgb(22, 24, 28),
                muted_fg: rgb(130, 137, 151),
                accent: rgb(97, 175, 239),
                marked_bg: rgb(30, 32, 38),
            },
            ThemeKind::Light => Theme {
                panel_bg: rgb(250, 250, 250),
                panel_fg: rgb(40, 40, 40),
                border: rgb(190, 190, 195),
                header_fg: rgb(120, 90, 0),
                dir_fg: rgb(20, 80, 180),
                exec_fg: rgb(20, 130, 40),
                link_fg: rgb(0, 130, 140),
                archive_fg: rgb(150, 40, 160),
                media_fg: rgb(0, 120, 140),
                doc_fg: rgb(40, 40, 40),
                temp_fg: rgb(160, 160, 160),
                source_fg: rgb(40, 40, 40),
                marked_fg: rgb(200, 60, 0),
                cursor_bg: rgb(190, 215, 250),
                cursor_fg: rgb(0, 0, 0),
                cursor_inactive_bg: rgb(230, 232, 236),
                title_active_bg: rgb(20, 100, 210),
                title_active_fg: rgb(255, 255, 255),
                menubar_bg: rgb(236, 236, 238),
                menubar_fg: rgb(20, 20, 20),
                fkey_num_bg: rgb(236, 236, 238),
                fkey_num_fg: rgb(20, 100, 210),
                fkey_lbl_bg: rgb(225, 225, 230),
                fkey_lbl_fg: rgb(20, 20, 20),
                cmd_bg: rgb(255, 255, 255),
                cmd_fg: rgb(30, 30, 30),
                hint_fg: rgb(120, 120, 120),
                dialog_bg: rgb(242, 242, 244),
                dialog_fg: rgb(20, 20, 20),
                input_bg: rgb(255, 255, 255),
                error_bg: rgb(200, 60, 60),
                viewer_bg: rgb(255, 255, 255),
                viewer_fg: rgb(30, 30, 30),
                viewer_hl: rgb(255, 230, 120),
                app_bg: rgb(236, 236, 238),
                muted_fg: rgb(120, 120, 120),
                accent: rgb(20, 100, 210),
                marked_bg: rgb(250, 250, 250),
            },
            ThemeKind::Native => Theme {
                panel_bg: rgb(30, 30, 30),
                panel_fg: rgb(226, 226, 226),
                border: rgb(58, 58, 60),
                header_fg: rgb(150, 150, 150),
                dir_fg: rgb(226, 226, 226),
                exec_fg: rgb(140, 214, 140),
                link_fg: rgb(120, 200, 235),
                archive_fg: rgb(214, 160, 232),
                media_fg: rgb(120, 200, 235),
                doc_fg: rgb(226, 226, 226),
                temp_fg: rgb(150, 150, 150),
                source_fg: rgb(226, 226, 226),
                marked_fg: rgb(236, 206, 72),
                cursor_bg: rgb(38, 86, 152),
                cursor_fg: rgb(255, 255, 255),
                cursor_inactive_bg: rgb(52, 52, 56),
                title_active_bg: rgb(176, 166, 40),
                title_active_fg: rgb(240, 240, 240),
                menubar_bg: rgb(44, 44, 46),
                menubar_fg: rgb(226, 226, 226),
                fkey_num_bg: rgb(38, 86, 152),
                fkey_num_fg: rgb(255, 255, 255),
                fkey_lbl_bg: rgb(60, 60, 62),
                fkey_lbl_fg: rgb(226, 226, 226),
                cmd_bg: rgb(24, 24, 24),
                cmd_fg: rgb(220, 220, 220),
                hint_fg: rgb(130, 130, 130),
                dialog_bg: rgb(44, 44, 46),
                dialog_fg: rgb(230, 230, 230),
                input_bg: rgb(28, 28, 30),
                error_bg: rgb(150, 50, 50),
                viewer_bg: rgb(30, 30, 30),
                viewer_fg: rgb(220, 220, 220),
                viewer_hl: rgb(96, 86, 20),
                app_bg: rgb(40, 40, 42),
                muted_fg: rgb(150, 150, 150),
                accent: rgb(176, 166, 40),
                marked_bg: rgb(58, 54, 24),
            },
            ThemeKind::ModernDark => Theme {
                panel_bg: rgb(24, 33, 48),
                panel_fg: rgb(228, 235, 247),
                border: rgb(57, 74, 99),
                header_fg: rgb(180, 197, 222),
                dir_fg: rgb(228, 235, 247),
                exec_fg: rgb(123, 216, 160),
                link_fg: rgb(111, 211, 219),
                archive_fg: rgb(213, 167, 250),
                media_fg: rgb(110, 203, 238),
                doc_fg: rgb(228, 235, 247),
                temp_fg: rgb(151, 168, 191),
                source_fg: rgb(228, 235, 247),
                marked_fg: rgb(255, 216, 138),
                cursor_bg: rgb(33, 91, 189),
                cursor_fg: Color32::WHITE,
                cursor_inactive_bg: rgb(45, 61, 86),
                title_active_bg: rgb(29, 47, 74),
                title_active_fg: rgb(148, 194, 255),
                menubar_bg: rgb(12, 24, 44),
                menubar_fg: Color32::WHITE,
                fkey_num_bg: rgb(34, 55, 87),
                fkey_num_fg: rgb(148, 194, 255),
                fkey_lbl_bg: rgb(24, 33, 48),
                fkey_lbl_fg: rgb(207, 220, 240),
                cmd_bg: rgb(24, 33, 48),
                cmd_fg: rgb(228, 235, 247),
                hint_fg: rgb(165, 183, 208),
                dialog_bg: rgb(30, 42, 61),
                dialog_fg: rgb(228, 235, 247),
                input_bg: rgb(16, 24, 38),
                error_bg: rgb(153, 45, 56),
                viewer_bg: rgb(24, 33, 48),
                viewer_fg: rgb(228, 235, 247),
                viewer_hl: rgb(89, 72, 28),
                app_bg: rgb(15, 22, 35),
                muted_fg: rgb(165, 183, 208),
                accent: rgb(140, 188, 255),
                marked_bg: rgb(68, 53, 32),
            },
            ThemeKind::Modern => Theme {
                panel_bg: rgb(255, 255, 255),
                panel_fg: rgb(26, 41, 65),
                border: rgb(213, 222, 235),
                header_fg: rgb(68, 85, 110),
                dir_fg: rgb(26, 41, 65),
                exec_fg: rgb(52, 125, 74),
                link_fg: rgb(0, 120, 130),
                archive_fg: rgb(140, 60, 150),
                media_fg: rgb(0, 110, 130),
                doc_fg: rgb(26, 41, 65),
                temp_fg: rgb(110, 110, 110),
                source_fg: rgb(26, 41, 65),
                marked_fg: rgb(139, 72, 3),
                cursor_bg: rgb(31, 93, 207),
                cursor_fg: rgb(255, 255, 255),
                cursor_inactive_bg: rgb(235, 240, 247),
                title_active_bg: rgb(31, 93, 207),
                title_active_fg: rgb(255, 255, 255),
                menubar_bg: rgb(20, 36, 63),
                menubar_fg: rgb(255, 255, 255),
                fkey_num_bg: rgb(255, 255, 255),
                fkey_num_fg: rgb(31, 93, 207),
                fkey_lbl_bg: rgb(228, 230, 234),
                fkey_lbl_fg: rgb(26, 41, 65),
                cmd_bg: rgb(255, 255, 255),
                cmd_fg: rgb(26, 41, 65),
                hint_fg: rgb(110, 114, 120),
                dialog_bg: rgb(255, 255, 255),
                dialog_fg: rgb(26, 41, 65),
                input_bg: rgb(247, 249, 253),
                error_bg: rgb(176, 58, 58),
                viewer_bg: rgb(255, 255, 255),
                viewer_fg: rgb(26, 41, 65),
                viewer_hl: rgb(255, 230, 120),
                app_bg: rgb(242, 245, 250),
                muted_fg: rgb(85, 103, 128),
                accent: rgb(31, 93, 207),
                marked_bg: rgb(255, 244, 212),
            },
        }
    }

    /// Ajusta o estilo do egui (diálogos, menus, campos) para combinar com o tema.
    pub fn apply(&self, ctx: &egui::Context, kind: ThemeKind) {
        MODERN_UI.store(kind.is_graphical(), std::sync::atomic::Ordering::Relaxed);
        if kind.is_modern() {
            self.apply_modern(ctx, kind == ThemeKind::ModernDark);
            return;
        }
        if kind == ThemeKind::Native {
            self.apply_native(ctx);
            return;
        }
        let mut v = if kind == ThemeKind::Light || kind == ThemeKind::Classic {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        let square = egui::CornerRadius::ZERO;
        v.window_corner_radius = if kind == ThemeKind::Classic { square } else { egui::CornerRadius::same(6) };
        v.menu_corner_radius = v.window_corner_radius;
        v.window_fill = self.dialog_bg;
        v.panel_fill = self.panel_bg;
        v.override_text_color = Some(self.dialog_fg);
        v.extreme_bg_color = self.input_bg;
        v.window_stroke = egui::Stroke::new(1.0, if kind == ThemeKind::Classic { Color32::BLACK } else { self.border });
        v.window_shadow = egui::epaint::Shadow { offset: [6, 6], blur: 0, spread: 0, color: Color32::from_black_alpha(160) };
        v.popup_shadow = v.window_shadow;
        v.selection.bg_fill = if kind == ThemeKind::Classic { rgb(0, 0, 170) } else { self.cursor_bg };
        v.selection.stroke = egui::Stroke::new(1.0, if kind == ThemeKind::Classic { Color32::WHITE } else { self.dialog_fg });
        let w = &mut v.widgets;
        let radius = if kind == ThemeKind::Classic { square } else { egui::CornerRadius::same(4) };
        for st in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            st.corner_radius = radius;
        }
        if kind == ThemeKind::Classic {
            w.noninteractive.bg_fill = self.dialog_bg;
            w.noninteractive.weak_bg_fill = self.dialog_bg;
            w.noninteractive.bg_stroke = egui::Stroke::new(1.0, Color32::BLACK);
            w.inactive.bg_fill = rgb(170, 170, 170);
            w.inactive.weak_bg_fill = rgb(170, 170, 170);
            w.inactive.bg_stroke = egui::Stroke::NONE;
            w.hovered.bg_fill = rgb(0, 170, 170);
            w.hovered.weak_bg_fill = rgb(0, 170, 170);
            w.hovered.bg_stroke = egui::Stroke::new(1.0, Color32::BLACK);
            w.active.bg_fill = rgb(0, 140, 140);
            w.active.weak_bg_fill = rgb(0, 140, 140);
            w.open.weak_bg_fill = rgb(0, 0, 0);
            w.open.bg_fill = rgb(0, 0, 0);
        }
        ctx.all_styles_mut(|s| {
            s.visuals = v.clone();
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.button_padding = egui::vec2(10.0, 3.0);
            s.text_styles.insert(egui::TextStyle::Body, egui::FontId::monospace(14.0));
            s.text_styles.insert(egui::TextStyle::Button, egui::FontId::monospace(14.0));
            s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::monospace(16.0));
            s.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(14.0));
            s.text_styles.insert(egui::TextStyle::Small, egui::FontId::monospace(11.0));
        });
    }

    fn apply_modern(&self, ctx: &egui::Context, dark: bool) {
        let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        let radius = egui::CornerRadius::same(6);
        v.window_corner_radius = egui::CornerRadius::same(8);
        v.menu_corner_radius = egui::CornerRadius::same(6);
        v.window_fill = self.dialog_bg;
        v.panel_fill = self.app_bg;
        v.override_text_color = Some(self.panel_fg);
        v.extreme_bg_color = self.input_bg;
        v.window_stroke = egui::Stroke::new(1.0, if dark { self.border } else { rgb(205, 216, 230) });
        v.window_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(45) };
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(40) };
        v.selection.bg_fill = if dark { self.cursor_bg } else { rgb(210, 228, 255) };
        v.selection.stroke = egui::Stroke::new(1.0, self.accent);
        v.hyperlink_color = self.accent;
        let w = &mut v.widgets;
        for st in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            st.corner_radius = radius;
        }
        w.noninteractive.bg_stroke = egui::Stroke::new(1.0, self.border);
        w.inactive.weak_bg_fill = if dark { self.cursor_inactive_bg } else { rgb(239, 244, 250) };
        w.inactive.bg_fill = if dark { self.border } else { rgb(222, 225, 230) };
        w.inactive.bg_stroke = egui::Stroke::new(1.0, if dark { self.border } else { rgb(204, 208, 214) });
        w.hovered.weak_bg_fill = if dark { rgb(49, 73, 108) } else { rgb(222, 234, 253) };
        w.hovered.bg_fill = w.hovered.weak_bg_fill;
        w.hovered.bg_stroke = egui::Stroke::new(1.0, self.accent);
        w.active.weak_bg_fill = if dark { self.cursor_bg } else { rgb(202, 222, 253) };
        w.active.bg_fill = w.active.weak_bg_fill;
        w.open.weak_bg_fill = w.hovered.weak_bg_fill;
        ctx.all_styles_mut(|s| {
            s.visuals = v.clone();
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.button_padding = egui::vec2(10.0, 4.0);
            s.spacing.interact_size.y = 24.0;
            s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
            s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
            s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(19.0));
            s.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.0));
            s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.5));
        });
    }

    fn apply_native(&self, ctx: &egui::Context) {
        let mut v = egui::Visuals::dark();
        let r5 = egui::CornerRadius::same(5);
        v.window_corner_radius = egui::CornerRadius::same(10);
        v.menu_corner_radius = egui::CornerRadius::same(7);
        v.window_fill = self.dialog_bg;
        v.panel_fill = self.app_bg;
        v.override_text_color = Some(self.panel_fg);
        v.extreme_bg_color = self.input_bg;
        v.faint_bg_color = rgb(36, 36, 38);
        v.window_stroke = egui::Stroke::new(1.0, rgb(70, 70, 72));
        v.window_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(120) };
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(110) };
        v.selection.bg_fill = self.cursor_bg;
        v.selection.stroke = egui::Stroke::new(1.0, Color32::WHITE);
        let w = &mut v.widgets;
        for st in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            st.corner_radius = r5;
        }
        w.noninteractive.bg_stroke = egui::Stroke::new(1.0, self.border);
        w.inactive.weak_bg_fill = rgb(62, 62, 64);
        w.inactive.bg_fill = rgb(62, 62, 64);
        w.inactive.bg_stroke = egui::Stroke::NONE;
        w.hovered.weak_bg_fill = rgb(76, 76, 80);
        w.hovered.bg_fill = rgb(76, 76, 80);
        w.hovered.bg_stroke = egui::Stroke::new(1.0, rgb(110, 110, 114));
        w.active.weak_bg_fill = self.cursor_bg;
        w.active.bg_fill = self.cursor_bg;
        w.open.weak_bg_fill = rgb(70, 70, 74);
        ctx.all_styles_mut(|s| {
            s.visuals = v.clone();
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.button_padding = egui::vec2(10.0, 4.0);
            s.spacing.interact_size.y = 24.0;
            s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
            s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
            s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(19.0));
            s.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.0));
            s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.5));
        });
    }
}
