//! Ícone vetorial procedural do Midnight Rust Commander (janela e pacote .icns).

use eframe::egui::IconData;

#[inline]
fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Distância assinada para um retângulo com cantos arredondados centrado em (cx, cy).
#[inline]
fn sd_round_rect(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let dx = (px - cx).abs() - (hw - r);
    let dy = (py - cy).abs() - (hh - r);
    let ox = dx.max(0.0);
    let oy = dy.max(0.0);
    (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0) - r
}

#[inline]
fn blend(dst: &mut [f32; 4], src: [f32; 3], alpha: f32) {
    let a = clamp01(alpha);
    if a <= 0.0 {
        return;
    }
    let inv = 1.0 - a;
    let out_a = a + dst[3] * inv;
    if out_a > 0.0 {
        for c in 0..3 {
            dst[c] = (src[c] * a + dst[c] * dst[3] * inv) / out_a;
        }
    }
    dst[3] = out_a;
}

/// Gera pixels RGBA de tamanho `size x size` para o ícone do aplicativo.
pub fn render_rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let aa = (1.25 / s).max(0.0012);
    let mut buf = vec![0u8; (size * size * 4) as usize];

    for y in 0..size {
        for x in 0..size {
            // Coordenadas normalizadas em [0, 1]
            let u = (x as f32 + 0.5) / s;
            let v = (y as f32 + 0.5) / s;
            let mut px = [0.0f32; 4];

            // 1. Base estilo macOS (squircle arredondado com margem padrão de ícone)
            let d_bg = sd_round_rect(u, v, 0.5, 0.5, 0.415, 0.415, 0.095);
            let bg_cov = clamp01(0.5 - d_bg / aa);
            if bg_cov > 0.0 {
                // Gradiente Midnight Blue profundo com toque quente na base
                let t = clamp01(v * 0.85 + u * 0.15);
                let mut col = [
                    lerp(0.08, 0.04, t),
                    lerp(0.16, 0.08, t),
                    lerp(0.32, 0.18, t),
                ];
                // Brilho sutil no topo
                let glow = clamp01(1.0 - ((u - 0.35).powi(2) + (v - 0.14).powi(2)).sqrt() * 2.1);
                col[0] += glow * 0.06;
                col[1] += glow * 0.11;
                col[2] += glow * 0.20;

                blend(&mut px, col, bg_cov);

                // Borda interna metálica sutil
                let rim = clamp01(1.0 - (d_bg + 0.004).abs() / (aa * 1.6));
                blend(&mut px, [0.35, 0.52, 0.78], rim * 0.42 * bg_cov);

                // Barra de título superior dentro da janela do ícone
                let d_top = sd_round_rect(u, v, 0.5, 0.175, 0.355, 0.032, 0.016);
                blend(&mut px, [0.12, 0.22, 0.40], clamp01(0.5 - d_top / aa) * 0.9);

                // Três luzes de janela no canto esquerdo
                let dots = [
                    (0.195, [0.95, 0.37, 0.34]),
                    (0.235, [0.97, 0.74, 0.22]),
                    (0.275, [0.22, 0.78, 0.38]),
                ];
                for (dx, dc) in dots {
                    let dd = ((u - dx).powi(2) + (v - 0.175).powi(2)).sqrt() - 0.011;
                    blend(&mut px, dc, clamp01(0.5 - dd / aa));
                }

                // 2. Painel esquerdo (ativo — borda dourada/âmbar característica)
                let d_left = sd_round_rect(u, v, 0.315, 0.515, 0.170, 0.275, 0.026);
                blend(&mut px, [0.07, 0.10, 0.16], clamp01(0.5 - d_left / aa) * 0.96);
                let left_border = clamp01(1.0 - (d_left + 0.005).abs() / (aa * 2.2));
                blend(&mut px, [0.95, 0.76, 0.18], left_border * 0.95);

                // Linha selecionada azul no painel esquerdo
                let d_sel = sd_round_rect(u, v, 0.315, 0.320, 0.148, 0.026, 0.010);
                blend(&mut px, [0.16, 0.44, 0.86], clamp01(0.5 - d_sel / aa));

                // Linhas de pastas/arquivos no painel esquerdo
                let left_rows = [0.320, 0.395, 0.470, 0.545, 0.620, 0.695];
                for (idx, ry) in left_rows.iter().enumerate() {
                    let d_ic = sd_round_rect(u, v, 0.200, *ry, 0.018, 0.013, 0.004);
                    let ic_col = if idx == 0 {
                        [0.98, 0.85, 0.35]
                    } else if idx < 4 {
                        [0.30, 0.62, 0.96]
                    } else {
                        [0.62, 0.68, 0.76]
                    };
                    blend(&mut px, ic_col, clamp01(0.5 - d_ic / aa));

                    let rw = if idx % 2 == 0 { 0.088 } else { 0.068 };
                    let d_ln = sd_round_rect(u, v, 0.240 + rw, *ry, rw, 0.008, 0.004);
                    let ln_col = if idx == 0 { [0.96, 0.98, 1.0] } else { [0.74, 0.80, 0.88] };
                    blend(&mut px, ln_col, clamp01(0.5 - d_ln / aa) * 0.92);
                }

                // 3. Painel direito (inativo — borda azul-ardósia)
                let d_right = sd_round_rect(u, v, 0.685, 0.515, 0.170, 0.275, 0.026);
                blend(&mut px, [0.07, 0.10, 0.16], clamp01(0.5 - d_right / aa) * 0.96);
                let right_border = clamp01(1.0 - (d_right + 0.004).abs() / (aa * 1.8));
                blend(&mut px, [0.28, 0.42, 0.62], right_border * 0.85);

                let right_rows = [0.320, 0.395, 0.470, 0.545, 0.620];
                for (idx, ry) in right_rows.iter().enumerate() {
                    let d_ic = sd_round_rect(u, v, 0.570, *ry, 0.018, 0.013, 0.004);
                    let ic_col = if idx < 3 { [0.30, 0.62, 0.96] } else { [0.88, 0.46, 0.22] };
                    blend(&mut px, ic_col, clamp01(0.5 - d_ic / aa));

                    let rw = if idx % 2 == 1 { 0.086 } else { 0.064 };
                    let d_ln = sd_round_rect(u, v, 0.610 + rw, *ry, rw, 0.008, 0.004);
                    blend(&mut px, [0.66, 0.73, 0.82], clamp01(0.5 - d_ln / aa) * 0.85);
                }

                // 4. Emblema central de engrenagem Rust (cobre/laranja ferrugem) entre os painéis
                let gx = u - 0.5;
                let gy = v - 0.515;
                let gr = (gx * gx + gy * gy).sqrt();
                let angle = gy.atan2(gx);
                let teeth = 0.010 * (angle * 8.0).cos().max(0.0);
                let d_gear = gr - (0.064 + teeth);
                // Sombra suave atrás da engrenagem
                let d_shadow = ((gx).powi(2) + (gy - 0.008).powi(2)).sqrt() - 0.078;
                blend(&mut px, [0.01, 0.02, 0.05], clamp01(0.5 - d_shadow / (aa * 4.0)) * 0.55);
                // Corpo cobre-ferrugem
                let rust_col = [
                    lerp(0.93, 0.76, clamp01((gy + 0.07) * 7.0)),
                    lerp(0.45, 0.27, clamp01((gy + 0.07) * 7.0)),
                    0.13,
                ];
                blend(&mut px, rust_col, clamp01(0.5 - d_gear / aa));
                // Centro escuro da engrenagem + setas de transferência ⇄
                let d_hole = gr - 0.036;
                blend(&mut px, [0.09, 0.14, 0.24], clamp01(0.5 - d_hole / aa));
                let d_arrow = sd_round_rect(u, v, 0.5, 0.515, 0.020, 0.005, 0.002);
                blend(&mut px, [0.98, 0.86, 0.42], clamp01(0.5 - d_arrow / aa));

                // 5. Barra inferior F-keys estilizada (4 pílulas)
                for k in 0..4 {
                    let bx = 0.215 + k as f32 * 0.190;
                    let d_fk = sd_round_rect(u, v, bx, 0.845, 0.078, 0.022, 0.010);
                    blend(&mut px, [0.16, 0.24, 0.36], clamp01(0.5 - d_fk / aa) * 0.95);
                }
            }

            let idx = ((y * size + x) * 4) as usize;
            buf[idx] = (clamp01(px[0]) * 255.0).round() as u8;
            buf[idx + 1] = (clamp01(px[1]) * 255.0).round() as u8;
            buf[idx + 2] = (clamp01(px[2]) * 255.0).round() as u8;
            buf[idx + 3] = (clamp01(px[3]) * 255.0).round() as u8;
        }
    }

    buf
}

pub fn app_icon(size: u32) -> IconData {
    IconData {
        rgba: render_rgba(size),
        width: size,
        height: size,
    }
}
