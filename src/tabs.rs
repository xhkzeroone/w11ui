//! Thanh tab kiểu Windows 11 — đặt trong `chrome::title_bar`.

use egui::{pos2, vec2, Color32, CornerRadius, Rect, Sense, Stroke, Ui};
use rust_i18n::t;

use crate::chrome;
use crate::taboverview;
use crate::icons::{self, FileKind, Icon};

#[derive(Clone, Debug, PartialEq)]
pub enum TabIcon {
    None,
    Folder,
    /// Icon nét, kèm màu (None = màu chữ).
    Line(Icon, Option<Color32>),
    /// Nơi điều hướng (This PC, Home…): icon khối màu như sidebar ([`icons::place`]).
    Place(Icon),
    /// Ổ đĩa: icon như ở sidebar và This PC ([`icons::paint_drive`]).
    Drive(icons::DriveKind),
    File(FileKind, String),
}

pub struct Tab<'a> {
    pub title: &'a str,
    pub tooltip: Option<&'a str>,
    pub icon: TabIcon,
    /// Có thay đổi chưa lưu: vẽ dấu chấm thay cho nút đóng (rê chuột vào thì hiện nút đóng),
    /// như Notepad của Windows 11.
    pub modified: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabEvent {
    Select(usize),
    Close(usize),
    New,
    /// Kéo ngang để đổi chỗ: (từ, đến).
    Move(usize, usize),
    /// Tab vừa bị kéo ra khỏi thanh tab (chuột vẫn đang giữ) — lúc để bắt đầu kéo-thả
    /// giữa các cửa sổ, như Chrome (xem `dnd::Dnd::start_drag_data`).
    DragOut(usize),
}

/// Kết quả của [`tab_strip_ex`].
pub struct StripOut {
    pub events: Vec<TabEvent>,
    /// Vùng thanh tab (để khai báo vùng nhận tab thả vào).
    pub rect: Rect,
    /// Vị trí chèn ứng với `drop_x`.
    pub insert_at: Option<usize>,
}

/// Vẽ dãy tab + nút "+". `min_drag` = chừa tối thiểu bao nhiêu px cho vùng kéo cửa sổ.
pub fn tab_strip(ui: &mut Ui, tabs: &[Tab<'_>], active: usize, min_drag: f32) -> Vec<TabEvent> {
    tab_strip_ex(ui, tabs, active, min_drag, None).events
}

/// Như [`tab_strip`], thêm: `drop_x` = hoành độ của một tab đang được kéo tới từ cửa sổ khác;
/// thanh tab vẽ vạch chỗ chèn và trả về chỉ số chèn.
pub fn tab_strip_ex(ui: &mut Ui, tabs: &[Tab<'_>], active: usize, min_drag: f32, drop_x: Option<f32>) -> StripOut {
    strip(ui, tabs, active, min_drag, drop_x, None)
}

/// Bề rộng của [`plus_menu_button`].
pub const PLUS_MENU_W: f32 = 32.0;

/// Như [`tab_strip_ex`], thêm một nút của app ở cuối dải tab, sau nút + và nút xem tất cả tab
/// (vd. ▾ chọn hồ sơ của terminal): `w` = bề rộng của nó (đã trừ khỏi chỗ cho tab), `f` vẽ nó.
pub fn tab_strip_with(
    ui: &mut Ui,
    tabs: &[Tab<'_>],
    active: usize,
    min_drag: f32,
    drop_x: Option<f32>,
    w: f32,
    f: impl FnOnce(&mut Ui),
) -> StripOut {
    strip(ui, tabs, active, min_drag, drop_x, Some((w, Box::new(f))))
}

/// Nút ▾ ở cuối dải tab (mở menu của app: `egui::Popup::menu(&resp)`): cao như nút +, vùng rê
/// 28 × 28 bo `radius-md`, icon 12; xám khi menu của nó đang mở.
pub fn plus_menu_button(ui: &mut Ui) -> egui::Response {
    let (full, resp) = ui.allocate_exact_size(vec2(PLUS_MENU_W, chrome::BAR_HEIGHT), Sense::click());
    let r = Rect::from_center_size(pos2(full.center().x - 2.0, full.center().y + 3.0), vec2(28.0, 28.0));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    if let Some(f) = icons::subtle_fill(ui, &resp, open) {
        ui.painter().rect_filled(r, crate::tokens::RADIUS_MD, f);
    }
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(12.0, 12.0)), Icon::ChevronDown, ui.visuals().text_color());
    resp
}

type AppButton<'a> = Option<(f32, Box<dyn FnOnce(&mut Ui) + 'a>)>;

