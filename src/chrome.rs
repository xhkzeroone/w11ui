//! Khung cửa sổ tự vẽ (client-side decorations) kiểu Windows 11:
//! thanh tiêu đề có thể chứa tab, vùng trống để kéo, double-click để phóng to,
//! ba nút Minimize / Maximize / Close theo màu theme, và kéo cạnh để đổi kích thước.

use egui::{vec2, Color32, CursorIcon, Rect, ResizeDirection, Sense, Stroke, Ui, ViewportCommand};
use rust_i18n::t;

use crate::icons::{self, Icon};
use crate::style;

pub const BAR_HEIGHT: f32 = 40.0;
pub const CONTROL_WIDTH: f32 = 46.0;
/// Breeze (cỡ nút mặc định): nút tròn 18 px, cách nhau 4 px, lề cạnh cửa sổ 6 px.
const BREEZE_BTN: f32 = 18.0;
const BREEZE_SLOT: f32 = BREEZE_BTN + 4.0;
const BREEZE_MARGIN: f32 = 6.0;

// ---------------------------------------------------------------------------------------------
// Theo window decoration của KDE (kwinrc): thứ tự nút, nút nằm trái hay phải, kiểu vẽ.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Minimize,
    Maximize,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonStyle {
    /// Ô chữ nhật 46 px, hover xám, Close hover đỏ (Windows 11)
    Windows,
    /// Ký hiệu mảnh, hover thành vòng tròn đầy, Close hover tròn đỏ (Breeze của KDE)
    Breeze,
}

#[derive(Clone, Debug)]
pub struct Decoration {
    pub left: Vec<Button>,
    pub right: Vec<Button>,
    pub style: ButtonStyle,
}

impl Decoration {
    fn slot(&self) -> f32 {
        match self.style {
            ButtonStyle::Windows => CONTROL_WIDTH,
            ButtonStyle::Breeze => BREEZE_SLOT,
        }
    }
    pub fn left_width(&self) -> f32 {
        if self.left.is_empty() { 0.0 } else { self.left.len() as f32 * self.slot() + if self.style == ButtonStyle::Breeze { BREEZE_MARGIN + 8.0 } else { 8.0 } }
    }
    pub fn right_width(&self) -> f32 {
        if self.right.is_empty() { 0.0 } else { self.right.len() as f32 * self.slot() + if self.style == ButtonStyle::Breeze { BREEZE_MARGIN } else { 0.0 } }
    }
}

fn parse_buttons(s: &str) -> Vec<Button> {
    // Mã nút của KWin: I = thu nhỏ, A = phóng to, X = đóng (các nút khác chưa hỗ trợ)
    s.chars()
        .filter_map(|c| match c {
            'I' => Some(Button::Minimize),
            'A' => Some(Button::Maximize),
            'X' => Some(Button::Close),
            _ => None,
        })
        .collect()
}

fn read_kwinrc() -> Option<Decoration> {
    let path = crate::xdg::config_home().join("kwinrc");
    let text = std::fs::read_to_string(path).ok();
    let in_kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
    if text.is_none() && !in_kde {
        return None;
    }
    let (mut left, mut right, mut lib) = (None, None, None);
    let mut in_group = false;
    for l in text.as_deref().unwrap_or("").lines() {
        let l = l.trim();
        if l.starts_with('[') {
            in_group = l == "[org.kde.kdecoration2]";
            continue;
        }
        if !in_group {
            continue;
        }
        if let Some((k, v)) = l.split_once('=') {
            match k {
                "ButtonsOnLeft" => left = Some(v.to_string()),
                "ButtonsOnRight" => right = Some(v.to_string()),
                "library" => lib = Some(v.to_string()),
                _ => {}
            }
        }
    }
    // Mặc định của KWin: trái "MS", phải "HIAX"
    let left = parse_buttons(left.as_deref().unwrap_or("MS"));
    let right = parse_buttons(right.as_deref().unwrap_or("HIAX"));
    let style = if lib.as_deref().unwrap_or("org.kde.breeze") == "org.kde.breeze" { ButtonStyle::Breeze } else { ButtonStyle::Windows };
    Some(Decoration { left, right, style })
}

