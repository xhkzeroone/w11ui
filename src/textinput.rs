//! Bộ gõ (IME) qua `zwp_text_input_v3` có **surrounding text** (Wayland).
//!
//! winit 0.30 nói text-input-v3 nhưng không gửi `set_surrounding_text` và bỏ qua
//! `delete_surrounding_text`, nên bộ gõ kiểu "sửa chữ ngay tại chỗ" (fcitx5 Unikey/Bamboo
//! chế độ surrounding, ibus-bamboo…) không sửa được chữ đã gõ. Module này tự tạo một đối tượng
//! text-input riêng trên cùng kết nối Wayland của cửa sổ, gửi đoạn chữ quanh con trỏ cho bộ gõ,
//! và đổi các sự kiện của bộ gõ thành `egui::Event::Ime` (egui đã biết xử lý
//! `ImeEvent::DeleteSurrounding`). Text-input của winit thì bị tắt (xoá `PlatformOutput::ime`)
//! để chữ không bị nhận hai lần.
//!
//! Cách dùng (mỗi cửa sổ một [`TextInput`]):
//! ```ignore
//! // raw_input_hook:
//! ti.inject(raw);
//! // cuối ui(), sau khi đã vẽ TextEdit đang có focus:
//! ti.update(ctx, Some(Surrounding::new(&text, cursor, anchor)), multiline);
//! // hoặc, với ô nhập vẽ sâu trong UI: sau `TextEdit::show` gọi `textinput::field(ui, &out, &text)`,
//! // rồi cuối ui(): `ti.update(ctx, textinput::take_field(ctx), false)`.
//! ```

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use egui::{pos2, vec2, Color32, Stroke};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_client::backend::ObjectId;
use wayland_client::protocol::{wl_registry, wl_seat::WlSeat, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3::ZwpTextInputManagerV3,
    zwp_text_input_v3::{self, ChangeCause, ContentHint, ContentPurpose, PreeditHint as WlHint, ZwpTextInputV3},
};

/// Giao thức giới hạn một thông điệp ~4 KiB: gửi tối đa chừng này byte quanh con trỏ.
const MAX_SURROUNDING: usize = 3800;

/// Đoạn chữ quanh con trỏ (đúng như buffer, không gồm preedit).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surrounding {
    pub text: String,
    /// Vị trí con trỏ / đầu kia vùng chọn, tính bằng byte trong `text`.
    pub cursor: usize,
    pub anchor: usize,
}

impl Surrounding {
    /// Cắt một cửa sổ quanh con trỏ từ toàn bộ văn bản. `cursor`/`anchor` tính bằng ký tự
    /// (như `CCursor::index` của egui).
    pub fn new(full: &str, cursor_char: usize, anchor_char: usize) -> Self {
        let lo_c = cursor_char.min(anchor_char);
        let hi_c = cursor_char.max(anchor_char);
        let byte_of = |c: usize| full.char_indices().nth(c).map_or(full.len(), |(b, _)| b);
        let (lo_b, hi_b) = (byte_of(lo_c), byte_of(hi_c));
        let (cur_b, anc_b) = if cursor_char >= anchor_char { (hi_b, lo_b) } else { (lo_b, hi_b) };
        // vùng chọn quá dài: chỉ gửi quanh con trỏ
        let half = MAX_SURROUNDING / 2;
        let (mut start, mut end) = if hi_b - lo_b <= MAX_SURROUNDING - 200 {
            let room = (MAX_SURROUNDING - (hi_b - lo_b)) / 2;
            (lo_b.saturating_sub(room), (hi_b + room).min(full.len()))
        } else {
            (cur_b.saturating_sub(half), (cur_b + half).min(full.len()))
        };
        while !full.is_char_boundary(start) {
            start += 1;
        }
        while !full.is_char_boundary(end) {
            end -= 1;
        }
        let clamp = |b: usize| b.clamp(start, end) - start;
        Surrounding { text: full[start..end].to_string(), cursor: clamp(cur_b), anchor: clamp(anc_b) }
    }
}

