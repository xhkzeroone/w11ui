//! Màu nền và màu chữ của vùng văn bản (Notepad, Terminal): các chủ đề có sẵn (một cặp nền +
//! chữ) và hai ô chọn màu tự do. `None` = theo theme của app (sáng / tối của hệ thống).
//!
//! ```ignore
//! if w11ui::colortheme::picker(ui, &mut s.bg, &mut s.fg, default_bg, default_fg) { … }
//! ```

use egui::{Align2, Color32, CornerRadius, FontId, Sense, Stroke, Ui, vec2};
use rust_i18n::t;

/// Một chủ đề: nền và chữ (sRGB).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset {
    /// Khoá dịch `w11ui.ct.<key>`.
    pub key: &'static str,
    pub bg: [u8; 3],
    pub fg: [u8; 3],
}

/// Các chủ đề có sẵn: tối trước, sáng sau.
pub const PRESETS: &[Preset] = &[
    Preset {
        key: "night",
        bg: [0x1E, 0x1E, 0x1E],
        fg: [0xD4, 0xD4, 0xD4],
    },
    Preset {
        key: "black",
        bg: [0x0C, 0x0C, 0x0C],
        fg: [0xCC, 0xCC, 0xCC],
    },
    Preset {
        key: "midnight",
        bg: [0x0F, 0x1B, 0x2D],
        fg: [0xC9, 0xD6, 0xE8],
    },
    Preset {
        key: "phosphor",
        bg: [0x0B, 0x14, 0x0B],
        fg: [0x4A, 0xF6, 0x26],
    },
    Preset {
        key: "amber",
        bg: [0x14, 0x0E, 0x00],
        fg: [0xFF, 0xB0, 0x00],
    },
    Preset {
        key: "paper",
        bg: [0xFF, 0xFF, 0xFF],
        fg: [0x1F, 0x1F, 0x1F],
    },
    Preset {
        key: "cream",
        bg: [0xFD, 0xF6, 0xE3],
        fg: [0x58, 0x6E, 0x75],
    },
    Preset {
        key: "sepia",
        bg: [0xF4, 0xEC, 0xD8],
        fg: [0x5B, 0x46, 0x36],
    },
    Preset {
        key: "mint",
        bg: [0xEA, 0xF5, 0xEE],
        fg: [0x1F, 0x3A, 0x2A],
    },
];

/// Tên của chủ đề, đã dịch.
pub fn name(p: &Preset) -> String {
    let key = format!("w11ui.ct.{}", p.key);
    t!(key.as_str()).into_owned()
}

pub fn color(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Nền và chữ đang dùng: màu đã chọn, không thì màu của theme.
pub fn resolve(
    bg: Option<[u8; 3]>,
    fg: Option<[u8; 3]>,
    default_bg: Color32,
    default_fg: Color32,
) -> (Color32, Color32) {
    (
        bg.map(color).unwrap_or(default_bg),
        fg.map(color).unwrap_or(default_fg),
    )
}

/// Màu có tối không (để chọn màu phụ: số dòng, con trỏ…).
pub fn is_dark(c: Color32) -> bool {
    let l = 0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32;
    l < 128.0
}

/// Hàng chủ đề ("Mặc định" rồi các chủ đề có sẵn, mỗi ô là nền với chữ "Aa"), rồi hai ô chọn
/// màu nền và màu chữ tự do. `default_bg` / `default_fg`: màu khi theo theme (hai ô chọn màu
/// bắt đầu từ đó).
/// Trả `true` khi có đổi.
pub fn picker(
    ui: &mut Ui,
    bg: &mut Option<[u8; 3]>,
    fg: &mut Option<[u8; 3]>,
    default_bg: Color32,
    default_fg: Color32,
) -> bool {
    let mut changed = false;
    let c = crate::tokens::colors(ui.visuals());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(crate::tokens::SPACE_8, crate::tokens::SPACE_8);
        let none = bg.is_none() && fg.is_none();
        if swatch_auto(ui, none, c.accent)
            .on_hover_text(t!("w11ui.ct.default"))
            .clicked()
            && !none
        {
            *bg = None;
            *fg = None;
            changed = true;
        }
        for p in PRESETS {
            let on = *bg == Some(p.bg) && *fg == Some(p.fg);
            if swatch(ui, color(p.bg), color(p.fg), on, c.accent)
                .on_hover_text(name(p))
                .clicked()
                && !on
            {
                *bg = Some(p.bg);
                *fg = Some(p.fg);
                changed = true;
            }
        }
    });
    ui.add_space(crate::tokens::SPACE_8);
    ui.horizontal(|ui| {
        for (label, v, def) in [
            (t!("w11ui.ct.background"), &mut *bg, default_bg),
            (t!("w11ui.ct.text"), &mut *fg, default_fg),
        ] {
            ui.label(label);
            let cur = v.map(color).unwrap_or(def);
            let mut rgb = [cur.r(), cur.g(), cur.b()];
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                *v = Some(rgb);
                changed = true;
            }
            ui.add_space(crate::tokens::SPACE_16);
        }
    });
    changed
}

