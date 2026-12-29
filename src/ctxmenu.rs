//! Menu chuột phải kiểu Windows 11: bo góc, bóng đổ, hàng nút icon ở trên cùng,
//! mỗi mục có icon bên trái và phím tắt mờ bên phải.
//!
//! Dùng bên trong `Response::context_menu` (hoặc menu bất kỳ của egui):
//! ```ignore
//! resp.context_menu(|ui| {
//!     w11ui::ctxmenu::begin(ui);
//!     if let Some(i) = w11ui::ctxmenu::icon_bar(ui, &[(Icon::Cut, "Cut", true), (Icon::Copy, "Copy", true)]) { .. }
//!     if w11ui::ctxmenu::item(ui, Some(Icon::Open), "Open", "Enter", true).clicked() { ui.close(); }
//! });
//! ```

use crate::icons::{self, Icon};
use egui::{pos2, vec2, Align2, Color32, Rect, Response, Sense, Stroke, Ui};

const ROW_H: f32 = 30.0;
const ICON_X: f32 = 12.0;
const TEXT_X: f32 = 40.0;
/// Độ rộng menu như Windows 11: tối thiểu / tối đa.
pub const MIN_W: f32 = 250.0;
pub const MAX_W: f32 = 350.0;

/// Khung menu cho menu tự mở (vd. `egui::Area` tại vị trí chuột): khung menu của theme, bố cục
/// `top_down_justified` như popup của egui (hàng và vạch ngăn giãn đủ bề rộng), rồi [`begin`].
/// Menu mở bằng `Response::context_menu` / `Popup::menu` đã có sẵn những thứ này.
pub fn panel<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::menu(ui.style())
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                begin(ui);
                add(ui)
            })
            .inner
        })
        .inner
}

/// Gọi đầu tiên trong nội dung menu: độ rộng tối thiểu và khoảng cách giữa các mục.
pub fn begin(ui: &mut Ui) {
    ui.set_min_width(MIN_W);
    ui.set_max_width(MAX_W);
    ui.spacing_mut().item_spacing.y = 1.0;
}

fn text_color(ui: &Ui, enabled: bool) -> Color32 {
    if enabled { ui.visuals().text_color() } else { ui.visuals().weak_text_color().gamma_multiply(0.6) }
}

fn hover_fill(ui: &Ui) -> Color32 {
    crate::tokens::colors(ui.visuals()).subtle_hover
}

/// Một hàng menu tự vẽ. `paint_icon` vẽ vào ô 16×16 bên trái; `arrow` vẽ mũi tên menu con.
pub fn row(ui: &mut Ui, paint_icon: Option<&dyn Fn(&Ui, Rect, Color32)>, text: &str, shortcut: &str, enabled: bool, arrow: bool, open: bool) -> Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let tw = ui.painter().layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE).size().x;
    let sw = if shortcut.is_empty() { 0.0 } else { ui.painter().layout_no_wrap(shortcut.to_string(), font.clone(), Color32::WHITE).size().x + 28.0 };
    let tail = sw + if arrow { 30.0 } else { 16.0 };
    let want = (TEXT_X + tw + tail).min(MAX_W);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    // Bố cục menu của egui là "justified": hàng giãn theo hàng rộng nhất, menu không rộng hơn cần
    let resp = ui.allocate_response(vec2(want, ROW_H), sense);
    let rect = resp.rect;
    if ui.is_rect_visible(rect) {
        if enabled && (resp.hovered() || open) {
            ui.painter().rect_filled(rect, 4.0, hover_fill(ui));
        }
        let col = text_color(ui, enabled);
        if let Some(f) = paint_icon {
            let ir = Rect::from_center_size(pos2(rect.min.x + ICON_X + 8.0, rect.center().y), vec2(16.0, 16.0));
            f(ui, ir, col);
        }
        // Chữ dài quá thì cắt và thêm "…", chừa chỗ cho phím tắt / mũi tên
        let room = (rect.width() - TEXT_X - tail).max(20.0);
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font.clone(), col);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let g = ui.painter().layout_job(job);
        ui.painter().galley(pos2(rect.min.x + TEXT_X, rect.center().y - g.size().y / 2.0), g, col);
        let mut right = rect.max.x - 12.0;
        if arrow {
            let ar = Rect::from_center_size(pos2(right - 5.0, rect.center().y), vec2(10.0, 10.0));
            icons::paint(ui.painter(), ar, Icon::ChevronRight, col);
            right -= 18.0;
        }
        if !shortcut.is_empty() {
            ui.painter().text(pos2(right, rect.center().y), Align2::RIGHT_CENTER, shortcut, font, ui.visuals().weak_text_color());
        }
    }
    resp
}

