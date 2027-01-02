//! Tokens của ngôn ngữ thiết kế W11: khoảng cách, cỡ, bo góc, chữ, màu theo theme.
//! App dùng các hằng số này thay cho số trần; giá trị khớp với tài liệu "W11 design language".
//!
//! ```ignore
//! use w11ui::tokens::{self, SPACE_8, RADIUS_MD};
//! let c = tokens::colors(ui.visuals());
//! ui.painter().rect_filled(rect, RADIUS_MD, c.subtle_hover);
//! ```

use egui::{Color32, CornerRadius, Rect, Shadow, Stroke, Ui, Visuals};

// ---------------------------------------------------------------------------------------------
// Khoảng cách: lưới 4 px; 2 và 6 chỉ dùng bên trong một control

pub const SPACE_2: f32 = 2.0;
pub const SPACE_4: f32 = 4.0;
pub const SPACE_6: f32 = 6.0;
pub const SPACE_8: f32 = 8.0;
pub const SPACE_12: f32 = 12.0;
pub const SPACE_16: f32 = 16.0;
pub const SPACE_24: f32 = 24.0;
pub const SPACE_32: f32 = 32.0;
pub const SPACE_48: f32 = 48.0;

/// Lề trái của toolbar, command bar, menubar (= thanh bên); lề phải là [`INSET_PANE`], xem [`margin_bar`].
pub const INSET_BAR: i8 = 8;
/// Lề trên/dưới của toolbar: 3 + 30 + 3 = 36.
pub const INSET_BAR_Y: i8 = 3;
/// Lề trái/phải thanh trạng thái.
pub const INSET_STATUS: i8 = 12;
/// Lề trong pane nội dung.
pub const INSET_PANE: i8 = 12;
/// Lề sidebar điều hướng.
pub const INSET_SIDEBAR: i8 = 8;
/// Lề hộp thoại.
pub const INSET_DIALOG: i8 = 16;
/// Lề trong menu / popup.
pub const INSET_FLYOUT: i8 = 6;
/// Nền hover / chọn của một hàng trong panel (trái, phải, dưới) lùi vào bấy nhiêu mỗi bên:
/// không bao giờ chạm mép panel hay đường kẻ ngăn. Panel không có lề riêng thì dùng [`row_fill_rect`].
pub const INSET_ROW: f32 = 4.0;

/// Ô để tô nền hover / chọn của hàng `rect`: lùi [`INSET_ROW`] hai bên, 1 trên dưới
/// (hai hàng chọn liền nhau vẫn tách nhau như Windows 11).
pub fn row_fill_rect(rect: Rect) -> Rect {
    rect.shrink2(egui::vec2(INSET_ROW, 1.0))
}
/// Lề ngang trong nút có chữ.
pub const PAD_BUTTON_X: f32 = 12.0;
/// Lề ngang trong ô nhập.
pub const PAD_FIELD_X: f32 = 8.0;
/// Mỗi cấp thụt của cây.
pub const INDENT_TREE: f32 = 16.0;

/// `Frame` lề cho từng vùng của khung.
///
/// Toolbar trải trên hai cột: đầu trái thẳng với thanh bên (8), đầu phải thẳng với pane (12),
/// để nút cuối của toolbar, của đầu pane và của hàng nhập cùng một mép phải.
pub fn margin_bar() -> egui::Margin {
    egui::Margin { left: INSET_SIDEBAR, right: INSET_PANE, top: INSET_BAR_Y, bottom: INSET_BAR_Y }
}
/// Toolbar của app không có thanh bên: 12 cả hai đầu, thẳng với pane.
pub fn margin_bar_single() -> egui::Margin {
    egui::Margin { left: INSET_PANE, right: INSET_PANE, top: INSET_BAR_Y, bottom: INSET_BAR_Y }
}
pub fn margin_status() -> egui::Margin {
    egui::Margin::symmetric(INSET_STATUS, 0)
}
pub fn margin_pane() -> egui::Margin {
    egui::Margin::same(INSET_PANE)
}
pub fn margin_sidebar() -> egui::Margin {
    egui::Margin::same(INSET_SIDEBAR)
}
pub fn margin_dialog() -> egui::Margin {
    egui::Margin::same(INSET_DIALOG)
}

// ---------------------------------------------------------------------------------------------
// Kích thước

