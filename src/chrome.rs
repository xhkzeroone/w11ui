//! Khung cửa sổ tự vẽ (client-side decorations) kiểu Windows 11:
//! thanh tiêu đề có thể chứa tab, vùng trống để kéo, double-click để phóng to,
//! ba nút Minimize / Maximize / Close theo màu theme, và kéo cạnh để đổi kích thước.

use egui::{vec2, Color32, CursorIcon, Rect, ResizeDirection, Sense, Stroke, Ui, ViewportCommand};
use rust_i18n::t;

use crate::icons::{self, Icon};
use crate::style;

pub const BAR_HEIGHT: f32 = 40.0;
pub const CONTROL_WIDTH: f32 = 46.0;
/// Tổng chiều rộng 3 nút điều khiển cửa sổ.
pub const CONTROLS_WIDTH: f32 = CONTROL_WIDTH * 3.0;
const RESIZE_MARGIN: f32 = 6.0;
const CLOSE_RED: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);

/// `NativeOptions` với khung cửa sổ hệ thống đã tắt.
pub fn native_options(title: &str, app_id: &str, size: [f32; 2]) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_app_id(app_id)
            .with_inner_size(size)
            .with_min_inner_size([560.0, 360.0])
            .with_decorations(false),
        ..Default::default()
    }
}

/// Vẽ thanh tiêu đề ở trên cùng. `contents` vẽ phần bên trái (tab, tiêu đề, nút...);
/// phần còn lại thành vùng kéo cửa sổ, ba nút điều khiển nằm sát phải.
pub fn title_bar<R>(ui: &mut Ui, id: &str, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let fill = style::title_fill(ui.visuals());
    egui::Panel::top(id)
        .frame(egui::Frame::new().fill(fill))
        .show_separator_line(false)
        .exact_size(BAR_HEIGHT)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(6.0);
                let r = contents(ui);
                let drag_w = ui.available_width() - CONTROLS_WIDTH;
                if drag_w > 0.0 {
                    let drag = ui.allocate_response(vec2(drag_w, BAR_HEIGHT), Sense::click_and_drag());
                    if drag.double_clicked() {
                        toggle_maximize(ui.ctx());
                    } else if drag.drag_started_by(egui::PointerButton::Primary) {
                        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                }
                window_controls(ui);
                r
            })
            .inner
        })
        .inner
}

/// Thanh tiêu đề đơn giản chỉ có chữ (cho app không dùng tab).
pub fn simple_title_bar(ui: &mut Ui, id: &str, title: &str) {
    title_bar(ui, id, |ui| {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(title).size(12.5));
    });
}

pub fn is_maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

pub fn toggle_maximize(ctx: &egui::Context) {
    let m = is_maximized(ctx);
    ctx.send_viewport_cmd(ViewportCommand::Maximized(!m));
}

/// Ba nút Minimize / Maximize(Restore) / Close.
pub fn window_controls(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let maximized = is_maximized(&ctx);
    let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
    let items = [
        (Icon::Minimize, t!("w11ui.minimize")),
        (if maximized { Icon::Restore } else { Icon::Maximize }, if maximized { t!("w11ui.restore") } else { t!("w11ui.maximize") }),
        (Icon::Close, t!("w11ui.close")),
    ];
    for (icon, tip) in items {
        let (rect, resp) = ui.allocate_exact_size(vec2(CONTROL_WIDTH, BAR_HEIGHT), Sense::click());
        let hot = resp.hovered() || resp.is_pointer_button_down_on();
        let mut col = ui.visuals().text_color();
        if !focused {
            col = ui.visuals().weak_text_color();
        }
        if hot {
            if icon == Icon::Close {
                let red = if resp.is_pointer_button_down_on() { CLOSE_RED.gamma_multiply(0.85) } else { CLOSE_RED };
                ui.painter().rect_filled(rect, 0.0, red);
                col = Color32::WHITE;
            } else {
                ui.painter().rect_filled(rect, 0.0, ui.visuals().widgets.hovered.weak_bg_fill);
            }
        }
        let glyph = Rect::from_center_size(rect.center(), vec2(10.0, 10.0));
        if icon == Icon::Close {
            ui.painter().line_segment([glyph.left_top(), glyph.right_bottom()], Stroke::new(1.0, col));
            ui.painter().line_segment([glyph.right_top(), glyph.left_bottom()], Stroke::new(1.0, col));
        } else {
            icons::paint(ui.painter(), glyph, icon, col);
        }
        let resp = resp.on_hover_text(tip.as_ref());
        if resp.clicked() {
            match icon {
                Icon::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                Icon::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
                _ => toggle_maximize(&ctx),
            }
        }
    }
}

/// Cho phép kéo các cạnh/góc cửa sổ để đổi kích thước, và vẽ viền mảnh.
/// Gọi ở CUỐI hàm `ui()` để con trỏ đổi hình không bị widget khác ghi đè.
pub fn window_frame(ui: &Ui) {
    let ctx = ui.ctx();
    if is_maximized(ctx) || ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let rect = ctx.content_rect();
    // Viền 1px
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("w11ui_border")));
    let border = ui.visuals().widgets.noninteractive.bg_stroke.color;
    painter.rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.0, border), egui::StrokeKind::Inside);

    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let m = RESIZE_MARGIN;
    let (l, r) = (pos.x - rect.min.x < m, rect.max.x - pos.x < m);
    let (t, b) = (pos.y - rect.min.y < m, rect.max.y - pos.y < m);
    let dir = match (l, r, t, b) {
        (true, _, true, _) => ResizeDirection::NorthWest,
        (_, true, true, _) => ResizeDirection::NorthEast,
        (true, _, _, true) => ResizeDirection::SouthWest,
        (_, true, _, true) => ResizeDirection::SouthEast,
        (true, ..) => ResizeDirection::West,
        (_, true, ..) => ResizeDirection::East,
        (_, _, true, _) => ResizeDirection::North,
        (_, _, _, true) => ResizeDirection::South,
        _ => return,
    };
    ctx.set_cursor_icon(match dir {
        ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
        ResizeDirection::East | ResizeDirection::West => CursorIcon::ResizeHorizontal,
        ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
        ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}
