//! Xem tất cả tab (như Safari): nút cạnh nút + trên dải tab mở một lưới ô, mỗi ô là ảnh chụp
//! nội dung của một tab kèm icon, tên và ×. Lưới phủ phần nội dung cửa sổ (dưới thanh tiêu đề).
//!
//! Ảnh do w11ui tự chụp (`Context::request_screenshot`), app không phải làm gì: chụp tab đang
//! mở ngay trước khi lưới hiện, lúc ấn chuột xuống một tab khác (trước khi rời tab), và lại sau
//! mỗi 2 s có khung hình. Tab chưa xem lần nào từ lúc mở app thì ô chỉ có icon lớn.
//! Ảnh gắn với tab theo tên + tooltip (đường dẫn), nên đổi chỗ tab không lẫn ảnh.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use egui::{pos2, vec2, Color32, ColorImage, Context, Id, Key, Rect, Sense, Stroke, TextureHandle, Ui};
use rust_i18n::t;

use crate::icons::{self, Icon};
use crate::tabs::{Tab, TabEvent};
use crate::tokens;

/// Ảnh nhỏ rộng tối đa chừng này px.
const THUMB_MAX_W: usize = 480;
/// Chụp lại tab đang mở sau chừng này giây.
const REFRESH_S: f64 = 2.0;
/// Chờ ảnh của tab đang mở tối đa chừng này giây rồi hiện lưới dù chưa có.
const OPEN_WAIT_S: f64 = 0.3;
/// Bề rộng ô mong muốn; số cột chọn cho ô gần cỡ này nhất.
const CARD_W: f32 = 260.0;
const GAP: f32 = tokens::SPACE_16;
const PAD: f32 = tokens::SPACE_24;
/// Hàng dưới ảnh: icon, tên, ×.
const ROW_H: f32 = 28.0;

#[derive(Default)]
struct State {
    open: bool,
    /// Đang chờ ảnh của tab đang mở trước khi hiện lưới (từ lúc này).
    opening: Option<f64>,
    /// Ô đang chọn bằng phím.
    focus: usize,
    /// Ô có focus bàn phím trước khi mở lưới, trả lại khi đóng.
    prev_focus: Option<Id>,
    shots: HashMap<u64, Shot>,
    incoming: Arc<Mutex<Option<ColorImage>>>,
    /// Một lần chụp đang chờ; không chụp chồng.
    in_flight: Option<InFlight>,
}

/// Ảnh chụp là của khung hình ngay sau khung hình gửi lệnh (`frame`). Tab nào hiện trong khung
/// ấy thì mới biết ở đầu khung hình kế tiếp nữa (app có thể đổi tab sau dải tab, trong chính
/// khung hình đó), nên `key` điền vào lúc ấy.
struct InFlight {
    at: f64,
    frame: u64,
    key: Option<u64>,
}

struct Shot {
    tex: TextureHandle,
    at: f64,
}

type Shared = Arc<Mutex<State>>;

fn state(ctx: &Context) -> Shared {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Shared>(Id::unique("w11ui_tab_overview")).clone())
}

/// Khoá ảnh của một tab: tên + tooltip.
pub(crate) fn key(tab: &Tab<'_>) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    tab.title.hash(&mut h);
    tab.tooltip.hash(&mut h);
    h.finish()
}

/// Lưới đang mở (hoặc đang chờ ảnh để mở)?
pub fn is_open(ctx: &Context) -> bool {
    let st = state(ctx);
    let st = st.lock().unwrap();
    st.open || st.opening.is_some()
}