pub const TITLEBAR_H: f32 = 40.0; // = chrome::BAR_HEIGHT
pub const TAB_H: f32 = 34.0;
/// Tab đang chọn, và mọi tab khi còn chia đều được: icon + tên + ×.
pub const TAB_W_MIN: f32 = 72.0;
/// Tab không chọn khi chật: chỉ còn icon. Chật hơn nữa thì dải tab cuộn.
pub const TAB_W_NARROW: f32 = 40.0;
pub const TAB_W_MAX: f32 = 240.0;
pub const WINDOW_BUTTON_W: f32 = 46.0; // = chrome::CONTROL_WIDTH
pub const TOOLBAR_H: f32 = 36.0;
/// Thanh trạng thái, mọi app một chiều cao. Nút trong thanh cao [`CONTROL_H_COMPACT`] (24), nên nền
/// hover / chọn cách mép trên và dưới 4: vạch trên 1 + 4 + 24 + 4 + viền cửa sổ 1 (xem
/// `chrome::status_bar`, `icons::status_button`).
pub const STATUSBAR_H: f32 = 34.0;
/// Nút, ô nhập, combo, segmented.
pub const CONTROL_H: f32 = 30.0;
/// Control trong hàng bảng, nút × nhỏ; cũng là vùng bấm tối thiểu.
pub const CONTROL_H_COMPACT: f32 = 24.0;
/// Nút chỉ có icon trong toolbar: 32 × 30.
pub const ICON_BUTTON_W: f32 = 32.0;
pub const ROW_H: f32 = 28.0;
pub const ROW_MENU_H: f32 = 30.0; // = ctxmenu ROW_H
pub const ROW_2LINE_H: f32 = 42.0;
pub const BUTTON_MIN_W: f32 = 96.0;
pub const SIDEBAR_W: f32 = 240.0;
pub const SIDEBAR_RANGE: std::ops::RangeInclusive<f32> = 160.0..=400.0;
pub const PANE_W: f32 = 300.0;
pub const PANE_RANGE: std::ops::RangeInclusive<f32> = 220.0..=520.0;
pub const DIALOG_W: f32 = 460.0;
pub const DIALOG_FORM_W: f32 = 520.0;
pub const DIALOG_LARGE_W: f32 = 640.0;

pub const ICON_XS: f32 = 10.0;
pub const ICON_SM: f32 = 14.0;
pub const ICON_MD: f32 = 16.0;
pub const ICON_NAV: f32 = 18.0;
pub const ICON_LG: f32 = 24.0;
pub const ICON_XL: f32 = 32.0;
pub const ICON_HERO: f32 = 72.0;

/// Nét icon theo cỡ: (cỡ / 12) kẹp trong [1.2, 2.2] — như `icons::paint`.
pub fn icon_stroke(size: f32) -> f32 {
    (size / 12.0).clamp(1.2, 2.2)
}

// ---------------------------------------------------------------------------------------------
// Bo góc, nét, bóng

pub const RADIUS_XS: f32 = 2.0;
pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS_MD: f32 = 6.0;
pub const RADIUS_LG: f32 = 8.0;

pub fn radius_md() -> CornerRadius {
    CornerRadius::same(RADIUS_MD as u8)
}
pub fn radius_lg() -> CornerRadius {
    CornerRadius::same(RADIUS_LG as u8)
}

pub const STROKE_FOCUS: f32 = 2.0;
/// Vạch dưới tab / segmented đang chọn, vạch dọc của hàng đang chọn.
pub const STROKE_INDICATOR: f32 = 3.0;
/// Vạch dọc của hàng điều hướng đang chọn: 3 × 16.
pub const SELECTION_PILL_H: f32 = 16.0;

pub fn shadow_flyout(dark: bool) -> Shadow {
    Shadow { offset: [0, 8], blur: 16, spread: 0, color: Color32::from_black_alpha(if dark { 96 } else { 36 }) }
}
pub fn shadow_tooltip(dark: bool) -> Shadow {
    Shadow { offset: [0, 4], blur: 8, spread: 0, color: Color32::from_black_alpha(if dark { 96 } else { 36 }) }
}

// ---------------------------------------------------------------------------------------------
// Chữ (cỡ tính theo Options::body_size = 13.5)

pub const TEXT_CAPTION: f32 = 11.5;
pub const TEXT_SMALL: f32 = 12.0;
pub const TEXT_BODY: f32 = 13.5;
pub const TEXT_SUBTITLE: f32 = 15.0;
pub const TEXT_TITLE: f32 = 20.0;
pub const TEXT_DISPLAY: f32 = 26.0;
pub const TEXT_MONO: f32 = 12.5;