/// Icon của mục menu: hai màu như Windows 11 ([`icons::paint_color`]), mục bị tắt thì một màu mờ.
fn line_icon(icon: Icon, enabled: bool) -> impl Fn(&Ui, Rect, Color32) {
    move |ui: &Ui, r: Rect, c: Color32| {
        if enabled {
            icons::paint_color(ui.painter(), r, icon, c, ui.visuals().dark_mode)
        } else {
            icons::paint(ui.painter(), r, icon, c)
        }
    }
}

/// Mục menu có icon nét (hoặc không icon). Bấm thì menu KHÔNG tự đóng: gọi `ui.close()` nếu muốn.
pub fn item(ui: &mut Ui, icon: Option<Icon>, text: &str, shortcut: &str, enabled: bool) -> Response {
    match icon {
        Some(i) => row(ui, Some(&line_icon(i, enabled)), text, shortcut, enabled, false, false),
        None => row(ui, None, text, shortcut, enabled, false, false),
    }
}

/// Mục menu có icon, kiểu radio như menu Xem / Sắp xếp của Windows 11: mục đang chọn có chấm
/// màu nhấn ở mép trái, trước icon.
pub fn check_icon(ui: &mut Ui, checked: bool, icon: Icon, text: &str, shortcut: &str) -> Response {
    let resp = item(ui, Some(icon), text, shortcut, true);
    if checked && ui.is_rect_visible(resp.rect) {
        let c = crate::tokens::colors(ui.visuals()).accent;
        ui.painter().circle_filled(pos2(resp.rect.min.x + 5.5, resp.rect.center().y), 3.0, c);
    }
    resp
}

/// Mục menu có dấu tích khi `checked` (thay cho checkbox/radio).
pub fn check(ui: &mut Ui, checked: bool, text: &str) -> Response {
    if checked { item(ui, Some(Icon::Check), text, "", true) } else { item(ui, None, text, "", true) }
}

/// Mục mở menu con (rê chuột vào là mở, như Windows).
pub fn submenu<R>(ui: &mut Ui, icon: Option<Icon>, text: &str, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    submenu_with(ui, icon.map(|i| Box::new(line_icon(i, true)) as Box<dyn Fn(&Ui, Rect, Color32)>), text, add)
}

/// Như [`submenu`] nhưng tự vẽ icon.
pub fn submenu_with<R>(ui: &mut Ui, icon: Option<Box<dyn Fn(&Ui, Rect, Color32)>>, text: &str, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let id = ui.next_auto_id();
    let open = egui::containers::menu::MenuState::from_ui(ui, |st, _| st.open_item == Some(egui::containers::menu::SubMenu::id_from_widget_id(id)));
    let resp = row(ui, icon.as_deref(), text, "", true, true, open);
    egui::containers::menu::SubMenu::new()
        .show(ui, &resp, |ui| {
            begin(ui);
            add(ui)
        })
        .map(|r| r.inner)
}

/// Đường kẻ mảnh giữa các nhóm.
pub fn separator(ui: &mut Ui) {
    let rect = ui.allocate_response(vec2(1.0, 9.0), Sense::hover()).rect;
    let c = if ui.visuals().dark_mode { Color32::from_white_alpha(22) } else { Color32::from_black_alpha(22) };
    ui.painter().hline(rect.x_range().shrink(4.0), rect.center().y, Stroke::new(1.0, c));
}

/// Hàng nút icon ở trên cùng (Cut, Copy, Rename, Delete…) như Windows 11.
/// Trả về chỉ số nút được bấm. Rê chuột hiện tên nút.
pub fn icon_bar(ui: &mut Ui, items: &[(Icon, &str, bool)]) -> Option<usize> {
    let mut clicked = None;
    let rect = ui.allocate_response(vec2(items.len() as f32 * 40.0, 40.0), Sense::hover()).rect;
    let w = rect.width();
    let n = items.len().max(1) as f32;
    let cell = 40.0f32.min(w / n);
    for (i, (icon, tip, enabled)) in items.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.min.x + i as f32 * cell, rect.min.y), vec2(cell, 40.0)).shrink(2.0);
        let sense = if *enabled { Sense::click() } else { Sense::hover() };
        let resp = ui.interact(r, ui.scope_id().with(("w11_iconbar", i)), sense).on_hover_text(*tip);
        if *enabled && resp.hovered() {
            ui.painter().rect_filled(r, 4.0, hover_fill(ui));
        }
        let ir = Rect::from_center_size(r.center(), vec2(16.0, 16.0));
        if *enabled {
            icons::paint_color(ui.painter(), ir, *icon, text_color(ui, true), ui.visuals().dark_mode);
        } else {
            icons::paint(ui.painter(), ir, *icon, text_color(ui, false));
        }
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    separator(ui);
    clicked
}
