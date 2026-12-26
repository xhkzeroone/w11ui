//! Kéo-thả file giữa ứng dụng và các app khác trên Wayland (`wl_data_device`, `text/uri-list`).
//!
//! winit chưa hỗ trợ DnD trên Wayland (không kéo ra, cũng không nhận file thả vào),
//! nên module này nói chuyện thẳng với compositor qua kết nối Wayland của cửa sổ.
//!
//! ```ignore
//! let mut dnd = Dnd::new(frame, ctx)?;   // một lần, khi đã có cửa sổ
//! for ev in dnd.poll() { ... }           // mỗi khung hình
//! dnd.start_drag(&paths);                // khi người dùng bắt đầu kéo một mục
//! ```

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_client::backend::ObjectId;
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_data_source::{self, WlDataSource};
use wayland_client::protocol::wl_pointer::{self, WlPointer};
use wayland_client::protocol::wl_registry;
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{event_created_child, Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};

use crate::xdg::file_uri;

const URI_LIST: &str = "text/uri-list";
const PLAIN: &str = "text/plain;charset=utf-8";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropAction {
    Copy,
    Move,
}

#[derive(Clone, Debug)]
pub enum DndEvent {
    /// Có thứ đang được kéo vào cửa sổ (vị trí theo điểm logic của cửa sổ).
    Hover { pos: egui::Pos2, files: bool },
    Leave,
    /// File được thả vào cửa sổ.
    Drop { paths: Vec<PathBuf>, pos: egui::Pos2, action: DropAction, from_self: bool },
    /// Lần kéo do ta khởi động đã xong. `None` = bị huỷ.
    DragFinished(Option<DropAction>),
}

/// (uri-list, plain text) của lần kéo đang diễn ra.
type Payload = Arc<Mutex<Option<(String, String)>>>;

pub struct State {
    globals: Vec<(u32, String, u32)>,
    press_serial: Arc<AtomicU32>,
    offers: HashMap<ObjectId, (Vec<String>, Option<DropAction>)>,
    current: Option<(WlDataOffer, f64, f64)>,
    tx: Sender<DndEvent>,
    ctx: egui::Context,
    conn: Connection,
    payload: Payload,
    source_action: Option<DropAction>,
}

impl State {
    fn emit(&self, e: DndEvent) {
        let _ = self.tx.send(e);
        self.ctx.request_repaint();
    }

    /// Thả: xin dữ liệu uri-list qua pipe; đọc ở thread riêng (bên gửi có thể chính là ta).
    fn receive_drop(&mut self, offer: WlDataOffer, x: f64, y: f64) {
        let (mimes, act) = self.offers.remove(&offer.id()).unwrap_or_default();
        if !mimes.iter().any(|m| m == URI_LIST) {
            offer.destroy();
            return;
        }
        let mut fds = [0; 2];
        // SAFETY: pipe2 ghi 2 fd hợp lệ khi trả 0.
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
            offer.destroy();
            return;
        }
        // SAFETY: fd vừa tạo, ta sở hữu.
        let (rfd, wfd) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        offer.receive(URI_LIST.into(), wfd.as_fd());
        drop(wfd);
        let _ = self.conn.flush();
        let (tx, ctx, conn) = (self.tx.clone(), self.ctx.clone(), self.conn.clone());
        let action = act.unwrap_or(DropAction::Copy);
        std::thread::spawn(move || {
            let mut data = String::new();
            let _ = std::fs::File::from(rfd).read_to_string(&mut data);
            let paths = parse_uri_list(&data);
            // Gửi Drop TRƯỚC khi finish(), để nó luôn đến trước DragFinished của chính ta
            if !paths.is_empty() {
                let _ = tx.send(DndEvent::Drop { paths, pos: egui::pos2(x as f32, y as f32), action, from_self: false });
                ctx.request_repaint();
            }
            if offer.version() >= 3 {
                offer.finish();
            }
            offer.destroy();
            let _ = conn.flush();
        });
    }
}