// ---------------------------------------------------------------------------------------------
// Thời gian

pub const TOOLTIP_DELAY_S: f32 = 0.5;
pub const SPINNER_DELAY: std::time::Duration = std::time::Duration::from_millis(300);
pub const TOAST: std::time::Duration = std::time::Duration::from_secs(4);

// ---------------------------------------------------------------------------------------------
// Màu theo theme

/// Bảng màu của theme hiện tại. Lấy mỗi khung hình bằng [`colors`] (rẻ: chỉ chọn hằng số).
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub surface_window: Color32,
    pub surface_title: Color32,
    pub surface_field: Color32,
    pub fill_control: Color32,
    pub fill_control_hover: Color32,
    pub fill_control_pressed: Color32,
    pub subtle_hover: Color32,
    pub subtle_pressed: Color32,
    pub subtle_selected: Color32,
    pub fill_disabled: Color32,
    pub stroke_divider: Color32,
    pub stroke_hairline: Color32,
    pub stroke_field: Color32,
    pub stroke_control_hover: Color32,
    pub text_primary: Color32,
    pub text_strong: Color32,
    pub text_secondary: Color32,
    pub text_disabled: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub on_accent: Color32,
    pub accent_tint: Color32,
    pub focus_ring: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub info: Color32,
}

const fn g(v: u8) -> Color32 {
    Color32::from_gray(v)
}

/// Màu của theme đang dùng; `accent` lấy từ style đã cài (KDE hoặc xanh Windows 11).
pub fn colors(v: &Visuals) -> Colors {
    let dark = v.dark_mode;
    let accent = crate::style::accent(v);
    let base = if dark { g(27) } else { g(248) };
    let pick = |l: Color32, d: Color32| if dark { d } else { l };
    Colors {
        surface_window: base,
        surface_title: pick(Color32::from_rgb(0xE6, 0xE8, 0xEC), g(19)),
        surface_field: pick(g(255), g(10)),
        fill_control: pick(g(230), g(50)),
        fill_control_hover: pick(g(220), g(64)),
        fill_control_pressed: pick(g(210), g(40)),
        subtle_hover: pick(Color32::from_black_alpha(14), Color32::from_white_alpha(14)),
        subtle_pressed: pick(Color32::from_black_alpha(9), Color32::from_white_alpha(9)),
        subtle_selected: pick(Color32::from_black_alpha(30), Color32::from_white_alpha(36)),
        fill_disabled: pick(Color32::from_black_alpha(15), Color32::from_white_alpha(11)),
        stroke_divider: pick(g(190), g(60)),
        stroke_hairline: pick(Color32::from_black_alpha(30), Color32::from_white_alpha(18)),
        stroke_field: pick(g(138), g(122)),
        stroke_control_hover: pick(g(105), g(150)),
        text_primary: pick(g(60), g(215)),
        text_strong: pick(Color32::BLACK, Color32::WHITE),
        text_secondary: pick(g(97), g(163)),
        text_disabled: pick(g(166), g(107)),
        accent,
        accent_hover: accent.lerp_to_gamma(base, 0.1),
        accent_pressed: accent.lerp_to_gamma(base, 0.2),
        on_accent: on_accent(accent),
        accent_tint: accent.gamma_multiply(if dark { 0.30 } else { 0.20 }),
        focus_ring: pick(Color32::BLACK, Color32::WHITE),
        success: pick(Color32::from_rgb(0x0F, 0x7B, 0x0F), Color32::from_rgb(0x6C, 0xCB, 0x5F)),
        warning: pick(Color32::from_rgb(0x9A, 0x4F, 0x00), Color32::from_rgb(0xF2, 0xA6, 0x3B)),
        danger: pick(Color32::from_rgb(0xC4, 0x2B, 0x1C), Color32::from_rgb(0xF8, 0x71, 0x71)),
        info: pick(Color32::from_rgb(0x00, 0x5F, 0xB8), Color32::from_rgb(0x6C, 0xB6, 0xFF)),
    }
}

/// Nền tô của một màu trạng thái (thanh thông tin, chip, hộp lỗi): × 0.16 sáng, × 0.24 tối.
pub fn tint(c: Color32, dark: bool) -> Color32 {
    c.gamma_multiply(if dark { 0.24 } else { 0.16 })
}