fn strip(ui: &mut Ui, tabs: &[Tab<'_>], active: usize, min_drag: f32, drop_x: Option<f32>, app_button: AppButton<'_>) -> StripOut {
    use crate::tokens::{TAB_W_MAX, TAB_W_MIN, TAB_W_NARROW};
    let mut ev = vec![];
    let start = ui.cursor().min;
    let h = chrome::BAR_HEIGHT;
    let plus_w = 40.0;
    // nút "xem tất cả tab" cạnh nút +, khi có từ 2 tab
    let all_w = if tabs.len() >= 2 { plus_w } else { 0.0 };
    let extra_w = app_button.as_ref().map_or(0.0, |(w, _)| *w);
    let room = (ui.available_width() - chrome::controls_width() - min_drag - plus_w - all_w - extra_w).max(0.0);
    let widths = tab_widths(tabs.len(), active, room);
    let total: f32 = widths.iter().sum();
    // Không vừa cả khi đã thu nhỏ: dải tab cuộn ngang, ‹ › ở hai đầu
    let overflow = total > room + 0.5;
    let closable = tabs.len() > 1;
    let drag_id = egui::Id::unique("w11ui_tab_drag");
    let scroll_id = egui::Id::unique("w11ui_tab_scroll");
    // The drag is ours, not egui's: after a reorder the tab sits at another index, while egui keeps
    // the drag on the widget at the old index (ids follow the position). So "is this tab being
    // dragged" is `dragging == Some(i)` while the button is held, never `resp.dragged()`.
    let held = ui.input(|i| i.pointer.primary_down());
    let mut dragging: Option<usize> = ui.ctx().data(|d| d.get_temp(drag_id));
    if dragging.is_some() && !held {
        ui.ctx().data_mut(|d| d.remove::<usize>(drag_id));
        dragging = None;
    }
    let pointer = ui.ctx().input(|i| i.pointer.latest_pos());

    // Vùng chứa tab (và hai nút cuộn khi tràn)
    let arrows = if overflow {
        let (l, lr) = ui.allocate_exact_size(vec2(ARROW_W, h), Sense::click());
        let (view, _) = ui.allocate_exact_size(vec2((room - 2.0 * ARROW_W).max(0.0), h), Sense::hover());
        let (r, rr) = ui.allocate_exact_size(vec2(ARROW_W, h), Sense::click());
        Some(((l, lr), view, (r, rr)))
    } else {
        None
    };
    let view = match &arrows {
        Some((_, v, _)) => *v,
        None => ui.allocate_exact_size(vec2(total, h), Sense::hover()).0,
    };

    // Vị trí cuộn: (offset, tab đang chọn, số tab, bề rộng vùng tab) của lần vẽ trước
    let (mut off, last_active, last_n, last_w): (f32, usize, usize, f32) =
        ui.ctx().data(|d| d.get_temp(scroll_id)).unwrap_or((0.0, usize::MAX, 0, 0.0));
    let max_off = (total - view.width()).max(0.0);
    if overflow {
        let step = (view.width() * 0.5).max(TAB_W_NARROW);
        if let Some(((_, l), _, (_, r))) = &arrows {
            if l.clicked() {
                off -= step;
            }
            if r.clicked() {
                off += step;
            }
        }
        if ui.rect_contains_pointer(view) {
            let d = ui.input(|i| i.smooth_scroll_delta);
            if d != egui::Vec2::ZERO {
                off -= d.x + d.y;
                ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
            }
        }
        // kéo tab tới sát mép thì cuộn theo
        if let (Some(_), true, Some(p)) = (dragging, held, pointer) {
            let edge = 24.0;
            if p.x < view.min.x + edge && off > 0.0 {
                off -= 8.0;
                ui.ctx().request_repaint();
            } else if p.x > view.max.x - edge && off < max_off {
                off += 8.0;
                ui.ctx().request_repaint();
            }
        }
        // đổi tab (bấm, phím tắt, tab mới, kéo đổi chỗ) hay đổi cỡ cửa sổ: tab đang chọn hiện trọn
        if active != last_active || tabs.len() != last_n || (view.width() - last_w).abs() > 0.5 {
            if let Some(w) = widths.get(active) {
                let x0: f32 = widths[..active].iter().sum();
                if x0 < off {
                    off = x0;
                } else if x0 + w > off + view.width() {
                    off = x0 + w - view.width();
                }
            }
        }
        off = off.clamp(0.0, max_off);
        ui.ctx().data_mut(|d| d.insert_temp(scroll_id, (off, active, tabs.len(), view.width())));
    } else {
        // chưa tràn: quên tab đã chọn, để lúc bắt đầu tràn (thêm tab, thu hẹp cửa sổ) tab đang
        // chọn được cuộn vào tầm nhìn
        off = 0.0;
        ui.ctx().data_mut(|d| d.insert_temp(scroll_id, (0.0f32, usize::MAX, 0usize, 0.0f32)));
    }

    let outer_clip = ui.clip_rect();
    if overflow {
        ui.set_clip_rect(view.intersect(outer_clip));
    }
    let clip = ui.clip_rect();

    let mut rects = Vec::with_capacity(tabs.len());
    let mut ghost: Option<(usize, Rect)> = None;
    let mut x = view.min.x - off;
    for (i, tab) in tabs.iter().enumerate() {
        let is_active = i == active;
        let w = widths[i];
        let full = Rect::from_min_size(pos2(x, start.y), vec2(w, h));
        x += w;
        rects.push(full);
        // Kéo ra khỏi thanh tab (lên/xuống quá xa, hoặc ra ngoài cửa sổ) -> tách
        if dragging == Some(i) && held {
            if let Some(p) = pointer {
                let screen = ui.ctx().content_rect();
                if !screen.contains(p) || p.y > full.max.y + 28.0 || p.y < full.min.y - 20.0 {
                    ui.ctx().data_mut(|d| d.remove::<usize>(drag_id));
                    ev.push(TabEvent::DragOut(i));
                }
            }
            ghost = Some((i, full));
        }
        if full.max.x <= clip.min.x || full.min.x >= clip.max.x {
            continue; // cuộn khuất
        }
        let resp = ui.interact(full, ui.scope_id().with(("w11ui_tab", i)), Sense::click_and_drag());
        if resp.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().data_mut(|d| d.insert_temp(drag_id, i));
        }
        // while a tab is dragged (also once torn off) no tab lights up: egui still "hovers" the
        // widget in the old slot
        let hovered = resp.hovered() && dragging.is_none() && ui.ctx().dragged_id().is_none();
        let rect = Rect::from_min_max(pos2(full.min.x, full.min.y + 6.0), full.max);
        // Tab hẹp (không phải tab đang chọn): chỉ icon, không tên, không ×; chuột giữa vẫn đóng
        let narrow = !is_active && w < TAB_W_MIN - 0.5;
        let has_icon = !matches!(tab.icon, TabIcon::None);
        let painter = ui.painter();
        let r = CornerRadius { nw: crate::tokens::RADIUS_LG as u8, ne: crate::tokens::RADIUS_LG as u8, sw: 0, se: 0 };
        if is_active {
            painter.rect_filled(rect, r, ui.visuals().panel_fill);
            paint_feet(painter, rect, ui.visuals().panel_fill);
        } else if hovered {
            painter.rect_filled(rect.shrink2(vec2(2.0, 3.0)), crate::tokens::RADIUS_MD, crate::tokens::colors(ui.visuals()).subtle_hover);
        } else if i + 1 != active && i + 1 < tabs.len() {
            // vạch ngăn giữa các tab không hoạt động
            let x = rect.max.x - 0.5;
            painter.line_segment(
                [pos2(x, rect.min.y + 8.0), pos2(x, rect.max.y - 8.0)],
                Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
            );
        }

        let icon_x = if narrow { rect.center().x } else { rect.min.x + 18.0 };
        let ir = Rect::from_center_size(pos2(icon_x, rect.center().y), vec2(16.0, 16.0));
        let text_x = if paint_icon(ui, ir, &tab.icon) { ir.max.x + 8.0 } else { rect.min.x + 12.0 };
        let col = if is_active { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
        let font = egui::TextStyle::Body.resolve(ui.style());
        if narrow {
            if !has_icon {
                // không có icon: đầu tên, cắt trong tab
                let text_rect = rect.shrink2(vec2(8.0, 0.0));
                let galley = painter.layout_no_wrap(tab.title.to_string(), font, col);
                let gy = rect.center().y - galley.size().y / 2.0;
                painter.with_clip_rect(text_rect.intersect(clip)).galley(pos2(text_rect.min.x, gy), galley, col);
            }
            if tab.modified {
                let c = if has_icon { pos2(ir.max.x + 1.0, ir.min.y + 1.0) } else { pos2(rect.max.x - 6.0, rect.min.y + 8.0) };
                painter.circle_filled(c, 3.0, ui.visuals().text_color());
            }
            if closable && resp.middle_clicked() {
                ev.push(TabEvent::Close(i));
            } else if resp.clicked() || resp.drag_started() {
                ev.push(TabEvent::Select(i));
            }
            let _ = resp.on_hover_text(tab.tooltip.unwrap_or(tab.title));
            continue;
        }
        // nút × gọn 24 × 24 bo 4 (IconButton bản gọn)
        let close_rect = Rect::from_center_size(pos2(rect.max.x - 18.0, rect.center().y), vec2(24.0, 24.0));
        let text_rect = Rect::from_min_max(pos2(text_x, rect.min.y), pos2(close_rect.min.x - 2.0, rect.max.y));
        let galley = painter.layout_no_wrap(tab.title.to_string(), font, col);
        let gy = rect.center().y - galley.size().y / 2.0;
        // cắt ở cuối nếu tên quá dài; chỗ chưa tới 24 px (tab đang chọn lúc chật) thì bỏ tên
        if text_rect.width() >= 24.0 || !has_icon {
            painter.with_clip_rect(text_rect.intersect(clip)).galley(pos2(text_rect.min.x, gy), galley, col);
        }

        let cresp = ui.interact(close_rect, ui.scope_id().with(("w11ui_tab_close", i)), Sense::click());
        let hot = hovered || (cresp.hovered() && ui.ctx().dragged_id().is_none());
        if tab.modified && !(closable && hot) {
            ui.painter().circle_filled(close_rect.center(), 3.5, ui.visuals().text_color());
        } else if closable && (is_active || hot) {
            if cresp.hovered() {
                ui.painter().rect_filled(close_rect, crate::tokens::RADIUS_SM, crate::tokens::colors(ui.visuals()).subtle_hover);
            }
            icons::paint(ui.painter(), Rect::from_center_size(close_rect.center(), vec2(10.0, 10.0)), Icon::Close, ui.visuals().text_color());
        }
        if closable && (cresp.clicked() || resp.middle_clicked()) {
            ev.push(TabEvent::Close(i));
        } else if resp.clicked() || resp.drag_started() {
            ev.push(TabEvent::Select(i));
        }
        if let Some(tip) = tab.tooltip {
            resp.on_hover_text(tip);
        }
        let _ = cresp.on_hover_text(t!("w11ui.close_tab").as_ref());
    }

    // Tab từ cửa sổ khác đang bay tới: vạch chỗ chèn
    let mut insert_at = None;
    if let Some(x) = drop_x {
        let idx = rects.iter().position(|r| x < r.center().x).unwrap_or(rects.len());
        let lx = if idx < rects.len() { rects[idx].min.x } else { rects.last().map_or(start.x, |r| r.max.x) };
        let lx = lx.clamp(clip.min.x + 1.5, (clip.max.x - 1.5).max(clip.min.x + 1.5));
        let top = start.y + 8.0;
        let accent = ui.visuals().selection.stroke.color;
        ui.painter().line_segment([pos2(lx, top), pos2(lx, top + h - 12.0)], Stroke::new(3.0, accent));
        insert_at = Some(idx);
    }
    ui.set_clip_rect(outer_clip);

    // Đổi chỗ khi kéo ngang qua tab khác (chỉ phần tab đang thấy)
    if ev.iter().any(|e| matches!(e, TabEvent::DragOut(_))) {
        // đã tách ra, không đổi chỗ nữa
    } else if let (Some(from), Some(p)) = (dragging, pointer) {
        if p.y <= start.y + h + 20.0 && p.x >= clip.min.x && p.x < clip.max.x {
            if let Some(to) = rects.iter().position(|r| p.x >= r.min.x && p.x < r.max.x) {
                if to != from {
                    ev.push(TabEvent::Move(from, to));
                    ui.ctx().data_mut(|d| d.insert_temp(drag_id, to));
                }
            }
        }
    }
    // "Bóng" tab đi theo con trỏ khi kéo xuống dưới thanh tab
    if let (Some((i, full)), Some(p)) = (ghost, pointer) {
        if p.y > full.max.y + 8.0 {
            let gw = full.width().max(TAB_W_MIN * 2.0).min(TAB_W_MAX);
            let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("w11ui_tab_ghost"));
            let painter = ui.ctx().layer_painter(layer);
            let r = Rect::from_min_size(p + vec2(-gw / 2.0, -14.0), vec2(gw, 30.0));
            painter.rect_filled(r, 6.0, ui.visuals().panel_fill.gamma_multiply(0.92));
            painter.rect_stroke(r, 6.0, Stroke::new(1.0, ui.visuals().selection.stroke.color), egui::StrokeKind::Inside);
            painter.with_clip_rect(r.shrink(4.0)).text(
                r.left_center() + vec2(12.0, 0.0),
                egui::Align2::LEFT_CENTER,
                tabs[i].title,
                egui::TextStyle::Body.resolve(ui.style()),
                ui.visuals().text_color(),
            );
        }
    }

    // nút cuộn ‹ ›: mờ khi đã tới đầu/cuối
    if let Some(((lr, l), _, (rr, r))) = arrows {
        for (full, resp, icon, enabled, tip) in [
            (lr, l, Icon::ChevronLeft, off > 0.5, t!("w11ui.tabs_scroll_left")),
            (rr, r, Icon::ChevronRight, off < max_off - 0.5, t!("w11ui.tabs_scroll_right")),
        ] {
            let rect = Rect::from_center_size(pos2(full.center().x, full.center().y + 3.0), vec2(30.0, 28.0));
            let colors = crate::tokens::colors(ui.visuals());
            if enabled && resp.hovered() {
                ui.painter().rect_filled(rect, crate::tokens::RADIUS_MD, colors.subtle_hover);
            }
            let col = if enabled { ui.visuals().text_color() } else { colors.text_disabled };
            icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(14.0, 14.0)), icon, col);
            let _ = resp.on_hover_text(tip.as_ref());
        }
    }

    // nút "+"
    let (full, resp) = ui.allocate_exact_size(vec2(plus_w, h), Sense::click());
    let rect = Rect::from_center_size(pos2(full.center().x, full.center().y + 3.0), vec2(30.0, 28.0));
    if resp.hovered() {
        ui.painter().rect_filled(rect, crate::tokens::RADIUS_MD, crate::tokens::colors(ui.visuals()).subtle_hover);
    }
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(14.0, 14.0)), Icon::Plus, ui.visuals().text_color());
    let pressed = ui.input(|i| i.pointer.primary_pressed());
    // ấn xuống nút + hay một tab khác: sắp rời tab đang mở, chụp nó (cho lưới xem tất cả tab)
    let mut leaving = pressed && resp.hovered();
    if resp.on_hover_text(t!("w11ui.new_tab").as_ref()).clicked() {
        ev.push(TabEvent::New);
    }
    let mut last = full;
    let ctx = ui.ctx().clone();
    let overview_open = taboverview::is_open(&ctx);
    if all_w > 0.0 {
        let (full, resp) = ui.allocate_exact_size(vec2(all_w, h), Sense::click());
        let rect = Rect::from_center_size(pos2(full.center().x, full.center().y + 3.0), vec2(30.0, 28.0));
        let c = crate::tokens::colors(ui.visuals());
        if overview_open {
            ui.painter().rect_filled(rect, crate::tokens::RADIUS_MD, c.subtle_selected);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, crate::tokens::RADIUS_MD, c.subtle_hover);
        }
        icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(14.0, 14.0)), Icon::TabStack, ui.visuals().text_color());
        if resp.on_hover_text(t!("w11ui.all_tabs").as_ref()).clicked() {
            taboverview::toggle(&ctx, active);
        }
        last = full;
    }
    if let Some((_, f)) = app_button {
        f(ui);
        last = Rect::from_min_max(last.min, pos2(ui.cursor().min.x, last.max.y));
    }
    if let Some(p) = pointer {
        leaving |= pressed && rects.iter().enumerate().any(|(i, r)| i != active && r.contains(p) && clip.contains(p));
    }
    // chọn tab, tab mới, tách tab: lưới đóng
    if ev.iter().any(|e| matches!(e, TabEvent::Select(i) if *i != active) || matches!(e, TabEvent::New | TabEvent::DragOut(_))) {
        taboverview::close(&ctx);
    }
    let screen = ctx.content_rect();
    let content = Rect::from_min_max(pos2(screen.min.x, start.y + h), screen.max);
    taboverview::update(&ctx, tabs, active, content, leaving, dragging.is_some());
    ev.extend(taboverview::show(&ctx, tabs, active, content));
    let rect = Rect::from_min_max(start, pos2(last.max.x, start.y + h));
    StripOut { events: ev, rect, insert_at }
}

