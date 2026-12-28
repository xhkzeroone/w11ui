//! Nút có chữ theo ngôn ngữ thiết kế (mục **Button**): cao 30, lề ngang 12, bo 6.
//!
//! - [`accent`]: việc chính (tối đa một nút mỗi vùng), nền accent, chữ đen/trắng theo độ sáng accent.
//! - [`standard`]: việc phụ, nền `fill_control` + viền `stroke_divider`.
//! - [`danger`]: xoá hẳn, nền `danger`.
//!
//! Dùng như mọi widget egui: `ui.add(button::accent("Lưu"))`, `ui.add_enabled(ok, button::standard("Huỷ").dialog())`.
//! Nút tự vẽ trạng thái rê chuột, nhấn, tắt và vòng focus bàn phím.

use egui::{Color32, Response, Sense, Stroke, Ui, Widget, WidgetText, vec2};

use crate::tokens::{self, BUTTON_MIN_W, CONTROL_H, PAD_BUTTON_X, RADIUS_MD, SPACE_8};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Accent,
    Standard,
    Danger,
    Subtle,
}

#[must_use = "dùng với ui.add(...)"]
pub struct Button {
    text: WidgetText,
    kind: Kind,
    min_w: f32,
    icon: Option<crate::icons::Icon>,
    compact: bool,
}

/// Nút chính: nền accent.
pub fn accent(text: impl Into<WidgetText>) -> Button {
    Button { text: text.into(), kind: Kind::Accent, min_w: 0.0, icon: None, compact: false }
}

/// Nút phụ: nền control, có viền.
pub fn standard(text: impl Into<WidgetText>) -> Button {
    Button { text: text.into(), kind: Kind::Standard, min_w: 0.0, icon: None, compact: false }
}

/// Nút Subtle: không nền, không viền; rê chuột `subtle_hover`, nhấn `subtle_pressed`; lề 8
/// (vd. từng chặng của thanh địa chỉ, nút chữ trên thanh công cụ).
pub fn subtle(text: impl Into<WidgetText>) -> Button {
    Button { text: text.into(), kind: Kind::Subtle, min_w: 0.0, icon: None, compact: false }
}

/// Nút xoá hẳn / việc không lùi lại được: nền `danger`.
pub fn danger(text: impl Into<WidgetText>) -> Button {
    Button { text: text.into(), kind: Kind::Danger, min_w: 0.0, icon: None, compact: false }
}

/// Nút accent nếu `primary`, nếu không thì nút thường (vd. Commit chỉ là nút chính khi có gì để commit).
pub fn primary_if(primary: bool, text: impl Into<WidgetText>) -> Button {
    if primary { accent(text) } else { standard(text) }
}

impl Button {
    /// Rộng tối thiểu 96, cho hàng nút của hộp thoại.
    pub fn dialog(mut self) -> Self {
        self.min_w = self.min_w.max(BUTTON_MIN_W);
        self
    }

    pub fn min_width(mut self, w: f32) -> Self {
        self.min_w = w;
        self
    }

    /// Bản gọn 24 cao, lề 8, bo 4: trong hàng dày (tiêu đề cột, thanh nhỏ).
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Icon 16 bên trái chữ, cách chữ 8.
    pub fn icon(mut self, icon: crate::icons::Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl Widget for Button {
    fn ui(self, ui: &mut Ui) -> Response {
        let c = tokens::colors(ui.visuals());
        let enabled = ui.is_enabled();
        let font = egui::TextStyle::Button;
        let galley = self.text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, font);
        let icon_w = if self.icon.is_some() { tokens::ICON_MD + SPACE_8 } else { 0.0 };
        let (h, pad, radius) = if self.compact {
            (tokens::CONTROL_H_COMPACT, SPACE_8, tokens::RADIUS_SM)
        } else if self.kind == Kind::Subtle {
            (CONTROL_H, SPACE_8, RADIUS_MD)
        } else {
            (CONTROL_H, PAD_BUTTON_X, RADIUS_MD)
        };
        let w = (pad * 2.0 + icon_w + galley.size().x).max(self.min_w);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        if ui.is_rect_visible(rect) {
            let hot = resp.hovered();
            let down = resp.is_pointer_button_down_on();
            let (fill, edge, fg) = if !enabled {
                let f = if self.kind == Kind::Subtle { Color32::TRANSPARENT } else { c.fill_disabled };
                (f, Color32::TRANSPARENT, c.text_disabled)
            } else {
                match self.kind {
                    Kind::Accent => {
                        let f = if down { c.accent_pressed } else if hot { c.accent_hover } else { c.accent };
                        (f, Color32::TRANSPARENT, c.on_accent)
                    }
                    Kind::Danger => {
                        let f = if down {
                            c.danger.gamma_multiply(0.8)
                        } else if hot {
                            c.danger.gamma_multiply(0.9)
                        } else {
                            c.danger
                        };
                        (f, Color32::TRANSPARENT, tokens::on_accent(c.danger))
                    }
                    Kind::Subtle => {
                        let f = if down { c.subtle_pressed } else if hot { c.subtle_hover } else { Color32::TRANSPARENT };
                        (f, Color32::TRANSPARENT, c.text_primary)
                    }
                    Kind::Standard => {
                        let f = if down { c.fill_control_pressed } else if hot { c.fill_control_hover } else { c.fill_control };
                        let e = if hot && !down { c.stroke_control_hover } else { c.stroke_divider };
                        (f, e, c.text_primary)
                    }
                }
            };
            let p = ui.painter();
            p.rect_filled(rect, radius, fill);
            if edge != Color32::TRANSPARENT {
                p.rect_stroke(rect, radius, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
            }
            let content = icon_w + galley.size().x;
            let x0 = rect.center().x - content / 2.0;
            if let Some(icon) = self.icon {
                let ir = egui::Rect::from_min_size(egui::pos2(x0, rect.center().y - 8.0), vec2(16.0, 16.0));
                // trên nền accent/danger: một màu; nút thường và Subtle: hai màu (Icon)
                if enabled && matches!(self.kind, Kind::Standard | Kind::Subtle) {
                    crate::icons::paint_color(p, ir, icon, fg, ui.visuals().dark_mode);
                } else {
                    crate::icons::paint(p, ir, icon, fg);
                }
            }
            let gp = egui::pos2(x0 + icon_w, rect.center().y - galley.size().y / 2.0);
            p.galley_with_override_text_color(gp, galley, fg);
            if resp.has_focus() {
                tokens::paint_focus(ui, rect, radius);
            }
        }
        resp
    }
}