/// Kiểu hiển thị bộ gõ yêu cầu cho một đoạn preedit (text-input-v3 bản 2, `preedit_hint`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    /// Preedit bình thường, thường gạch chân.
    Whole,
    /// Đoạn đang chọn/đang soạn (vd. từng ký tự khi chọn từ).
    Selection,
    /// Chữ đoán trước, người dùng chưa gõ.
    Prediction,
    Prefix,
    Suffix,
    SpellingError,
    ComposeError,
}

/// Preedit hiện tại: chữ, vị trí con trỏ trong preedit và các đoạn có hint (tính bằng ký tự).
/// Đoạn không có hint nào hiển thị như chữ thường.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Preedit {
    pub text: String,
    pub cursor: Option<std::ops::Range<usize>>,
    pub hints: Vec<(std::ops::Range<usize>, Hint)>,
}

#[derive(Default)]
struct Pending {
    preedit: Option<(String, i32, i32)>,
    hints: Vec<(u32, u32, Hint)>,
    commit: Option<String>,
    delete: Option<(u32, u32)>,
}

struct State {
    manager: Option<(u32, u32)>,
    seat: Option<(u32, u32)>,
    surface: ObjectId,
    pending: Pending,
    tx: Sender<Vec<egui::Event>>,
    ctx: egui::Context,
    /// Surrounding đã gửi lần cuối (để đổi byte → ký tự khi bộ gõ xoá chữ).
    sent: Arc<Mutex<Option<Surrounding>>>,
    focused: Arc<AtomicBool>,
    preediting: Arc<AtomicBool>,
    current: Arc<Mutex<Option<Preedit>>>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(st: &mut Self, _: &wl_registry::WlRegistry, ev: wl_registry::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = ev {
            match interface.as_str() {
                "zwp_text_input_manager_v3" => st.manager = Some((name, version)),
                "wl_seat" if st.seat.is_none() => st.seat = Some((name, version)),
                _ => {}
            }
        }
    }
}
impl Dispatch<WlSeat, ()> for State {
    fn event(_: &mut Self, _: &WlSeat, _: <WlSeat as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ZwpTextInputManagerV3, ()> for State {
    fn event(_: &mut Self, _: &ZwpTextInputManagerV3, _: <ZwpTextInputManagerV3 as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwpTextInputV3, ()> for State {
    fn event(st: &mut Self, _: &ZwpTextInputV3, ev: zwp_text_input_v3::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        use zwp_text_input_v3::Event as E;
        match ev {
            E::Enter { surface } => {
                if surface.id() == st.surface {
                    st.focused.store(true, Ordering::Relaxed);
                    st.ctx.request_repaint();
                }
            }
            E::Leave { surface } => {
                if surface.id() == st.surface {
                    st.focused.store(false, Ordering::Relaxed);
                    st.ctx.request_repaint();
                }
            }
            E::PreeditString { text, cursor_begin, cursor_end } => {
                st.pending.preedit = text.filter(|t| !t.is_empty()).map(|t| (t, cursor_begin, cursor_end));
            }
            E::PreeditHint { start, end, hint } => {
                let h = match hint.into_result() {
                    Ok(WlHint::Whole) => Hint::Whole,
                    Ok(WlHint::Selection) => Hint::Selection,
                    Ok(WlHint::Prediction) => Hint::Prediction,
                    Ok(WlHint::Prefix) => Hint::Prefix,
                    Ok(WlHint::Suffix) => Hint::Suffix,
                    Ok(WlHint::SpellingError) => Hint::SpellingError,
                    Ok(WlHint::ComposeError) => Hint::ComposeError,
                    _ => return,
                };
                st.pending.hints.push((start, end, h));
            }
            E::CommitString { text } => st.pending.commit = Some(text.unwrap_or_default()),
            E::DeleteSurroundingText { before_length, after_length } => st.pending.delete = Some((before_length, after_length)),
            E::Done { .. } => st.apply(),
            _ => {}
        }
    }
}

impl State {
    /// Áp dụng theo thứ tự của giao thức: bỏ preedit, xoá quanh con trỏ, chèn commit, preedit mới.
    fn apply(&mut self) {
        let p = std::mem::take(&mut self.pending);
        let mut out = vec![];
        let had_preedit = self.preediting.load(Ordering::Relaxed);
        if had_preedit || p.preedit.is_none() {
            out.push(egui::Event::Ime(egui::ImeEvent::Preedit { text: String::new(), active_range_chars: None }));
        }
        if let Some((before, after)) = p.delete {
            let (b, a) = match self.sent.lock().unwrap().as_ref() {
                Some(s) => {
                    let lo = s.cursor.min(s.anchor);
                    let hi = s.cursor.max(s.anchor);
                    let from = lo.saturating_sub(before as usize);
                    let to = (hi + after as usize).min(s.text.len());
                    let chars = |a: usize, b: usize| s.text.get(a..b).map_or(b - a, |t| t.chars().count());
                    (chars(from, lo), chars(hi, to))
                }
                // không biết chữ quanh con trỏ: coi như ASCII
                None => (before as usize, after as usize),
            };
            if b > 0 || a > 0 {
                out.push(egui::Event::Ime(egui::ImeEvent::DeleteSurrounding { before_chars: b, after_chars: a }));
            }
            // chữ đã đổi: lần gửi sau phải là bản mới
            *self.sent.lock().unwrap() = None;
        }
        if let Some(c) = p.commit {
            out.push(egui::Event::Ime(egui::ImeEvent::Commit(c)));
        }
        self.preediting.store(p.preedit.is_some(), Ordering::Relaxed);
        *self.current.lock().unwrap() = None;
        if let Some((text, cb, ce)) = p.preedit {
            let to_char = |b: i64| -> Option<usize> {
                let b = usize::try_from(b).ok()?;
                text.get(..b).map(|s| s.chars().count())
            };
            let range = match (to_char(cb as i64), to_char(ce as i64)) {
                (Some(a), Some(b)) => Some(a.min(b)..a.max(b)),
                _ => None,
            };
            let hints = p
                .hints
                .iter()
                .filter_map(|&(a, b, h)| Some((to_char(a as i64)?..to_char(b as i64)?, h)))
                .filter(|(r, _)| r.start < r.end)
                .collect();
            *self.current.lock().unwrap() = Some(Preedit { text: text.clone(), cursor: range.clone(), hints });
            out.push(egui::Event::Ime(egui::ImeEvent::Preedit { text, active_range_chars: range }));
        }
        if !out.is_empty() {
            let _ = self.tx.send(out);
            self.ctx.request_repaint();
        }
    }
}

#[derive(Default, PartialEq)]
struct Sent {
    enabled: bool,
    rect: Option<[i32; 4]>,
    purpose: Option<egui::IMEPurpose>,
}

/// Một text-input-v3 cho cửa sổ chính.
pub struct TextInput {
    conn: Connection,
    ti: ZwpTextInputV3,
    rx: Receiver<Vec<egui::Event>>,
    sent: Arc<Mutex<Option<Surrounding>>>,
    focused: Arc<AtomicBool>,
    preediting: Arc<AtomicBool>,
    state: Sent,
    /// Phiên bản text-input-v3 đã bind (2 = có `preedit_hint`).
    version: u32,
    current: Arc<Mutex<Option<Preedit>>>,
    /// Vừa có sự kiện từ bộ gõ: lần gửi surrounding tới là do bộ gõ đổi chữ.
    by_ime: bool,
    multiline: bool,
}

impl TextInput {
    /// Chỉ chạy trên Wayland và khi compositor có `zwp_text_input_manager_v3`.
    pub fn new(frame: &eframe::Frame, ctx: &egui::Context) -> Result<Self, String> {
        let wh = frame.window_handle().map_err(|e| e.to_string())?.as_raw();
        let dh = frame.display_handle().map_err(|e| e.to_string())?.as_raw();
        let (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) = (wh, dh) else {
            return Err("text-input: not a Wayland window".into());
        };
        // SAFETY: con trỏ wl_display/wl_surface lấy từ winit, sống cùng cửa sổ.
        let backend = unsafe { wayland_client::backend::Backend::from_foreign_display(d.display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let mut queue: EventQueue<State> = conn.new_event_queue();
        let qh = queue.handle();
        let registry = conn.display().get_registry(&qh, ());
        // SAFETY: wl_surface hợp lệ của cửa sổ chính.
        let sid = unsafe { ObjectId::from_ptr(WlSurface::interface(), w.surface.as_ptr().cast()) }.map_err(|e| e.to_string())?;
        let (tx, rx) = channel();
        let sent = Arc::new(Mutex::new(None));
        let focused = Arc::new(AtomicBool::new(false));
        let preediting = Arc::new(AtomicBool::new(false));
        let current = Arc::new(Mutex::new(None));
        let mut st = State {
            manager: None,
            seat: None,
            surface: sid,
            pending: Pending::default(),
            tx,
            ctx: ctx.clone(),
            sent: sent.clone(),
            focused: focused.clone(),
            preediting: preediting.clone(),
            current: current.clone(),
        };
        queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
        let (mn, mv) = st.manager.ok_or("compositor has no zwp_text_input_manager_v3")?;
        let version = mv.min(2);
        let (sn, sv) = st.seat.ok_or("no wl_seat")?;
        let manager: ZwpTextInputManagerV3 = registry.bind(mn, version, &qh, ());
        let seat: WlSeat = registry.bind(sn, sv.min(5), &qh, ());
        let ti = manager.get_text_input(&seat, &qh, ());
        queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
        std::thread::Builder::new()
            .name("w11ui-textinput".into())
            .spawn(move || {
                let _keep = (manager, seat);
                while queue.blocking_dispatch(&mut st).is_ok() {}
            })
            .map_err(|e| e.to_string())?;
        // Preedit do module này vẽ (theo hint của bộ gõ), không dùng gạch chân mặc định của egui
        plain_preedit(ctx);
        ctx.data_mut(|d| d.insert_temp(shared_id(), Shared { current: current.clone(), version }));
        Ok(TextInput { conn, ti, rx, sent, focused, preediting, state: Sent::default(), version, current, by_ime: false, multiline: false })
    }

    /// Gọi trong `eframe::App::raw_input_hook`: thêm các sự kiện bộ gõ vào khung hình này.
    pub fn inject(&mut self, raw: &mut egui::RawInput) {
        for evs in self.rx.try_iter() {
            self.by_ime = true;
            raw.events.extend(evs);
        }
    }

    /// Gọi ở cuối `ui()`. `surrounding` = chữ quanh con trỏ của ô đang có focus (None nếu
    /// không biết). Dùng `PlatformOutput::ime` mà TextEdit đã đặt để biết có ô nhập đang focus
    /// và vị trí con trỏ, rồi xoá nó để winit không bật text-input của riêng nó.
    /// `multiline`: ô đang focus là ô nhiều dòng (báo cho bộ gõ qua content hint).
    pub fn update(&mut self, ctx: &egui::Context, surrounding: Option<Surrounding>, multiline: bool) {
        let ime = ctx.output_mut(|o| o.ime.take());
        let want = ime.is_some() && self.focused.load(Ordering::Relaxed);
        if !want {
            if self.state.enabled {
                self.ti.disable();
                self.ti.commit();
                self.state = Sent::default();
                *self.sent.lock().unwrap() = None;
                let _ = self.conn.flush();
            }
            return;
        }
        let ime = ime.unwrap();
        let mut changed = false;
        if !self.state.enabled {
            self.ti.enable();
            self.state = Sent { enabled: true, ..Default::default() };
            *self.sent.lock().unwrap() = None;
            changed = true;
        }
        if self.state.purpose != Some(ime.purpose) || self.multiline != multiline {
            let (mut hint, purpose) = match ime.purpose {
                egui::IMEPurpose::Password => (ContentHint::SensitiveData | ContentHint::HiddenText, ContentPurpose::Password),
                egui::IMEPurpose::Terminal => (ContentHint::None, ContentPurpose::Terminal),
                _ => (ContentHint::None, ContentPurpose::Normal),
            };
            if multiline {
                hint |= ContentHint::Multiline;
            }
            if self.version >= 2 {
                // preedit được hiện ngay trong ô nhập, theo hint của bộ gõ
                hint |= ContentHint::PreeditShown;
            }
            self.ti.set_content_type(hint, purpose);
            self.state.purpose = Some(ime.purpose);
            self.multiline = multiline;
            changed = true;
        }
        // Toạ độ bề mặt (logic) = điểm egui × zoom
        let z = ctx.zoom_factor();
        let r = ime.cursor_rect;
        let rect = [(r.min.x * z) as i32, (r.min.y * z) as i32, (r.width() * z).max(1.0) as i32, (r.height() * z).max(1.0) as i32];
        if self.state.rect != Some(rect) {
            self.ti.set_cursor_rectangle(rect[0], rect[1], rect[2], rect[3]);
            self.state.rect = Some(rect);
            changed = true;
        }
        // Đang có preedit thì buffer của egui chứa cả preedit: không gửi surrounding lúc đó
        if !self.preediting.load(Ordering::Relaxed) && ime.purpose != egui::IMEPurpose::Password {
            if let Some(s) = surrounding {
                let mut sent = self.sent.lock().unwrap();
                if sent.as_ref() != Some(&s) {
                    self.ti.set_surrounding_text(s.text.clone(), s.cursor as i32, s.anchor as i32);
                    self.ti.set_text_change_cause(if self.by_ime { ChangeCause::InputMethod } else { ChangeCause::Other });
                    *sent = Some(s);
                    changed = true;
                }
            }
        }
        self.by_ime = false;
        if changed {
            self.ti.commit();
            let _ = self.conn.flush();
        }
    }
}

/// Preedit (chữ đang soạn của bộ gõ) hiển thị như chữ thường: không gạch chân, vẫn có con trỏ
/// trong preedit. Áp cho cả theme sáng lẫn tối; gọi một lần sau `style::install`.
pub fn plain_preedit(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        let ime = &mut s.visuals.ime_composition;
        ime.active_underline_stroke = egui::Stroke::NONE;
        ime.inactive_underline_stroke = egui::Stroke::NONE;
        ime.legacy_visuals = false;
    });
}

impl TextInput {
    /// Preedit đang hiện (nếu có).
    pub fn preedit(&self) -> Option<Preedit> {
        self.current.lock().unwrap().clone()
    }

    /// Vẽ preedit theo yêu cầu của bộ gõ, ngay sau `TextEdit::show` của ô đang focus.
    /// - text-input-v3 bản 2: mỗi đoạn theo `preedit_hint` của nó (gạch chân, tô nền, gạch đỏ…);
    ///   đoạn không có hint thì để nguyên như chữ thường.
    /// - bản 1 (không có cách báo kiểu hiển thị): gạch chân cả preedit như thường lệ.
    pub fn paint_preedit(&self, ui: &egui::Ui, out: &egui::text_edit::TextEditOutput) {
        if let Some(p) = self.preedit() {
            paint(ui, out, &p, self.version);
        }
    }
}

/// Dữ liệu dùng chung qua `egui::Context` để [`field`] chạy được ở bất kỳ đâu trong `ui()`.
#[derive(Clone)]
struct Shared {
    current: Arc<Mutex<Option<Preedit>>>,
    version: u32,
}

fn shared_id() -> egui::Id {
    egui::Id::unique("w11ui-textinput-shared")
}

fn field_id() -> egui::Id {
    egui::Id::unique("w11ui-textinput-field")
}

/// Cho các ô nhập vẽ ở sâu trong UI (không cầm được [`TextInput`]): gọi ngay sau
/// `TextEdit::show(ui)` với chữ của ô. Nếu ô có focus thì vẽ preedit theo hint của bộ gõ và
/// nhớ chữ quanh con trỏ cho [`take_field`]. Không có [`TextInput`] (X11…) thì không làm gì
/// ngoài việc nhớ chữ.
pub fn field(ui: &egui::Ui, out: &egui::text_edit::TextEditOutput, text: &str) {
    if !out.response.has_focus() {
        return;
    }
    let ctx = ui.ctx();
    if let Some(r) = out.cursor_range {
        let s = Surrounding::new(text, r.primary.index.0, r.secondary.index.0);
        ctx.data_mut(|d| d.insert_temp(field_id(), s));
    }
    if let Some(sh) = ctx.data(|d| d.get_temp::<Shared>(shared_id())) {
        let p = sh.current.lock().unwrap().clone();
        if let Some(p) = p {
            paint(ui, out, &p, sh.version);
        }
    }
}

/// Chữ quanh con trỏ mà [`field`] ghi trong khung hình này (rồi xoá đi), để đưa vào
/// [`TextInput::update`].
pub fn take_field(ctx: &egui::Context) -> Option<Surrounding> {
    ctx.data_mut(|d| {
        let s = d.get_temp::<Surrounding>(field_id());
        d.remove::<Surrounding>(field_id());
        s
    })
}

fn paint(ui: &egui::Ui, out: &egui::text_edit::TextEditOutput, p: &Preedit, version: u32) {
    let Some(range) = out.cursor_range else { return };
    let n = p.text.chars().count();
    let (a, b) = (range.primary.index.0.min(range.secondary.index.0), range.primary.index.0.max(range.secondary.index.0));
    // egui đặt vùng chọn đúng bằng preedit trong lúc soạn; khác thì không vẽ
    if n == 0 || b - a != n {
        return;
    }
    let v = ui.visuals();
    let text = v.text_color();
    let weak = v.weak_text_color();
    let red = Color32::from_rgb(0xE0, 0x40, 0x40);
    let segments: Vec<(std::ops::Range<usize>, Hint)> = if version >= 2 { p.hints.clone() } else { vec![(0..n, Hint::Whole)] };
    let painter = ui.painter_at(out.text_clip_rect);
    for (r, hint) in segments {
        for row in row_spans(&out.galley, a + r.start, a + r.end.min(n)) {
            let row = row.translate(out.galley_pos.to_vec2() - vec2(out.galley.rect.left(), 0.0));
            let y = row.max.y - 1.0;
            let line = |w: f32, c: Color32| {
                painter.hline(row.x_range(), y, Stroke::new(w, c));
            };
            match hint {
                Hint::Whole => line(1.0, text),
                Hint::Selection => {
                    painter.rect_filled(row, 2.0, v.selection.bg_fill);
                    line(2.0, v.selection.stroke.color);
                }
                Hint::Prediction => line(1.0, weak.gamma_multiply(0.7)),
                Hint::Prefix | Hint::Suffix => line(1.0, weak),
                Hint::SpellingError => {
                    let mut pts = vec![];
                    let mut x = row.min.x;
                    let mut up = true;
                    while x <= row.max.x {
                        pts.push(pos2(x, if up { y - 1.5 } else { y + 0.5 }));
                        x += 2.0;
                        up = !up;
                    }
                    painter.add(egui::Shape::line(pts, Stroke::new(1.0, red)));
                }
                Hint::ComposeError => line(1.5, red),
            }
        }
    }
}

/// Các dải (mỗi hàng một hình chữ nhật) mà đoạn ký tự [from, to) chiếm trong galley.
fn row_spans(galley: &egui::Galley, from: usize, to: usize) -> Vec<egui::Rect> {
    use egui::text::CCursor;
    let mut out: Vec<egui::Rect> = vec![];
    for c in from..to {
        let r0 = galley.pos_from_cursor(CCursor::new(c));
        let r1 = galley.pos_from_cursor(CCursor::new(c + 1));
        // ký tự cuối hàng: con trỏ sau nó nhảy xuống hàng dưới
        let x1 = if (r1.min.y - r0.min.y).abs() < 0.5 { r1.min.x } else { r0.min.x + r0.height() * 0.5 };
        let span = egui::Rect::from_min_max(pos2(r0.min.x, r0.min.y), pos2(x1.max(r0.min.x), r0.max.y));
        match out.last_mut() {
            Some(last) if (last.min.y - span.min.y).abs() < 0.5 && (last.max.x - span.min.x).abs() < 0.5 => last.max.x = span.max.x,
            _ => out.push(span),
        }
    }
    out
}