static DECO: std::sync::RwLock<Option<std::sync::Arc<Decoration>>> = std::sync::RwLock::new(None);

fn load_decoration() -> Decoration {
    read_kwinrc().unwrap_or(Decoration {
        left: vec![],
        right: vec![Button::Minimize, Button::Maximize, Button::Close],
        style: ButtonStyle::Windows,
    })
}

/// Decoration hiện tại: theo KDE nếu có, không thì kiểu Windows 11 (3 nút bên phải).
pub fn decoration() -> std::sync::Arc<Decoration> {
    if let Some(d) = DECO.read().unwrap().clone() {
        return d;
    }
    let d = std::sync::Arc::new(load_decoration());
    *DECO.write().unwrap() = Some(d.clone());
    d
}

/// Đọc lại decoration (khi kwinrc đổi).
pub fn reload_decoration() {
    *DECO.write().unwrap() = Some(std::sync::Arc::new(load_decoration()));
}

/// Chiều rộng các nút điều khiển bên phải.
pub fn controls_width() -> f32 {
    decoration().right_width()
}

/// Mở menu cửa sổ của KWin (như Alt+F3) cho cửa sổ đang được chọn.
pub fn show_window_menu() {
    std::thread::spawn(|| {
        let Ok(c) = zbus::blocking::Connection::session() else { return };
        let _ = c.call_method(
            Some("org.kde.kglobalaccel"),
            "/component/kwin",
            Some("org.kde.kglobalaccel.Component"),
            "invokeShortcut",
            &("Window Operations Menu",),
        );
    });
}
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
                let deco = decoration();
                if !deco.left.is_empty() {
                    ui.add_space(if deco.style == ButtonStyle::Breeze { BREEZE_MARGIN } else { 0.0 });
                    buttons(ui, &deco.left, deco.style);
                    ui.add_space(8.0);
                }
                ui.add_space(6.0);
                let r = contents(ui);
                let drag_w = ui.available_width() - deco.right_width();
                if drag_w > 0.0 {
                    let drag = ui.allocate_response(vec2(drag_w, BAR_HEIGHT), Sense::click_and_drag());
                    if drag.double_clicked() {
                        toggle_maximize(ui.ctx());
                    } else if drag.drag_started_by(egui::PointerButton::Primary) {
                        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                    } else if drag.secondary_clicked() {
                        show_window_menu();
                    }
                }
                buttons(ui, &deco.right, deco.style);
                if deco.style == ButtonStyle::Breeze && !deco.right.is_empty() {
                    ui.add_space(BREEZE_MARGIN);
                }
                r
            })
            .inner
        })
        .inner
}

/// Thanh trạng thái dưới cùng, chung mọi app: cao [`crate::tokens::STATUSBAR_H`], nền `title_fill`,
/// vạch trên, lề trái/phải 12, chữ nhỏ, nhóm cách 12. Control bên trong cao 24 (`interact_size`),
/// nên nền hover / chọn không chạm mép trên dưới. Nút icon: [`icons::status_button`].
pub fn status_bar<R>(ui: &mut Ui, id: impl egui::AsIdSalt, add: impl FnOnce(&mut Ui) -> R) -> R {
    use crate::tokens as tk;
    egui::Panel::bottom(id)
        .exact_size(tk::STATUSBAR_H)
        .resizable(false)
        // 2 under: the window's 1 px border sits inside the bar, so 24-high controls end up 4 from the
        // line above and 4 from the border (measured)
        .frame(egui::Frame::new().fill(style::title_fill(ui.visuals())).inner_margin(egui::Margin { bottom: 2, ..tk::margin_status() }))
        .show_separator_line(true)
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = tk::SPACE_12;
                ui.spacing_mut().interact_size.y = tk::CONTROL_H_COMPACT;
                ui.spacing_mut().button_padding.y = 2.0;
                ui.style_mut().override_text_style = Some(egui::TextStyle::Small);
                // text buttons (encoding, line ends…) are Subtle like the icon buttons: no frame,
                // ground only on hover / press / open
                let c = tk::colors(ui.visuals());
                let w = &mut ui.visuals_mut().widgets;
                w.inactive.weak_bg_fill = Color32::TRANSPARENT;
                w.inactive.bg_stroke = Stroke::NONE;
                w.hovered.weak_bg_fill = c.subtle_hover;
                w.hovered.bg_stroke = Stroke::NONE;
                w.active.weak_bg_fill = c.subtle_pressed;
                w.active.bg_stroke = Stroke::NONE;
                w.open.weak_bg_fill = c.subtle_selected;
                w.open.bg_stroke = Stroke::NONE;
                for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                    v.corner_radius = egui::CornerRadius::same(tk::RADIUS_SM as u8);
                    v.expansion = 0.0;
                }
                add(ui)
            })
            .inner
        })
        .inner
}