/// Vẽ icon của tab vào `ir` (cỡ nào cũng được). `false` nếu tab không có icon.
pub(crate) fn paint_icon(ui: &Ui, ir: Rect, icon: &TabIcon) -> bool {
    match icon {
        TabIcon::None => {}
        TabIcon::Folder => {
            icons::folder(ui, ir);
        }
        TabIcon::Place(icon) => {
            icons::place(ui, ir, *icon);
        }
        TabIcon::Drive(kind) => {
            icons::paint_drive(ui.painter(), ir, *kind);
        }
        TabIcon::Line(icon, c) => {
            if !icons::paint_theme(ui, ir, icons::theme_names(*icon)) {
                match c {
                    Some(c) => icons::paint(ui.painter(), ir, *icon, *c),
                    None => {
                        let fg = crate::tokens::colors(ui.visuals()).text_primary;
                        icons::paint_color(ui.painter(), ir, *icon, fg, ui.visuals().dark_mode)
                    }
                }
            }
        }
        TabIcon::File(k, ext) => {
            icons::file(ui, ir, *k, ext);
        }
    }
    !matches!(icon, TabIcon::None)
}

/// Bề rộng nút cuộn ‹ › khi dải tab tràn; vùng rê 30 × 28 bo `radius-md`, như nút +.
const ARROW_W: f32 = 36.0;