/// Gọi mỗi khung hình từ dải tab: nhận ảnh đã chụp, chụp lại tab đang mở khi tới lúc.
/// `content` = vùng nội dung cửa sổ (dưới thanh tiêu đề), `leaving` = sắp rời tab đang mở.
pub(crate) fn update(ctx: &Context, tabs: &[Tab<'_>], active: usize, content: Rect, leaving: bool, busy: bool) {
    let st = state(ctx);
    let mut st = st.lock().unwrap();
    let now = ctx.input(|i| i.time);
    let frame = ctx.cumulative_frame_nr();
    if let Some(f) = &mut st.in_flight {
        if f.key.is_none() && frame >= f.frame + 2 {
            f.key = tabs.get(active).map(key);
        }
    }
    let shot_key = st.in_flight.as_ref().and_then(|f| f.key);
    if let Some(k) = shot_key {
        let img = st.incoming.lock().unwrap().take();
        if let Some(img) = img {
            let tex = ctx.load_texture(format!("w11ui_tab_shot_{k}"), img, egui::TextureOptions::LINEAR);
            st.shots.insert(k, Shot { tex, at: now });
            st.in_flight = None;
        }
    }
    // máy không trả ảnh (backend không hỗ trợ): thôi chờ
    if st.in_flight.as_ref().is_some_and(|f| now - f.at > 2.0) {
        st.in_flight = None;
        st.incoming.lock().unwrap().take();
    }
    // quên ảnh của tab đã đóng
    if st.shots.len() > tabs.len() {
        let keep: std::collections::HashSet<u64> = tabs.iter().map(key).collect();
        st.shots.retain(|k, _| keep.contains(k));
    }
    let Some(tab) = tabs.get(active) else { return };
    let k = key(tab);
    let stale = st.shots.get(&k).is_none_or(|s| now - s.at > REFRESH_S);
    let opening_now = st.opening == Some(now);
    if !st.open && !busy && (leaving || stale || opening_now) {
        capture(ctx, &mut st, content, now, frame);
    }
    if let Some(t) = st.opening {
        let fresh = st.shots.get(&k).is_some_and(|s| s.at >= t);
        if fresh || now - t > OPEN_WAIT_S {
            st.opening = None;
            st.open = true;
            st.prev_focus = ctx.memory(|m| m.focused());
        } else {
            ctx.request_repaint();
        }
    }
}

fn capture(ctx: &Context, st: &mut State, content: Rect, now: f64, frame: u64) {
    if st.in_flight.is_some() || content.width() < 1.0 || content.height() < 1.0 {
        return;
    }
    st.in_flight = Some(InFlight { at: now, frame, key: None });
    let ppp = ctx.pixels_per_point();
    let incoming = st.incoming.clone();
    let ctx2 = ctx.clone();
    ctx.request_screenshot(move |img| {
        if let Some(thumb) = crop_scale(&img, content, ppp) {
            *incoming.lock().unwrap() = Some(thumb);
        }
        ctx2.request_repaint();
    });
}

/// Cắt `r` (điểm) khỏi ảnh cả cửa sổ rồi thu nhỏ (trung bình từng khối) tới rộng ≤ THUMB_MAX_W.
fn crop_scale(img: &ColorImage, r: Rect, ppp: f32) -> Option<ColorImage> {
    let [iw, ih] = img.resolution();
    let x0 = ((r.min.x * ppp).round().max(0.0) as usize).min(iw);
    let y0 = ((r.min.y * ppp).round().max(0.0) as usize).min(ih);
    let x1 = ((r.max.x * ppp).round().max(0.0) as usize).min(iw);
    let y1 = ((r.max.y * ppp).round().max(0.0) as usize).min(ih);
    let (w, h) = (x1.checked_sub(x0)?, y1.checked_sub(y0)?);
    if w == 0 || h == 0 {
        return None;
    }
    let f = w.div_ceil(THUMB_MAX_W).max(1);
    let (tw, th) = ((w / f).max(1), (h / f).max(1));
    let mut px = Vec::with_capacity(tw * th);
    for ty in 0..th {
        for tx in 0..tw {
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for y in (y0 + ty * f)..(y0 + ty * f + f).min(y1) {
                for x in (x0 + tx * f)..(x0 + tx * f + f).min(x1) {
                    let c = img.pixels()[y * iw + x];
                    r += c.r() as u32;
                    g += c.g() as u32;
                    b += c.b() as u32;
                    n += 1;
                }
            }
            let n = n.max(1);
            px.push(Color32::from_rgb((r / n) as u8, (g / n) as u8, (b / n) as u8));
        }
    }
    Some(ColorImage::new([tw, th], px))
}

/// Nút "xem tất cả tab" (cạnh nút +): mở / đóng lưới.
pub(crate) fn toggle(ctx: &Context, active: usize) {
    let st = state(ctx);
    let mut st = st.lock().unwrap();
    if st.open || st.opening.is_some() {
        close_locked(ctx, &mut st);
    } else {
        st.opening = Some(ctx.input(|i| i.time));
        st.focus = active;
        ctx.request_repaint();
    }
}

fn close_locked(ctx: &Context, st: &mut State) {
    st.open = false;
    st.opening = None;
    if let Some(id) = st.prev_focus.take() {
        ctx.memory_mut(|m| m.request_focus(id));
    }
}

pub(crate) fn close(ctx: &Context) {
    let st = state(ctx);
    let mut st = st.lock().unwrap();
    if st.open || st.opening.is_some() {
        close_locked(ctx, &mut st);
    }
}

/// Vẽ lưới (nếu đang mở) phủ `content`. Trả về sự kiện như dải tab: chọn ô → `Select` (lưới
/// đóng), × hay chuột giữa → `Close`.
pub(crate) fn show(ctx: &Context, tabs: &[Tab<'_>], active: usize, content: Rect) -> Vec<TabEvent> {
    let mut ev = vec![];
    let st = state(ctx);
    let mut st = st.lock().unwrap();
    if !st.open {
        return ev;
    }
    if tabs.len() < 2 {
        close_locked(ctx, &mut st);
        return ev;
    }
    let n = tabs.len();
    st.focus = st.focus.min(n - 1);
    let id = Id::unique("w11ui_tab_overview_area");
    let closable = n > 1;
    let aspect = (content.height() / content.width().max(1.0)).clamp(0.4, 1.0);
    let inner_w = (content.width() - 2.0 * PAD).max(CARD_W * 0.5);
    let cols = (((inner_w + GAP) / (CARD_W + GAP)).round() as usize).clamp(1, n);
    let cw = ((inner_w - GAP * (cols - 1) as f32) / cols as f32).min(CARD_W * 1.5);
    let thumb_h = (cw * aspect).round();
    let card_h = thumb_h + tokens::SPACE_8 + ROW_H;

    // Phím: Esc đóng, mũi tên đi giữa các ô, Enter mở
    let mut open_focus = false;
    ctx.input_mut(|i| {
        if i.consume_key(egui::Modifiers::NONE, Key::Escape) {
            st.open = false;
        }
        if i.consume_key(egui::Modifiers::NONE, Key::ArrowRight) {
            st.focus = (st.focus + 1).min(n - 1);
        }
        if i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft) {
            st.focus = st.focus.saturating_sub(1);
        }
        if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
            st.focus = (st.focus + cols).min(n - 1);
        }
        if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
            st.focus = st.focus.saturating_sub(cols);
        }
        if i.consume_key(egui::Modifiers::NONE, Key::Enter) {
            open_focus = true;
        }
    });
    if !st.open {
        close_locked(ctx, &mut st);
        return ev;
    }
    if open_focus {
        ev.push(TabEvent::Select(st.focus));
    }
    let focus = st.focus;
    let mut new_focus = None;
    let appear = ctx.animate_bool_with_time(id.with("appear"), true, 0.12);

    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(content.min)
        .constrain(false)
        .show(ctx, |ui| {
            ui.multiply_opacity(appear);
            let c = tokens::colors(ui.visuals());
            // nền che nội dung và nuốt chuột
            let bg = ui.allocate_rect(content, Sense::click());
            ui.painter().rect_filled(content, 0.0, c.surface_title);
            ui.memory_mut(|m| m.request_focus(bg.id));
            let inner = content.shrink(PAD);
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(content.min.x, inner.min.y), content.max)), |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let rows = n.div_ceil(cols);
                    let grid_w = cw * cols as f32 + GAP * (cols - 1) as f32;
                    let x0 = content.center().x - grid_w / 2.0;
                    let (area, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), rows as f32 * card_h + (rows - 1) as f32 * GAP + PAD),
                        Sense::hover(),
                    );
                    for (i, tab) in tabs.iter().enumerate() {
                        let (row, col) = (i / cols, i % cols);
                        let card = Rect::from_min_size(
                            pos2(x0 + col as f32 * (cw + GAP), area.min.y + row as f32 * (card_h + GAP)),
                            vec2(cw, card_h),
                        );
                        if !ui.is_rect_visible(card) {
                            continue;
                        }
                        if let Some(e) = card_ui(ui, &st, tab, i, card, thumb_h, i == active, i == focus, closable) {
                            if let TabEvent::Select(j) = e {
                                new_focus = Some(j);
                            }
                            ev.push(e);
                        }
                    }
                });
            });
        });
    if let Some(j) = new_focus {
        st.focus = j;
    }
    if ev.iter().any(|e| matches!(e, TabEvent::Select(_))) {
        close_locked(ctx, &mut st);
    }
    ev
}