/// Thanh tiêu đề đơn giản chỉ có chữ (cho app không dùng tab).
pub fn simple_title_bar(ui: &mut Ui, id: &str, title: &str) {
    title_bar(ui, id, |ui| {
        ui.add_space(6.0);
        let focused = ui.ctx().input(|i| i.viewport().focused.unwrap_or(true));
        let c = crate::tokens::colors(ui.visuals());
        title_text(ui, title, if focused { c.text_primary } else { c.text_secondary });
    });
}

/// Thanh tiêu đề có lệnh, cho app **không có tab** (trình phát, app một trang): một hàng thay cho
/// title bar + toolbar. Từ trái: [nút cửa sổ bên trái] · 6 · `leading` (vd. ← Quay lại) · tiêu đề
/// · `commands` (vd. Mở ▾) · vùng kéo (≥ 48) · `trailing` (vẽ **phải sang trái**: nút cuối cùng
/// bên phải vẽ trước) · nút cửa sổ. Nút cao 30, cách nhau 2 (`icons::button`,
/// `icons::text_button_compact`); vạch 1 px `stroke-divider` dưới thanh. App không tab không
/// hiện menu trong cửa sổ: lệnh dùng nhiều nằm ở đây, còn lại trong ⋯ / Cài đặt; Global Menu
/// của Plasma vẫn có đủ. Thiếu chỗ thì app tự cho nút bỏ chữ (`compact`, xem
/// [`title_bar_room`]).
pub fn command_title_bar(
    ui: &mut Ui,
    id: &str,
    title: &str,
    leading: impl FnOnce(&mut Ui),
    commands: impl FnOnce(&mut Ui),
    trailing: impl FnOnce(&mut Ui),
) {
    let fill = style::title_fill(ui.visuals());
    egui::Panel::top(id)
        .frame(egui::Frame::new().fill(fill))
        .show_separator_line(true)
        .exact_size(BAR_HEIGHT)
        .show(ui, |ui| {
            let w = ui.available_width();
            ui.allocate_ui_with_layout(vec2(w, BAR_HEIGHT), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let deco = decoration();
                if !deco.left.is_empty() {
                    ui.add_space(if deco.style == ButtonStyle::Breeze { BREEZE_MARGIN } else { 0.0 });
                    buttons(ui, &deco.left, deco.style);
                    ui.add_space(8.0);
                }
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing.x = crate::tokens::SPACE_2;
                leading(ui);
                ui.add_space(crate::tokens::SPACE_8);
                let focused = ui.ctx().input(|i| i.viewport().focused.unwrap_or(true));
                let c = crate::tokens::colors(ui.visuals());
                title_text(ui, title, if focused { c.text_primary } else { c.text_secondary });
                ui.add_space(crate::tokens::SPACE_12);
                commands(ui);
                let rest = (ui.available_width() - deco.right_width()).max(0.0);
                ui.allocate_ui_with_layout(vec2(rest, BAR_HEIGHT), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = crate::tokens::SPACE_2;
                    // 4 before the window buttons; with none on the right (all on the left), 12
                    // from the window's edge, as a toolbar
                    let edge = if deco.right.is_empty() { crate::tokens::SPACE_12 - crate::tokens::SPACE_2 } else { crate::tokens::SPACE_4 };
                    ui.add_space(edge);
                    trailing(ui);
                    let drag_w = ui.available_width();
                    if drag_w > 0.0 {
                        let drag = ui.allocate_response(vec2(drag_w, BAR_HEIGHT), Sense::click_and_drag());
                        if drag.double_clicked() {
                            toggle_maximize(ui.ctx());
                        } else if drag.drag_started_by(egui::PointerButton::Primary) {
                            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                        } else if drag.secondary_clicked() {
                            show_window_menu();
                        }
                    }
                });
                ui.spacing_mut().item_spacing.x = 0.0;
                buttons(ui, &deco.right, deco.style);
                if deco.style == ButtonStyle::Breeze && !deco.right.is_empty() {
                    ui.add_space(BREEZE_MARGIN);
                }
            });
        });
}