/// Ô chủ đề 44 × 32 bo 4: nền của chủ đề, "Aa" bằng màu chữ; đang chọn thì viền nhấn 2.
fn swatch(ui: &mut Ui, bg: Color32, fg: Color32, on: bool, accent: Color32) -> egui::Response {
    swatch_halves(ui, &[(bg, fg, "Aa")], on, accent)
}

/// Ô "Theo giao diện": nửa tối "A", nửa sáng "a".
fn swatch_auto(ui: &mut Ui, on: bool, accent: Color32) -> egui::Response {
    swatch_halves(
        ui,
        &[
            (Color32::from_gray(32), Color32::from_gray(230), "A"),
            (Color32::from_gray(249), Color32::from_gray(30), "a"),
        ],
        on,
        accent,
    )
}

/// Ô chủ đề chia đều theo chiều ngang, mỗi phần một nền và một chữ.
fn swatch_halves(
    ui: &mut Ui,
    parts: &[(Color32, Color32, &str)],
    on: bool,
    accent: Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(44.0, 32.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let rs = crate::tokens::RADIUS_SM as u8;
        let r = CornerRadius::same(rs);
        let n = parts.len().max(1) as f32;
        let w = rect.width() / n;
        for (i, (bg, fg, text)) in parts.iter().enumerate() {
            let part = egui::Rect::from_min_size(
                egui::pos2(rect.min.x + w * i as f32, rect.min.y),
                vec2(w, rect.height()),
            );
            let first = i == 0;
            let last = i + 1 == parts.len();
            let pr = CornerRadius {
                nw: if first { rs } else { 0 },
                sw: if first { rs } else { 0 },
                ne: if last { rs } else { 0 },
                se: if last { rs } else { 0 },
            };
            p.rect_filled(part, pr, *bg);
            p.text(
                part.center(),
                Align2::CENTER_CENTER,
                *text,
                FontId::proportional(14.0),
                *fg,
            );
        }
        let border = if on {
            Stroke::new(2.0, accent)
        } else if resp.hovered() {
            Stroke::new(
                1.0,
                crate::tokens::colors(ui.visuals()).stroke_control_hover,
            )
        } else {
            Stroke::new(1.0, crate::tokens::colors(ui.visuals()).stroke_field)
        };
        p.rect_stroke(rect, r, border, egui::StrokeKind::Inside);
        if resp.has_focus() {
            crate::tokens::paint_focus(ui, rect, crate::tokens::RADIUS_SM);
        }
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_and_light_presets() {
        assert!(is_dark(color(PRESETS[0].bg)) && !is_dark(color(PRESETS[0].fg)));
        assert!(!is_dark(color(PRESETS[5].bg)) && is_dark(color(PRESETS[5].fg)));
    }
}