/// Chữ trên nền `accent`: đen nếu accent sáng (độ chói tương đối > 0.18), không thì trắng.
/// Trắng trên #4CC2FF chỉ 2.0:1; đen 10.5:1.
pub fn on_accent(accent: Color32) -> Color32 {
    let lin = |c: u8| {
        let c = c as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let l = 0.2126 * lin(accent.r()) + 0.7152 * lin(accent.g()) + 0.0722 * lin(accent.b());
    if l > 0.18 { Color32::BLACK } else { Color32::WHITE }
}

/// Năm màu nhãn dữ liệu (method HTTP, nhánh, loại tệp): xanh lá, cam, xanh dương, tím, đỏ.
pub fn labels(dark: bool) -> [Color32; 5] {
    if dark {
        [
            Color32::from_rgb(0x6C, 0xCB, 0x5F),
            Color32::from_rgb(0xF2, 0xA6, 0x3B),
            Color32::from_rgb(0x60, 0xA5, 0xFA),
            Color32::from_rgb(0xC0, 0x84, 0xFC),
            Color32::from_rgb(0xF8, 0x71, 0x71),
        ]
    } else {
        [
            Color32::from_rgb(0x0F, 0x7B, 0x0F),
            Color32::from_rgb(0xA8, 0x54, 0x00),
            Color32::from_rgb(0x00, 0x5F, 0xB8),
            Color32::from_rgb(0x88, 0x30, 0xC8),
            Color32::from_rgb(0xC4, 0x2B, 0x1C),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// Vẽ chung

/// Vòng focus bàn phím: 2 px `focus_ring`, ngoài control 1 px. Gọi trong mọi widget tự vẽ:
/// `if resp.has_focus() { tokens::paint_focus(ui, rect, RADIUS_MD) }`.
pub fn paint_focus(ui: &Ui, rect: Rect, radius: f32) {
    let c = colors(ui.visuals()).focus_ring;
    ui.painter().rect_stroke(rect.expand(1.0), radius + 1.0, Stroke::new(STROKE_FOCUS, c), egui::StrokeKind::Outside);
}

/// Vạch chỉ báo dưới tab / segmented đang chọn: 3 px, bo 1.5, thu vào 8 mỗi bên.
pub fn paint_indicator(ui: &Ui, rect: Rect) {
    let c = colors(ui.visuals()).accent;
    let r = Rect::from_min_max(
        egui::pos2(rect.min.x + SPACE_8, rect.max.y - 1.0 - STROKE_INDICATOR),
        egui::pos2(rect.max.x - SPACE_8, rect.max.y - 1.0),
    );
    ui.painter().rect_filled(r, STROKE_INDICATOR / 2.0, c);
}

/// Vạch dọc của hàng điều hướng đang chọn: 3 × 16, bo 1.5, cách mép trái 1.
pub fn paint_selection_pill(ui: &Ui, row: Rect) {
    let c = colors(ui.visuals()).accent;
    let r = Rect::from_min_size(
        egui::pos2(row.min.x + 1.0, row.center().y - SELECTION_PILL_H / 2.0),
        egui::vec2(STROKE_INDICATOR, SELECTION_PILL_H),
    );
    ui.painter().rect_filled(r, STROKE_INDICATOR / 2.0, c);
}

/// Khung ô nhập: nền field, viền `stroke_field` (≥ 3:1), rê chuột `stroke_control_hover`,
/// focus viền accent. Đáy 2 px accent khi focus vẽ thêm bằng [`paint_field_focus`].
/// (egui 0.38 có `TextEditStyle` theo theme, nhưng chỉ dùng được với feature `experimental`;
/// khi bật feature đó, nên đăng ký một `StyleProvider<TextEditStyle>` làm việc này cho mọi TextEdit.)
pub fn field_frame(ui: &Ui, hovered: bool, focused: bool) -> egui::Frame {
    let c = colors(ui.visuals());
    let edge = if focused { c.accent } else if hovered { c.stroke_control_hover } else { c.stroke_field };
    egui::Frame::new()
        .fill(c.surface_field)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(radius_md())
        .inner_margin(egui::Margin::symmetric(PAD_FIELD_X as i8, 0))
}

/// Đáy 2 px accent của ô nhập đang focus (gọi sau khi vẽ ô, với rect của khung).
pub fn paint_field_focus(ui: &Ui, rect: Rect) {
    let c = colors(ui.visuals()).accent;
    let r = Rect::from_min_max(egui::pos2(rect.min.x + 1.0, rect.max.y - 2.0), egui::pos2(rect.max.x - 1.0, rect.max.y));
    ui.painter().rect_filled(r, CornerRadius { nw: 0, ne: 0, sw: RADIUS_MD as u8, se: RADIUS_MD as u8 }, c);
}

/// Khung InfoBar (thanh thông báo trong bố cục): nền = màu trạng thái × 0.16 sáng / 0.24 tối,
/// viền 1 = màu × 0.5, lề 12 × 8; `rounded` khi nằm trong khung nội dung (bo 6), không bo khi
/// trải hết chiều ngang dưới thanh công cụ.
pub fn infobar_frame(v: &Visuals, color: Color32, rounded: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(color.gamma_multiply(if v.dark_mode { 0.24 } else { 0.16 }))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.5)))
        .corner_radius(if rounded { radius_md() } else { CornerRadius::ZERO })
        .inner_margin(egui::Margin::symmetric(SPACE_12 as i8, SPACE_8 as i8))
}

/// Vạch dọc 1 × 16 `stroke_divider` giữa hai nhóm trong một hàng (toolbar, thanh trạng thái).
/// Khoảng hai bên là `item_spacing.x` của hàng: 12 ở thanh trạng thái, 6 + 2 ở toolbar nút icon.
pub fn vsep(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(1.0, SELECTION_PILL_H), egui::Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, colors(ui.visuals()).stroke_divider));
}