/// Chỗ cho lệnh trong [`command_title_bar`]: bề rộng cửa sổ trừ nút cửa sổ, tiêu đề và vùng kéo
/// tối thiểu 48. App so với tổng bề rộng nút của nó để chọn `compact` (nút chỉ icon).
pub fn title_bar_room(ctx: &egui::Context, title: &str) -> f32 {
    let font = egui::FontId::proportional(crate::tokens::TEXT_SMALL);
    let tw = ctx.fonts_mut(|f| f.layout_no_wrap(title.to_string(), font, Color32::WHITE).size().x);
    let d = decoration();
    let left = if d.left.is_empty() { 0.0 } else { d.left.len() as f32 * d.slot() + 8.0 };
    ctx.content_rect().width() - d.right_width() - left - 6.0 - tw - 8.0 - 12.0 - 48.0
}

/// Chữ tiêu đề cửa sổ (TEXT_SMALL), nằm giữa chiều cao thanh tiêu đề.
fn title_text(ui: &mut Ui, title: &str, color: Color32) {
    let font = egui::FontId::proportional(crate::tokens::TEXT_SMALL);
    let w = ui.painter().layout_no_wrap(title.to_string(), font.clone(), color).size().x;
    ui.add_sized(vec2(w, BAR_HEIGHT), egui::Label::new(egui::RichText::new(title).font(font).color(color)).selectable(false));
}

pub fn is_maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

pub fn toggle_maximize(ctx: &egui::Context) {
    let m = is_maximized(ctx);
    ctx.send_viewport_cmd(ViewportCommand::Maximized(!m));
}

/// Các nút điều khiển theo decoration hiện tại (bên phải).
pub fn window_controls(ui: &mut Ui) {
    let d = decoration();
    buttons(ui, &d.right, d.style);
}