/// Bề rộng từng tab: chia đều `room` trong TAB_W_MIN–TAB_W_MAX; chật hơn thì tab đang chọn giữ
/// TAB_W_MIN (icon + ×) và các tab khác thu xuống tới TAB_W_NARROW (chỉ icon). Tổng có thể vượt
/// `room`: khi đó dải tab cuộn.
fn tab_widths(n: usize, active: usize, room: f32) -> Vec<f32> {
    use crate::tokens::{TAB_W_MAX, TAB_W_MIN, TAB_W_NARROW};
    let even = room / n.max(1) as f32;
    if even >= TAB_W_MIN || n <= 1 {
        return vec![even.clamp(TAB_W_MIN, TAB_W_MAX); n];
    }
    let other = ((room - TAB_W_MIN) / (n - 1) as f32).clamp(TAB_W_NARROW, TAB_W_MIN);
    (0..n).map(|i| if i == active { TAB_W_MIN } else { other }).collect()
}

/// Hai "chân" bo cong ở góc dưới của tab đang chọn (như Windows 11 / Chrome): tab loe ra
/// nối mềm vào phần nội dung bên dưới.
fn paint_feet(painter: &egui::Painter, rect: Rect, fill: egui::Color32) {
    const R: f32 = crate::tokens::RADIUS_LG;
    const N: usize = 10;
    let y = rect.max.y;
    for (x, dir) in [(rect.min.x, -1.0f32), (rect.max.x, 1.0f32)] {
        // cung tròn tâm (x + dir*R, y - R), đi từ (x, y - R) xuống (x + dir*R, y)
        let c = pos2(x + dir * R, y - R);
        let arc: Vec<egui::Pos2> = (0..=N)
            .map(|k| {
                let a = std::f32::consts::FRAC_PI_2 * k as f32 / N as f32;
                pos2(c.x - dir * R * a.cos(), c.y + R * a.sin())
            })
            .collect();
        // quạt tam giác từ góc (x, y) tới các điểm trên cung
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(pos2(x, y), fill);
        for p in &arc {
            mesh.colored_vertex(*p, fill);
        }
        for k in 1..=N as u32 {
            mesh.add_triangle(0, k, k + 1);
        }
        painter.add(egui::Shape::mesh(mesh));
        // viền mảnh cùng màu dọc cung cho mịn (khử răng cưa)
        painter.add(egui::Shape::line(arc, Stroke::new(1.0, fill)));
    }
}

#[cfg(test)]
mod tests {
    use super::tab_widths;
    use crate::tokens::{TAB_W_MAX, TAB_W_MIN, TAB_W_NARROW};

    #[test]
    fn widths_fit_then_shrink_then_overflow() {
        assert_eq!(tab_widths(2, 0, 1000.0), vec![TAB_W_MAX; 2]);
        assert_eq!(tab_widths(5, 0, 500.0), vec![100.0; 5]);
        // chật: tab chọn giữ TAB_W_MIN, còn lại chia phần còn lại
        let w = tab_widths(11, 3, 572.0);
        assert_eq!(w[3], TAB_W_MIN);
        assert_eq!(w[0], 50.0);
        assert!((w.iter().sum::<f32>() - 572.0).abs() < 0.01);
        // rất chật: không dưới TAB_W_NARROW, tổng vượt room (cuộn)
        let w = tab_widths(40, 0, 600.0);
        assert_eq!(w[1], TAB_W_NARROW);
        assert!(w.iter().sum::<f32>() > 600.0);
    }
}