/// Áp các token vào style egui (gọi trong `style::install`, sau `set_accent`).
pub fn apply(s: &mut egui::Style) {
    let dark = s.visuals.dark_mode;
    let c = colors(&s.visuals);
    s.spacing.button_padding = egui::vec2(PAD_BUTTON_X, 5.0);
    // 8 giữa hai control cạnh nhau, 4 giữa hai hàng (mục Khoảng cách); nút icon liền nhau tự đặt 2
    s.spacing.item_spacing = egui::vec2(SPACE_8, SPACE_4);
    s.spacing.interact_size.y = CONTROL_H;
    s.spacing.menu_margin = egui::Margin::same(INSET_FLYOUT);
    let r = radius_md();
    let w = &mut s.visuals.widgets;
    for wv in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        wv.corner_radius = r;
    }
    w.noninteractive.fg_stroke.color = c.text_primary;
    w.inactive.fg_stroke.color = c.text_primary;
    // Viền khi nghỉ = `stroke_field` (≥ 3:1): ô nhập, ComboBox, checkbox, radio và nút egui
    // thường đều có viền như Win11. egui dùng chung viền này cho hàng đang chọn của
    // `selectable_label`, nên các app dùng `check::option` (không viền) thay cho nó.
    w.inactive.bg_stroke = Stroke::new(1.0, c.stroke_field);
    w.hovered.bg_stroke = Stroke::new(1.0, c.stroke_control_hover);
    w.active.weak_bg_fill = c.fill_control_pressed;
    s.visuals.weak_text_color = Some(c.text_secondary);
    s.visuals.error_fg_color = c.danger;
    s.visuals.warn_fg_color = c.warning;
    s.visuals.selection.bg_fill = c.accent_tint;
    s.visuals.window_corner_radius = radius_lg();
    s.visuals.menu_corner_radius = radius_lg();
    s.visuals.popup_shadow = shadow_flyout(dark);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chu_tren_accent_theo_do_choi() {
        assert_eq!(on_accent(Color32::from_rgb(0x4C, 0xC2, 0xFF)), Color32::BLACK);
        assert_eq!(on_accent(Color32::from_rgb(0x3D, 0xAE, 0xE9)), Color32::BLACK);
        assert_eq!(on_accent(Color32::from_rgb(0x00, 0x5F, 0xB8)), Color32::WHITE);
    }

    #[test]
    fn apply_dat_so_do_va_mau() {
        for dark in [false, true] {
            let mut s = egui::Style { visuals: if dark { Visuals::dark() } else { Visuals::light() }, ..Default::default() };
            apply(&mut s);
            assert_eq!(s.spacing.interact_size.y, CONTROL_H);
            assert_eq!(s.spacing.item_spacing, egui::vec2(SPACE_8, SPACE_4));
            assert_eq!(s.spacing.button_padding.x, PAD_BUTTON_X);
            assert_eq!(s.visuals.widgets.inactive.corner_radius, radius_md());
            assert_eq!(s.visuals.widgets.inactive.bg_stroke, Stroke::new(1.0, colors(&s.visuals).stroke_field));
            assert_eq!(s.visuals.weak_text_color, Some(colors(&s.visuals).text_secondary));
            assert_eq!(colors(&s.visuals).surface_title, crate::style::title_fill(&s.visuals));
        }
    }
}