fn buttons(ui: &mut Ui, list: &[Button], style: ButtonStyle) {
    let ctx = ui.ctx().clone();
    let maximized = is_maximized(&ctx);
    let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
    let w = match style {
        ButtonStyle::Windows => CONTROL_WIDTH,
        ButtonStyle::Breeze => BREEZE_SLOT,
    };
    for &b in list {
        let tip = match b {
            Button::Minimize => t!("w11ui.minimize"),
            Button::Maximize if maximized => t!("w11ui.restore"),
            Button::Maximize => t!("w11ui.maximize"),
            Button::Close => t!("w11ui.close"),
        };
        let (rect, resp) = ui.allocate_exact_size(vec2(w, BAR_HEIGHT), Sense::click());
        let hot = resp.hovered() || resp.is_pointer_button_down_on();
        let down = resp.is_pointer_button_down_on();
        let mut col = if focused { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
        match style {
            ButtonStyle::Windows => {
                if hot {
                    if b == Button::Close {
                        let red = if down { CLOSE_RED.gamma_multiply(0.85) } else { CLOSE_RED };
                        ui.painter().rect_filled(rect, 0.0, red);
                        col = Color32::WHITE;
                    } else {
                        ui.painter().rect_filled(rect, 0.0, ui.visuals().widgets.hovered.weak_bg_fill);
                    }
                }
                let glyph = Rect::from_center_size(rect.center(), vec2(10.0, 10.0));
                match b {
                    Button::Close => {
                        ui.painter().line_segment([glyph.left_top(), glyph.right_bottom()], Stroke::new(1.0, col));
                        ui.painter().line_segment([glyph.right_top(), glyph.left_bottom()], Stroke::new(1.0, col));
                    }
                    Button::Minimize => icons::paint(ui.painter(), glyph, Icon::Minimize, col),
                    Button::Maximize => icons::paint(ui.painter(), glyph, if maximized { Icon::Restore } else { Icon::Maximize }, col),
                }
            }
            ButtonStyle::Breeze => paint_breeze(ui, rect, b, maximized, hot, down, col),
        }
        let resp = resp.on_hover_text(tip.as_ref());
        if resp.clicked() {
            match b {
                Button::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                Button::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
                Button::Maximize => toggle_maximize(&ctx),
            }
        }
    }
}

/// Nút kiểu Breeze: ký hiệu nét 1.5 px (v, ^, ◇, ✕); rê chuột thì hiện vòng tròn đầy
/// màu chữ (ký hiệu đổi sang màu nền), nút Đóng thì vòng tròn đỏ.
fn paint_breeze(ui: &Ui, rect: Rect, b: Button, maximized: bool, hot: bool, down: bool, col: Color32) {
    const BREEZE_RED: Color32 = Color32::from_rgb(0xDA, 0x44, 0x53);
    let p = ui.painter();
    // Breeze vẽ trong lưới 18×18 rồi phóng theo cỡ nút; toạ độ dưới đây lấy từ breezebutton.cpp
    let box_ = Rect::from_center_size(rect.center(), vec2(BREEZE_BTN, BREEZE_BTN));
    let k = BREEZE_BTN / 18.0;
    let at = |x: f32, y: f32| box_.min + vec2(x * k, y * k);
    let mut fg = col;
    if hot {
        let fill = if b == Button::Close { BREEZE_RED } else { col };
        let fill = if down { fill.gamma_multiply(0.75) } else { fill };
        p.circle_filled(box_.center(), BREEZE_BTN / 2.0, fill);
        fg = if b == Button::Close { Color32::WHITE } else { ui.visuals().panel_fill };
    }
    let s = Stroke::new(1.15 * k, fg);
    match b {
        Button::Minimize => {
            p.line(vec![at(4.0, 7.0), at(9.0, 12.0), at(14.0, 7.0)], s);
        }
        Button::Maximize if maximized => {
            p.add(egui::Shape::closed_line(vec![at(4.5, 9.0), at(9.0, 4.5), at(13.5, 9.0), at(9.0, 13.5)], s));
        }
        Button::Maximize => {
            p.line(vec![at(4.0, 11.0), at(9.0, 6.0), at(14.0, 11.0)], s);
        }
        Button::Close => {
            p.line_segment([at(5.0, 5.0), at(13.0, 13.0)], s);
            p.line_segment([at(13.0, 5.0), at(5.0, 13.0)], s);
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

/// Cửa sổ phụ thật (một viewport riêng) cho các hộp thoại như Giới thiệu, Phím tắt, Thuộc tính,
/// với khung tự vẽ như cửa sổ chính: thanh trên chỉ có nút Đóng (không chữ tiêu đề; `title` là tên
/// cửa sổ cho thanh tác vụ / Alt+Tab), viền 1 px, kéo thanh tiêu đề để dời, kéo cạnh để đổi cỡ. Gọi mỗi khung hình khi
/// hộp thoại đang mở; trả `false` khi người dùng đóng nó (nút Đóng, hoặc Esc).
pub fn dialog_window(ctx: &egui::Context, id: &str, title: &str, size: [f32; 2], mut add: impl FnMut(&mut Ui)) -> bool {
    let vid = egui::ViewportId::from_hash_of(("w11ui_dialog", id));
    let builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size([size[0], size[1] + BAR_HEIGHT])
        .with_min_inner_size([size[0].min(260.0), size[1].min(160.0) + BAR_HEIGHT])
        .with_decorations(false);
    ctx.show_viewport_immediate(vid, builder, |ui, _class| {
        dialog_title_bar(ui);
        // Dialog: lề trong 16 (design language, **Dialog**)
        let frame = egui::Frame::new()
            .fill(ui.visuals().panel_fill)
            .inner_margin(crate::tokens::margin_dialog());
        egui::CentralPanel::default().frame(frame).show(ui, |ui| add(ui));
        window_frame(ui);
        !ui.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape))
    })
}

/// Thanh trên của hộp thoại: vùng kéo và một nút Đóng theo kiểu nút của decoration hiện tại.
fn dialog_title_bar(ui: &mut Ui) {
    egui::Panel::top("w11ui_dialog_title")
        .frame(egui::Frame::new().fill(style::title_fill(ui.visuals())))
        .show_separator_line(false)
        .exact_size(BAR_HEIGHT)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let style = decoration().style;
                let close_w = match style {
                    ButtonStyle::Windows => CONTROL_WIDTH,
                    ButtonStyle::Breeze => BREEZE_SLOT + BREEZE_MARGIN,
                };
                let drag_w = ui.available_width() - close_w;
                if drag_w > 0.0 {
                    let drag = ui.allocate_response(vec2(drag_w, BAR_HEIGHT), Sense::click_and_drag());
                    if drag.drag_started_by(egui::PointerButton::Primary) {
                        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                }
                buttons(ui, &[Button::Close], style);
                if style == ButtonStyle::Breeze {
                    ui.add_space(BREEZE_MARGIN);
                }
            });
        });
}

