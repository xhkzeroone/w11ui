//! Đưa cửa sổ lên trước trên Wayland (`xdg_activation_v1`).
//!
//! KWin chặn cửa sổ tự giành focus: chỉ cửa sổ có *activation token* do compositor cấp cho một
//! app đang được dùng (kèm serial của lần nhấn chuột / phím gần nhất) mới được đưa lên. Vì vậy:
//!
//! - Khi mở app / file từ cửa sổ của ta ([`crate::xdg::launch`]), xin token ([`token`]) rồi đặt
//!   vào `XDG_ACTIVATION_TOKEN` của tiến trình con, như Plasma / Dolphin vẫn làm.
//! - Tiến trình con chuyển token đó cho cửa sổ đang mở ([`crate::instance::forward`]); cửa sổ
//!   đó dùng nó để tự đưa mình lên ([`Activation::activate`]).
//!
//! [`Activation`] thuộc về app (do [`crate::instance::Instance`] tạo và giữ), để luồng phụ của
//! nó dừng trước khi winit đóng `wl_display` (xem [`crate::wlthread`]).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_client::backend::ObjectId;
use wayland_client::protocol::wl_keyboard::{self, WlKeyboard};
use wayland_client::protocol::wl_pointer::{self, WlPointer};
use wayland_client::protocol::wl_registry;
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_token_v1::{self, XdgActivationTokenV1};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

/// Cửa sổ đang có [`Activation`]: để [`token`] dùng được ở bất cứ đâu trong app.
static CURRENT: Mutex<Option<Weak<Activation>>> = Mutex::new(None);

struct State {
    globals: Vec<(u32, String, u32)>,
    serial: Arc<AtomicU32>,
    tx: Sender<String>,
}

pub struct Activation {
    conn: Connection,
    qh: QueueHandle<State>,
    activation: XdgActivationV1,
    seat: WlSeat,
    surface: WlSurface,
    serial: Arc<AtomicU32>,
    rx: Mutex<Receiver<String>>,
    _pointer: WlPointer,
    _keyboard: Option<WlKeyboard>,
    _helper: Mutex<crate::wlthread::Helper>,
}