#[allow(clippy::too_many_arguments)]
fn card_ui(
    ui: &mut Ui,
    st: &State,
    tab: &Tab<'_>,
    i: usize,
    card: Rect,
    thumb_h: f32,
    is_active: bool,
    focused: bool,
    closable: bool,
) -> Option<TabEvent> {
    let c = tokens::colors(ui.visuals());
    let resp = ui.interact(card, ui.scope_id().with(("card", i)), Sense::click());
    let thumb = Rect::from_min_size(card.min, vec2(card.width(), thumb_h));
    let r = tokens::RADIUS_LG;
    let p = ui.painter();
    match st.shots.get(&key(tab)) {
        Some(s) => {
            // phủ kín ô, giữ tỉ lệ (cắt bớt phần thừa)
            let [tw, th] = s.tex.resolution();
            let (ia, ca) = (th as f32 / tw.max(1) as f32, thumb.height() / thumb.width());
            let uv = if ia > ca {
                let v = ca / ia;
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, v))
            } else {
                let u = ia / ca;
                Rect::from_min_max(pos2((1.0 - u) / 2.0, 0.0), pos2((1.0 + u) / 2.0, 1.0))
            };
            egui::Image::new(&s.tex).uv(uv).corner_radius(r).paint_at(ui, thumb);
        }
        None => {
            p.rect_filled(thumb, r, c.surface_window);
            let ir = Rect::from_center_size(thumb.center(), vec2(48.0, 48.0));
            if !crate::tabs::paint_icon(ui, ir, &tab.icon) {
                icons::paint(p, ir, Icon::NewTab, c.text_secondary);
            }
        }
    }
    let hot = resp.hovered();
    let (stroke, grow) = if is_active {
        (Stroke::new(2.0, c.accent), 1.0)
    } else if hot || focused {
        (Stroke::new(1.0, c.stroke_control_hover), 0.0)
    } else {
        (Stroke::new(1.0, c.stroke_divider), 0.0)
    };
    p.rect_stroke(thumb.expand(grow), r, stroke, egui::StrokeKind::Inside);
    if focused && !is_active {
        // focus bàn phím: vòng ngoài
        p.rect_stroke(thumb.expand(3.0), r + 3.0, Stroke::new(2.0, c.text_primary), egui::StrokeKind::Inside);
    }

    // hàng dưới: icon · tên · ×
    let row = Rect::from_min_max(pos2(card.min.x, thumb.max.y + tokens::SPACE_8), card.max);
    let ir = Rect::from_center_size(pos2(row.min.x + 10.0, row.center().y), vec2(16.0, 16.0));
    let text_x = if crate::tabs::paint_icon(ui, ir, &tab.icon) { ir.max.x + 8.0 } else { row.min.x + 2.0 };
    let close_rect = Rect::from_center_size(pos2(row.max.x - 12.0, row.center().y), vec2(24.0, 24.0));
    let text_rect = Rect::from_min_max(pos2(text_x, row.min.y), pos2(close_rect.min.x - 4.0, row.max.y));
    let col = if is_active { c.text_strong } else { c.text_primary };
    let galley = p.layout_no_wrap(tab.title.to_string(), egui::TextStyle::Body.resolve(ui.style()), col);
    let gy = row.center().y - galley.size().y / 2.0;
    p.with_clip_rect(text_rect.intersect(ui.clip_rect())).galley(pos2(text_rect.min.x, gy), galley, col);

    let cresp = ui.interact(close_rect, ui.scope_id().with(("card_close", i)), Sense::click());
    let show_x = closable && (hot || cresp.hovered() || is_active);
    if tab.modified && !(closable && (hot || cresp.hovered())) {
        ui.painter().circle_filled(close_rect.center(), 3.5, c.text_primary);
    } else if show_x {
        if cresp.hovered() {
            ui.painter().rect_filled(close_rect, tokens::RADIUS_SM, c.subtle_hover);
        }
        icons::paint(ui.painter(), Rect::from_center_size(close_rect.center(), vec2(10.0, 10.0)), Icon::Close, c.text_primary);
    }
    let out = if closable && (cresp.clicked() || resp.middle_clicked()) {
        Some(TabEvent::Close(i))
    } else if resp.clicked() {
        Some(TabEvent::Select(i))
    } else {
        None
    };
    if let Some(tip) = tab.tooltip {
        resp.on_hover_text(tip);
    }
    let _ = cresp.on_hover_text(t!("w11ui.close_tab").as_ref());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_scale_cuts_the_content_and_averages() {
        // 1000 × 600 px, nửa trên đen, nửa dưới trắng; ppp 2 → 500 × 300 điểm
        let (w, h) = (1000, 600);
        let px: Vec<Color32> = (0..w * h).map(|i| if i / w < 300 { Color32::BLACK } else { Color32::WHITE }).collect();
        let img = ColorImage::new([w, h], px);
        // bỏ 20 điểm trên cùng (thanh tiêu đề)
        let t = crop_scale(&img, Rect::from_min_max(pos2(0.0, 20.0), pos2(500.0, 300.0)), 2.0).unwrap();
        let [tw, th] = t.resolution();
        assert!(tw <= THUMB_MAX_W && tw >= THUMB_MAX_W / 2);
        assert_eq!(th, 560 / w.div_ceil(THUMB_MAX_W));
        assert_eq!(t.pixels()[0], Color32::BLACK);
        assert_eq!(t.pixels()[tw * th - 1], Color32::WHITE);
        assert!(crop_scale(&img, Rect::from_min_max(pos2(600.0, 0.0), pos2(700.0, 10.0)), 2.0).is_none());
    }
}
