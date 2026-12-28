//! Pictogramas independentes das fontes e dos glifos instalados no sistema.
use super::{WHITE, rgb};
use crate::fsutil::{Entry, FileKind, file_kind};
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, vec2};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Icon {
    Panels,
    Side,
    Back,
    Next,
    Up,
    Reload,
    Search,
    Plus,
    Server,
    Folder,
    Home,
    Desktop,
    Download,
    Drive,
    Clock,
    Info,
    Eye,
    Terminal,
    Swap,
    File,
    Link,
    Edit,
    Lock,
    Check,
    #[cfg(target_os = "macos")]
    Grid,
    Copy,
    Preview,
    Settings,
    Filter,
}

impl Icon {
    pub fn draw(self, p: &Painter, center: Pos2, color: Color32) {
        let at = |x: i8, y: i8| center + vec2(x as f32, y as f32);
        let pen = Stroke::new(1.5, color);
        let line = |pts: &[(i8, i8)]| {
            p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), pen));
        };
        let frame = |x, y, w, h| {
            p.rect_stroke(Rect::from_min_size(at(x, y), vec2(w, h)), 2, pen, StrokeKind::Middle);
        };
        let dot = |x, y| {
            p.circle_filled(at(x, y), 1.0, color);
        };
        match self {
            Self::Panels | Self::Side => {
                frame(-8, -6, 16., 12.);
                let x = if self == Self::Panels { 0 } else { -3 };
                line(&[(x, -6), (x, 6)]);
            }
            Self::Back => line(&[(3, -6), (-3, 0), (3, 6)]),
            Self::Next => line(&[(-3, -6), (3, 0), (-3, 6)]),
            Self::Up => {
                line(&[(-6, 0), (0, -6), (6, 0)]);
                line(&[(0, -6), (0, 7)]);
            }
            Self::Reload => {
                let arc = (0..=24)
                    .map(|i| {
                        let a = 0.18 + i as f32 * 0.226;
                        center + vec2(a.cos(), a.sin()) * 6.4
                    })
                    .collect();
                p.add(Shape::line(arc, pen));
                line(&[(1, -4), (6, -4), (6, -9)]);
            }
            Self::Search => {
                p.circle_stroke(at(-2, -2), 5.5, pen);
                line(&[(2, 2), (7, 7)]);
            }
            Self::Plus => {
                line(&[(-6, 0), (6, 0)]);
                line(&[(0, -6), (0, 6)]);
            }
            Self::Server => {
                for y in [-7, 1] {
                    frame(-7, y, 14., 6.);
                    dot(-4, y + 3);
                }
            }
            Self::Folder => line(&[(-8, -6), (-2, -6), (0, -4), (8, -4), (8, 6), (-8, 6), (-8, -6)]),
            Self::Home => line(&[(-8, 0), (0, -7), (8, 0), (6, 0), (6, 7), (2, 7), (2, 2), (-2, 2), (-2, 7), (-6, 7), (-6, 0), (-8, 0)]),
            Self::Desktop => {
                frame(-8, -7, 16., 11.);
                line(&[(0, 4), (0, 7)]);
                line(&[(-4, 7), (4, 7)]);
            }
            Self::Download => {
                line(&[(0, -7), (0, 3)]);
                line(&[(-5, -2), (0, 3), (5, -2)]);
                line(&[(-7, 3), (-7, 7), (7, 7), (7, 3)]);
            }
            Self::Drive => {
                frame(-8, 0, 16., 6.);
                line(&[(-8, 2), (-5, -6), (5, -6), (8, 2)]);
                dot(4, 3);
            }
            Self::Clock | Self::Info => {
                p.circle_stroke(center, 7., pen);
                if self == Self::Clock {
                    line(&[(0, -4), (0, 0), (3, 2)]);
                } else {
                    dot(0, -3);
                    line(&[(0, 0), (0, 4)]);
                }
            }
            Self::Eye => {
                line(&[(-9, 0), (-5, -4), (0, -5), (5, -4), (9, 0), (5, 4), (0, 5), (-5, 4), (-9, 0)]);
                p.circle_stroke(center, 2.4, pen);
            }
            Self::Terminal => {
                line(&[(-6, -5), (-1, 0), (-6, 5)]);
                line(&[(0, 5), (7, 5)]);
            }
            Self::Swap => {
                line(&[(-8, -3), (7, -3), (3, -7)]);
                line(&[(8, 3), (-7, 3), (-3, 7)]);
            }
            Self::File => {
                frame(-6, -8, 12., 16.);
                for y in [-3, 0, 3] {
                    line(&[(-3, y), (3, y)]);
                }
            }
            Self::Link => {
                line(&[(-6, 6), (6, -6), (6, 2)]);
                line(&[(-2, -6), (6, -6)]);
            }
            Self::Edit => line(&[(-7, 7), (-6, 2), (4, -8), (8, -4), (-2, 6), (-7, 7)]),
            Self::Lock => {
                frame(-6, -1, 12., 8.);
                line(&[(-4, -1), (-4, -5), (-2, -7), (2, -7), (4, -5), (4, -1)]);
                dot(0, 3);
            }
            Self::Check => line(&[(-4, 0), (-1, 3), (4, -3)]),
            Self::Copy => {
                frame(-3, -3, 10., 10.);
                line(&[(-6, 3), (-7, 3), (-7, -7), (3, -7), (3, -6)]);
            }
            Self::Preview => {
                frame(-8, -6, 16., 12.);
                line(&[(0, -6), (0, 6)]);
                for y in [-2, 1] {
                    line(&[(-6, y), (-2, y)]);
                }
            }
            Self::Settings => {
                for (x, y) in [(-3, -5), (3, 0), (-1, 5)] {
                    line(&[(-8, y), (x - 2, y)]);
                    line(&[(x + 2, y), (8, y)]);
                    p.circle_stroke(at(x, y), 1.8, pen);
                }
            }
            #[cfg(target_os = "macos")]
            Self::Grid => {
                for y in [-7, 2] {
                    for x in [-7, 2] {
                        frame(x, y, 5., 5.);
                    }
                }
            }
            Self::Filter => {
                line(&[(-8, -5), (8, -5)]);
                line(&[(-5, 0), (5, 0)]);
                line(&[(-2, 5), (2, 5)]);
            }
        }
    }
}