fn to_action(a: WEnum<DndAction>) -> Option<DropAction> {
    match a {
        WEnum::Value(v) if v.contains(DndAction::Move) => Some(DropAction::Move),
        WEnum::Value(v) if v.contains(DndAction::Copy) => Some(DropAction::Copy),
        _ => None,
    }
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

impl Dispatch<WlDataDeviceManager, ()> for State {
    fn event(_: &mut Self, _: &WlDataDeviceManager, _: <WlDataDeviceManager as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlPointer, ()> for State {
    fn event(st: &mut Self, _: &WlPointer, ev: wl_pointer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        // Cần serial của lần nhấn chuột để được phép start_drag
        if let wl_pointer::Event::Button { serial, state: WEnum::Value(wl_pointer::ButtonState::Pressed), .. } = ev {
            st.press_serial.store(serial, Ordering::Relaxed);
        }
    }
}

impl Dispatch<WlDataOffer, ()> for State {
    fn event(st: &mut Self, offer: &WlDataOffer, ev: wl_data_offer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let e = st.offers.entry(offer.id()).or_default();
        match ev {
            wl_data_offer::Event::Offer { mime_type } => e.0.push(mime_type),
            wl_data_offer::Event::Action { dnd_action } => e.1 = to_action(dnd_action),
            _ => {}
        }
    }
}

impl Dispatch<WlDataDevice, ()> for State {
    fn event(st: &mut Self, _: &WlDataDevice, ev: wl_data_device::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev {
            wl_data_device::Event::DataOffer { id } => {
                st.offers.insert(id.id(), (vec![], None));
            }
            wl_data_device::Event::Enter { serial, x, y, id, .. } => {
                if let Some(offer) = id {
                    let has_files = st.offers.get(&offer.id()).is_some_and(|o| o.0.iter().any(|m| m == URI_LIST));
                    if has_files {
                        offer.accept(serial, Some(URI_LIST.into()));
                        if offer.version() >= 3 {
                            offer.set_actions(DndAction::Copy | DndAction::Move, DndAction::Copy);
                        }
                    } else {
                        offer.accept(serial, None);
                    }
                    st.emit(DndEvent::Hover { pos: egui::pos2(x as f32, y as f32), files: has_files });
                    st.current = Some((offer, x, y));
                }
            }
            wl_data_device::Event::Motion { x, y, .. } => {
                if let Some(c) = &mut st.current {
                    c.1 = x;
                    c.2 = y;
                    let files = st.offers.get(&c.0.id()).is_some_and(|o| o.0.iter().any(|m| m == URI_LIST));
                    let e = DndEvent::Hover { pos: egui::pos2(x as f32, y as f32), files };
                    st.emit(e);
                }
            }
            wl_data_device::Event::Leave => {
                if let Some((offer, ..)) = st.current.take() {
                    st.offers.remove(&offer.id());
                    offer.destroy();
                }
                st.emit(DndEvent::Leave);
            }
            wl_data_device::Event::Drop => {
                if let Some((offer, x, y)) = st.current.take() {
                    st.receive_drop(offer, x, y);
                }
            }
            _ => {}
        }
    }

    event_created_child!(State, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
    ]);
}

impl Dispatch<WlDataSource, ()> for State {
    fn event(st: &mut Self, src: &WlDataSource, ev: wl_data_source::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev {
            wl_data_source::Event::Send { mime_type, fd } => {
                if let Some((uris, plain)) = st.payload.lock().unwrap().as_ref() {
                    let data = if mime_type == URI_LIST { uris.clone() } else { plain.clone() };
                    // Ghi ở thread phụ để không chặn nếu bên nhận đọc chậm
                    std::thread::spawn(move || {
                        let mut f = std::fs::File::from(fd);
                        let _ = f.write_all(data.as_bytes());
                    });
                }
            }
            wl_data_source::Event::Action { dnd_action } => st.source_action = to_action(dnd_action),
            wl_data_source::Event::Cancelled => {
                src.destroy();
                *st.payload.lock().unwrap() = None;
                st.emit(DndEvent::DragFinished(None));
            }
            wl_data_source::Event::DndFinished => {
                src.destroy();
                *st.payload.lock().unwrap() = None;
                st.emit(DndEvent::DragFinished(st.source_action.or(Some(DropAction::Copy))));
            }
            _ => {}
        }
    }
}

fn parse_uri_list(s: &str) -> Vec<PathBuf> {
    s.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.strip_prefix("file://"))
        .map(|rest| {
            // bỏ host (file://localhost/...)
            let path = if rest.starts_with('/') { rest } else { rest.find('/').map(|i| &rest[i..]).unwrap_or(rest) };
            PathBuf::from(percent_decode(path))
        })
        .collect()
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub struct Dnd {
    conn: Connection,
    qh: QueueHandle<State>,
    manager: WlDataDeviceManager,
    device: WlDataDevice,
    surface: WlSurface,
    _seat: WlSeat,
    _pointer: WlPointer,
    serial: Arc<AtomicU32>,
    payload: Payload,
    rx: Receiver<DndEvent>,
    dragging: Option<Vec<PathBuf>>,
}

impl Dnd {
    /// Chỉ hoạt động trên Wayland. Trên X11 trả lỗi (winit đã tự nhận file thả vào trên X11).
    pub fn new(frame: &eframe::Frame, ctx: &egui::Context) -> Result<Self, String> {
        let wh = frame.window_handle().map_err(|e| e.to_string())?.as_raw();
        let dh = frame.display_handle().map_err(|e| e.to_string())?.as_raw();
        let (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) = (wh, dh) else {
            return Err("DnD: not a Wayland window".into());
        };
        // SAFETY: con trỏ lấy từ winit, sống cùng cửa sổ.
        let backend = unsafe { wayland_client::backend::Backend::from_foreign_display(d.display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let mut queue: EventQueue<State> = conn.new_event_queue();
        let qh = queue.handle();
        let registry = conn.display().get_registry(&qh, ());
        let (tx, rx) = channel();
        let serial = Arc::new(AtomicU32::new(0));
        let payload: Payload = Arc::new(Mutex::new(None));
        let mut st = State {
            globals: vec![],
            press_serial: serial.clone(),
            offers: HashMap::new(),
            current: None,
            tx,
            ctx: ctx.clone(),
            conn: conn.clone(),
            payload: payload.clone(),
            source_action: None,
        };
        queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
        let find = |n: &str| st.globals.iter().find(|g| g.1 == n).map(|g| (g.0, g.2));
        let (sn, sv) = find("wl_seat").ok_or("no wl_seat")?;
        let (mn, mv) = find("wl_data_device_manager").ok_or("no wl_data_device_manager")?;
        let seat: WlSeat = registry.bind(sn, sv.min(5), &qh, ());
        let manager: WlDataDeviceManager = registry.bind(mn, mv.min(3), &qh, ());
        let pointer = seat.get_pointer(&qh, ());
        let device = manager.get_data_device(&seat, &qh, ());
        // SAFETY: wl_surface hợp lệ của cửa sổ chính.
        let sid = unsafe { ObjectId::from_ptr(WlSurface::interface(), w.surface.as_ptr().cast()) }.map_err(|e| e.to_string())?;
        let surface = WlSurface::from_id(&conn, sid).map_err(|e| e.to_string())?;
        queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
        // Thread riêng xử lý sự kiện DnD, để phản hồi compositor kịp thời kể cả khi UI đang rảnh.
        std::thread::Builder::new()
            .name("w11ui-dnd".into())
            .spawn(move || {
                while queue.blocking_dispatch(&mut st).is_ok() {}
            })
            .map_err(|e| e.to_string())?;
        Ok(Dnd { conn, qh, manager, device, surface, _seat: seat, _pointer: pointer, serial, payload, rx, dragging: None })
    }

    /// Đang kéo file (do app khởi động)?
    pub fn is_dragging(&self) -> bool {
        self.dragging.is_some()
    }

    /// Bắt đầu kéo các file ra ngoài. Gọi ngay khi egui báo `drag_started()` trên một mục.
    pub fn start_drag(&mut self, paths: &[PathBuf]) -> bool {
        let serial = self.serial.load(Ordering::Relaxed);
        if paths.is_empty() || serial == 0 {
            return false;
        }
        let uris: String = paths.iter().map(|p| file_uri(p) + "\r\n").collect();
        let plain = paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n");
        *self.payload.lock().unwrap() = Some((uris, plain));
        let src = self.manager.create_data_source(&self.qh, ());
        src.offer(URI_LIST.into());
        src.offer(PLAIN.into());
        src.offer("text/plain".into());
        if src.version() >= 3 {
            src.set_actions(DndAction::Copy | DndAction::Move);
        }
        self.device.start_drag(Some(&src), &self.surface, None, serial);
        self.dragging = Some(paths.to_vec());
        let _ = self.conn.flush();
        true
    }

    /// Lấy các sự kiện DnD mới. Gọi mỗi khung hình.
    pub fn poll(&mut self) -> Vec<DndEvent> {
        let mut out: Vec<DndEvent> = self.rx.try_iter().collect();
        for e in &mut out {
            if let DndEvent::Drop { paths, from_self, .. } = e {
                *from_self = self.dragging.as_ref().is_some_and(|d| d == paths);
            }
        }
        if out.iter().any(|e| matches!(e, DndEvent::DragFinished(_))) {
            self.dragging = None;
        }
        out
    }
}