impl Activation {
    /// Chỉ trên Wayland, khi compositor có `xdg_activation_v1`. Cửa sổ này thành nơi [`token`]
    /// xin token.
    pub fn new(frame: &eframe::Frame) -> Result<Arc<Self>, String> {
        let wh = frame.window_handle().map_err(|e| e.to_string())?.as_raw();
        let dh = frame.display_handle().map_err(|e| e.to_string())?.as_raw();
        let (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) = (wh, dh) else {
            return Err("activation: not a Wayland window".into());
        };
        // SAFETY: con trỏ lấy từ winit, sống cùng cửa sổ.
        let backend = unsafe { wayland_client::backend::Backend::from_foreign_display(d.display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let mut queue: EventQueue<State> = conn.new_event_queue();
        let qh = queue.handle();
        let registry = conn.display().get_registry(&qh, ());
        let (tx, rx) = channel();
        let serial = Arc::new(AtomicU32::new(0));
        let mut st = State { globals: vec![], serial: serial.clone(), tx };
        queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
        let find = |n: &str| st.globals.iter().find(|g| g.1 == n).map(|g| (g.0, g.2));
        let (an, av) = find("xdg_activation_v1").ok_or("no xdg_activation_v1")?;
        let (sn, sv) = find("wl_seat").ok_or("no wl_seat")?;
        let activation: XdgActivationV1 = registry.bind(an, av.min(1), &qh, ());
        let seat: WlSeat = registry.bind(sn, sv.min(5), &qh, ());
        // Con trỏ / bàn phím riêng chỉ để biết serial của lần nhấn gần nhất (KWin đòi serial đó).
        let pointer = seat.get_pointer(&qh, ());
        let keyboard = Some(seat.get_keyboard(&qh, ()));
        // SAFETY: wl_surface hợp lệ của cửa sổ chính.
        let sid = unsafe { ObjectId::from_ptr(WlSurface::interface(), w.surface.as_ptr().cast()) }.map_err(|e| e.to_string())?;
        let surface = WlSurface::from_id(&conn, sid).map_err(|e| e.to_string())?;
        queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
        let helper = crate::wlthread::spawn("w11ui-activation", queue, st, ())?;
        let a = Arc::new(Activation {
            conn,
            qh,
            activation,
            seat,
            surface,
            serial,
            rx: Mutex::new(rx),
            _pointer: pointer,
            _keyboard: keyboard,
            _helper: Mutex::new(helper),
        });
        *CURRENT.lock().unwrap() = Some(Arc::downgrade(&a));
        Ok(a)
    }

    /// Đưa cửa sổ này lên trước bằng `token` (do app đã mở ta nhận từ compositor).
    pub fn activate(&self, token: &str) {
        self.activation.activate(token.to_string(), &self.surface);
        let _ = self.conn.flush();
    }

    /// Xin token để app / cửa sổ khác được đưa lên trước (đợi compositor tối đa 500 ms).
    pub fn token(&self) -> Option<String> {
        let rx = self.rx.lock().unwrap();
        while rx.try_recv().is_ok() {}
        let t: XdgActivationTokenV1 = self.activation.get_activation_token(&self.qh, ());
        let serial = self.serial.load(Ordering::Relaxed);
        if serial != 0 {
            t.set_serial(serial, &self.seat);
        }
        t.set_surface(&self.surface);
        t.commit();
        let _ = self.conn.flush();
        let got = rx.recv_timeout(Duration::from_millis(500)).ok();
        t.destroy();
        let _ = self.conn.flush();
        got
    }
}

impl Drop for Activation {
    fn drop(&mut self) {
        let mut cur = CURRENT.lock().unwrap();
        if cur.as_ref().is_some_and(|w| w.strong_count() == 0) {
            *cur = None;
        }
    }
}

/// Token cho một app sắp mở (đặt vào `XDG_ACTIVATION_TOKEN` của nó), nếu app này có cửa sổ
/// Wayland với [`Activation`].
pub fn token() -> Option<String> {
    let a = CURRENT.lock().unwrap().as_ref()?.upgrade()?;
    a.token()
}

/// Token mà app / desktop đã mở tiến trình này để lại (`XDG_ACTIVATION_TOKEN`, X11:
/// `DESKTOP_STARTUP_ID`).
pub fn token_from_env() -> Option<String> {
    ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|v| v.to_string_lossy().into_owned())
        .find(|v| !v.is_empty())
}

/// Phiên Wayland (winit chọn Wayland khi có `WAYLAND_DISPLAY`).
pub fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(st: &mut Self, _: &wl_registry::WlRegistry, ev: wl_registry::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = ev {
            st.globals.push((name, interface, version));
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(_: &mut Self, _: &WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlPointer, ()> for State {
    fn event(st: &mut Self, _: &WlPointer, ev: wl_pointer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_pointer::Event::Button { serial, state: WEnum::Value(wl_pointer::ButtonState::Pressed), .. } = ev {
            st.serial.store(serial, Ordering::Relaxed);
        }
    }
}

impl Dispatch<WlKeyboard, ()> for State {
    fn event(st: &mut Self, _: &WlKeyboard, ev: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_keyboard::Event::Key { serial, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } = ev {
            st.serial.store(serial, Ordering::Relaxed);
        }
    }
}

impl Dispatch<XdgActivationV1, ()> for State {
    fn event(_: &mut Self, _: &XdgActivationV1, _: <XdgActivationV1 as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<XdgActivationTokenV1, ()> for State {
    fn event(st: &mut Self, _: &XdgActivationTokenV1, ev: xdg_activation_token_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_activation_token_v1::Event::Done { token } = ev {
            let _ = st.tx.send(token);
        }
    }
}