pub(super) fn file_icon(p: &Painter, c: Pos2, e: &Entry, accent: Color32) {
    if e.is_parent {
        Icon::Up.draw(p, c, accent);
        return;
    }
    let rect = |x, y, w, h| Rect::from_min_size(c + vec2(x, y), vec2(w, h));
    let (color, glyph) = match file_kind(e) {
        FileKind::Dir => {
            let back = rgb(225, 145, 33);
            p.rect_filled(rect(-9., -7., 8., 6.), 2, back);
            p.rect_filled(rect(-9., -5., 18., 12.), 2, back);
            p.rect_filled(rect(-9., -3., 18., 10.), 2, rgb(255, 192, 70));
            return;
        }
        FileKind::Link => {
            Icon::Link.draw(p, c, accent);
            return;
        }
        FileKind::Doc => match e.ext().as_str() {
            "pdf" => (rgb(220, 70, 79), "P"),
            "xls" | "xlsx" | "ods" | "numbers" => (rgb(18, 143, 99), "X"),
            "ppt" | "pptx" => (rgb(206, 91, 37), "P"),
            _ => (rgb(49, 108, 221), "W"),
        },
        FileKind::Archive => (rgb(143, 89, 204), "Z"),
        FileKind::Media => (rgb(14, 142, 155), ""),
        FileKind::Exec => (rgb(20, 132, 87), ">"),
        FileKind::Source => (rgb(91, 100, 193), "<>"),
        _ => {
            Icon::File.draw(p, c, rgb(101, 119, 143));
            return;
        }
    };
    p.rect_filled(rect(-7., -8., 14., 16.), 2, color);
    if glyph.is_empty() {
        p.circle_filled(c + vec2(-2.5, -3.), 1.5, WHITE);
        p.add(Shape::line(vec![c + vec2(-5., 4.), c + vec2(1., -1.), c + vec2(5., 3.)], Stroke::new(1.3, WHITE)));
    } else {
        p.text(c, eframe::egui::Align2::CENTER_CENTER, glyph, eframe::egui::FontId::monospace(10.), WHITE);
    }
}