/// Thân hộp thoại (design language, **Dialog**): nội dung từ trên xuống, hàng nút **bám đáy phải**
/// (cách lề dưới 16, cách nội dung ≥ 16, nút cách nhau 8). `buttons` nhận ui `right_to_left`:
/// thêm **Huỷ trước** (nằm phải cùng), rồi nút chính.
pub fn dialog_body(ui: &mut Ui, content: impl FnOnce(&mut Ui), buttons: impl FnOnce(&mut Ui)) {
    use crate::tokens::{CONTROL_H, SPACE_16, SPACE_8};
    let w = ui.available_width();
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Max), |ui| {
        ui.allocate_ui_with_layout(egui::vec2(w, CONTROL_H), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            buttons(ui);
        });
        ui.add_space(SPACE_16 - ui.spacing().item_spacing.y);
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(w);
            content(ui);
        });
    });
}

/// Hàng nút ở đáy phải của hộp thoại (design language, **Dialog**): cách nội dung 16, nút
/// cách nhau 8. `add` nhận ui `right_to_left`: thêm **Huỷ trước** (nằm phải cùng), rồi nút chính.
pub fn dialog_buttons(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(crate::tokens::SPACE_16);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = crate::tokens::SPACE_8;
        add(ui);
    });
}

/// Nội dung của một panel kéo giãn được (`Panel::left/right(..).resizable(true)`): độ rộng là độ
/// rộng mặc định hoặc độ rộng người dùng kéo, nội dung không bao giờ đẩy panel rộng ra. Nội dung
/// quá khổ bị cắt ở mép (nên tự xuống dòng hoặc cuộn).
///
/// Không có nó, egui nới panel cho vừa nội dung và nhớ độ rộng đó; nội dung đặt độ rộng theo chỗ
/// trống mà cộng lề sai vài px (vd. `set_width(available - 12)` trong `Frame::group`, lề thật 14)
/// làm panel rộng thêm vài px mỗi khung hình tới khi chạm `size_range`.
pub fn contain<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    add(&mut contained(ui))
}

/// Như [`contain`], dạng một dòng ở đầu panel: `let ui = &mut w11ui::chrome::contained(ui);`.
/// Chiếm trước toàn bộ chỗ của panel rồi trả Ui con vẽ trong đó (bị cắt ở mép).
pub fn contained(ui: &mut egui::Ui) -> egui::Ui {
    let rect = ui.available_rect_before_wrap();
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(*ui.layout()));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    ui.advance_cursor_after_rect(rect);
    child
}
