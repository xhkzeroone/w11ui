//! Ô đánh dấu theo ngôn ngữ thiết kế (mục **Checkbox**): ô 16 × 16 bo 4, viền `stroke_field`;
//! bật = nền accent + dấu ✓ màu chữ-trên-accent; nhãn cách 8; cả hàng cao 30 và bấm được.
//!
//! Thay cho `ui.checkbox(&mut b, "…")`: `w11ui::check::checkbox(ui, &mut b, "…")`.
//! [`option`] / [`option_value`] thay `ui.selectable_label` / `ui.selectable_value`.

use egui::{Response, Sense, Stroke, Ui, WidgetText, pos2, vec2};

use crate::tokens::{self, CONTROL_H, RADIUS_SM, SPACE_8};

const BOX: f32 = 16.0;

/// Ô đánh dấu có nhãn. `changed()` khi người dùng bấm.
pub fn checkbox(ui: &mut Ui, checked: &mut bool, text: impl Into<WidgetText>) -> Response {
    let text: WidgetText = text.into();
    let galley = (!text.is_empty()).then(|| {
        text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body)
    });
    let w = BOX + galley.as_ref().map_or(0.0, |g| SPACE_8 + g.size().x);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(w, CONTROL_H), Sense::click());
    if resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *checked, ""));
    if ui.is_rect_visible(rect) {
        paint_box(ui, &resp, pos2(rect.min.x, rect.center().y - BOX / 2.0), Some(*checked));
        if let Some(g) = galley {
            let c = tokens::colors(ui.visuals());
            let fg = if ui.is_enabled() { c.text_primary } else { c.text_disabled };
            ui.painter().galley_with_override_text_color(pos2(rect.min.x + BOX + SPACE_8, rect.center().y - g.size().y / 2.0), g, fg);
        }
        if resp.has_focus() {
            tokens::paint_focus(ui, rect, RADIUS_SM);
        }
    }
    resp
}

/// Vẽ riêng cái ô (cho bảng, cây có ô đánh dấu tự vẽ): `state` = `Some(bật?)`, `None` = nửa bật.
pub fn paint_box(ui: &Ui, resp: &Response, min: egui::Pos2, state: Option<bool>) {
    let c = tokens::colors(ui.visuals());
    let r = egui::Rect::from_min_size(min, vec2(BOX, BOX));
    let on = state != Some(false);
    let enabled = ui.is_enabled();
    let p = ui.painter();
    if on {
        let f = if !enabled {
            c.fill_disabled
        } else if resp.is_pointer_button_down_on() {
            c.accent_pressed
        } else if resp.hovered() {
            c.accent_hover
        } else {
            c.accent
        };
        p.rect_filled(r, RADIUS_SM, f);
        let fg = if enabled { c.on_accent } else { c.text_disabled };
        match state {
            Some(_) => {
                // ✓ 12 px giữa ô
                let at = |x: f32, y: f32| pos2(r.min.x + 2.0 + x * 12.0, r.min.y + 2.0 + y * 12.0);
                p.line(vec![at(0.16, 0.52), at(0.40, 0.76), at(0.86, 0.26)], Stroke::new(1.6, fg));
            }
            None => {
                p.rect_filled(egui::Rect::from_center_size(r.center(), vec2(8.0, 2.0)), 1.0, fg);
            }
        }
    } else {
        let fill = if resp.is_pointer_button_down_on() {
            c.subtle_pressed
        } else if resp.hovered() && enabled {
            c.subtle_hover
        } else {
            c.surface_field
        };
        p.rect_filled(r, RADIUS_SM, fill);
        let edge = if enabled { c.stroke_field } else { c.text_disabled };
        p.rect_stroke(r, RADIUS_SM, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    }
}

/// Một mục để chọn trong danh sách / popup (thay `ui.selectable_label`): cao 28, lề 8, bo 6,
/// không viền; rê `subtle_hover`, đang chọn `subtle_selected` + viên accent 3 × 16 bên trái.
/// Trong bố cục dọc thì rộng hết hàng, trong hàng ngang thì vừa chữ.
pub fn option(ui: &mut Ui, selected: bool, text: impl Into<WidgetText>) -> Response {
    let g = text.into().into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let text_w = g.size().x + 2.0 * SPACE_8;
    let w = if ui.layout().is_vertical() { ui.available_width().max(text_w) } else { text_w };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, tokens::ROW_H), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, g.text()));
    if ui.is_rect_visible(rect) {
        if let Some(f) = crate::icons::subtle_fill(ui, &resp, selected) {
            ui.painter().rect_filled(rect, tokens::RADIUS_MD, f);
        }
        if selected && ui.layout().is_vertical() {
            tokens::paint_selection_pill(ui, rect);
        }
        let c = tokens::colors(ui.visuals());
        let fg = if !ui.is_enabled() {
            c.text_disabled
        } else if selected {
            c.text_strong
        } else {
            c.text_primary
        };
        ui.painter().galley_with_override_text_color(pos2(rect.min.x + SPACE_8, rect.center().y - g.size().y / 2.0), g, fg);
        if resp.has_focus() {
            tokens::paint_focus(ui, rect, tokens::RADIUS_MD);
        }
    }
    resp
}

/// [`option`] gắn với một giá trị (thay `ui.selectable_value`).
pub fn option_value<V: PartialEq>(ui: &mut Ui, current: &mut V, value: V, text: impl Into<WidgetText>) -> Response {
    let mut resp = option(ui, *current == value, text);
    if resp.clicked() && *current != value {
        *current = value;
        resp.mark_changed();
    }
    resp
}
