//! Kéo-thả trên Wayland (`wl_data_device`):
//!
//! - File với các app khác (`text/uri-list`), cả kéo ra lẫn thả vào.
//! - Dữ liệu riêng của app (vd. tab, như Chrome): [`Dnd::start_drag_data`] với một kiểu MIME
//!   riêng, kèm ảnh đi theo con trỏ; bên nhận khai báo vùng chấp nhận bằng [`Dnd::set_accept`]
//!   (ngoài vùng đó thì từ chối, bên nguồn nhận `DragFinished(None)`).
//!
//! winit chưa hỗ trợ DnD trên Wayland, nên module này nói chuyện thẳng với compositor qua
//! kết nối Wayland của cửa sổ. Lưu ý: trong lúc kéo, cửa sổ nguồn không nhận được sự kiện
//! nhả chuột — xem [`Dnd::fix_input`].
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
use wayland_client::protocol::wl_buffer::{self, WlBuffer};
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_data_source::{self, WlDataSource};
use wayland_client::protocol::wl_pointer::{self, WlPointer};
use wayland_client::protocol::wl_registry;
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::protocol::wl_shm::{self, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::protocol::wl_surface::{self, WlSurface};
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
    /// Có thứ đang được kéo vào cửa sổ (vị trí theo điểm logic của bề mặt, chưa chia zoom).
    /// `mime` = kiểu dữ liệu riêng đã khai báo bằng [`Dnd::set_accept`], nếu là loại đó.
    Hover { pos: egui::Pos2, files: bool, mime: Option<String> },
    Leave,
    /// File được thả vào cửa sổ.
    Drop { paths: Vec<PathBuf>, pos: egui::Pos2, action: DropAction, from_self: bool },
    /// Dữ liệu riêng được thả vào (trong vùng chấp nhận).
    DropData { mime: String, data: String, pos: egui::Pos2, from_self: bool },
    /// Lần kéo do ta khởi động đã xong. `None` = bị huỷ/không ai nhận.
    DragFinished(Option<DropAction>),
}

/// Ảnh đi theo con trỏ khi kéo: RGBA (không nhân alpha), kích thước theo pixel thật.
pub struct DragImage {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
    /// Điểm của ảnh nằm dưới con trỏ (pixel).
    pub hotspot: [i32; 2],
    /// Tỉ lệ màn hình (pixel thật / điểm logic).
    pub scale: i32,
}

enum Payload {
    Files { uris: String, plain: String },
    Data { data: String },
}

type SharedPayload = Arc<Mutex<Option<Payload>>>;

/// Tiến trình lần kéo do ta khởi động, xem [`Dnd::drop_released`].
#[derive(Default)]
struct DragProgress {
    /// Lúc người dùng thả chuột (`dnd_drop_performed`)
    performed: Option<std::time::Instant>,
    /// Bên dưới con trỏ có cửa sổ nhận dữ liệu (`target` khác rỗng)
    accepted: bool,
}
type SharedProgress = Arc<Mutex<DragProgress>>;
/// Kiểu MIME riêng -> vùng chấp nhận (toạ độ bề mặt). `None` = cả cửa sổ.
type AcceptMap = Arc<Mutex<HashMap<String, Option<egui::Rect>>>>;

pub struct State {
    globals: Vec<(u32, String, u32)>,
    press_serial: Arc<AtomicU32>,
    offers: HashMap<ObjectId, (Vec<String>, Option<DropAction>)>,
    current: Option<(WlDataOffer, f64, f64)>,
    enter_serial: u32,
    tx: Sender<DndEvent>,
    ctx: egui::Context,
    conn: Connection,
    payload: SharedPayload,
    accept: AcceptMap,
    source_action: Option<DropAction>,
    progress: SharedProgress,
}

impl State {
    fn emit(&self, e: DndEvent) {
        let _ = self.tx.send(e);
        self.ctx.request_repaint();
    }

    /// Kiểu riêng (đã khai báo) mà offer mang theo, nếu có.
    fn custom_mime(&self, offer: &WlDataOffer) -> Option<String> {
        let acc = self.accept.lock().unwrap();
        self.offers.get(&offer.id()).and_then(|o| o.0.iter().find(|m| acc.contains_key(*m)).cloned())
    }

    fn in_zone(&self, mime: &str, x: f64, y: f64) -> bool {
        match self.accept.lock().unwrap().get(mime) {
            Some(Some(r)) => r.contains(egui::pos2(x as f32, y as f32)),
            Some(None) => true,
            None => false,
        }
    }

    /// Chấp nhận/từ chối theo vị trí hiện tại.
    fn update_accept(&self, offer: &WlDataOffer, x: f64, y: f64) -> (bool, Option<String>) {
        if let Some(m) = self.custom_mime(offer) {
            let ok = self.in_zone(&m, x, y);
            offer.accept(self.enter_serial, ok.then(|| m.clone()));
            if offer.version() >= 3 {
                if ok {
                    offer.set_actions(DndAction::Move, DndAction::Move);
                } else {
                    offer.set_actions(DndAction::empty(), DndAction::empty());
                }
            }
            return (false, Some(m));
        }
        let files = self.offers.get(&offer.id()).is_some_and(|o| o.0.iter().any(|m| m == URI_LIST));
        offer.accept(self.enter_serial, files.then(|| URI_LIST.to_string()));
        if offer.version() >= 3 && files {
            offer.set_actions(DndAction::Copy | DndAction::Move, DndAction::Copy);
        }
        (files, None)
    }

    /// Thả: xin dữ liệu qua pipe; đọc ở thread riêng (bên gửi có thể chính là ta).
    fn receive_drop(&mut self, offer: WlDataOffer, x: f64, y: f64) {
        let custom = self.custom_mime(&offer).filter(|m| self.in_zone(m, x, y));
        let (mimes, act) = self.offers.remove(&offer.id()).unwrap_or_default();
        if custom.is_none() && !mimes.iter().any(|m| m == URI_LIST) {
            offer.destroy();
            return;
        }
        let want = custom.clone().unwrap_or_else(|| URI_LIST.to_string());
        let mut fds = [0; 2];
        // SAFETY: pipe2 ghi 2 fd hợp lệ khi trả 0.
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
            offer.destroy();
            return;
        }
        // SAFETY: fd vừa tạo, ta sở hữu.
        let (rfd, wfd) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        offer.receive(want, wfd.as_fd());
        drop(wfd);
        let _ = self.conn.flush();
        let (tx, ctx, conn) = (self.tx.clone(), self.ctx.clone(), self.conn.clone());
        let action = act.unwrap_or(DropAction::Copy);
        std::thread::spawn(move || {
            let mut data = String::new();
            let _ = std::fs::File::from(rfd).read_to_string(&mut data);
            let pos = egui::pos2(x as f32, y as f32);
            // Gửi Drop TRƯỚC khi finish(), để nó luôn đến trước DragFinished của chính ta
            if let Some(mime) = custom {
                let _ = tx.send(DndEvent::DropData { mime, data, pos, from_self: false });
            } else {
                let paths = parse_uri_list(&data);
                if !paths.is_empty() {
                    let _ = tx.send(DndEvent::Drop { paths, pos, action, from_self: false });
                }
            }
            ctx.request_repaint();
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

impl Dispatch<WlCompositor, ()> for State {
    fn event(_: &mut Self, _: &WlCompositor, _: <WlCompositor as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlSurface, ()> for State {
    fn event(_: &mut Self, _: &WlSurface, _: wl_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlShm, ()> for State {
    fn event(_: &mut Self, _: &WlShm, _: wl_shm::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlShmPool, ()> for State {
    fn event(_: &mut Self, _: &WlShmPool, _: <WlShmPool as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlBuffer, ()> for State {
    fn event(_: &mut Self, b: &WlBuffer, ev: wl_buffer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = ev {
            b.destroy();
        }
    }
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
                    st.enter_serial = serial;
                    let (files, mime) = st.update_accept(&offer, x, y);
                    st.emit(DndEvent::Hover { pos: egui::pos2(x as f32, y as f32), files, mime });
                    st.current = Some((offer, x, y));
                }
            }
            wl_data_device::Event::Motion { x, y, .. } => {
                if let Some((offer, ..)) = st.current.clone() {
                    let (files, mime) = st.update_accept(&offer, x, y);
                    if let Some(c) = &mut st.current {
                        c.1 = x;
                        c.2 = y;
                    }
                    st.emit(DndEvent::Hover { pos: egui::pos2(x as f32, y as f32), files, mime });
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
                let data = match st.payload.lock().unwrap().as_ref() {
                    Some(Payload::Files { uris, plain }) => Some(if mime_type == URI_LIST { uris.clone() } else { plain.clone() }),
                    Some(Payload::Data { data, .. }) => Some(data.clone()),
                    None => None,
                };
                if let Some(data) = data {
                    // Ghi ở thread phụ để không chặn nếu bên nhận đọc chậm
                    std::thread::spawn(move || {
                        let mut f = std::fs::File::from(fd);
                        let _ = f.write_all(data.as_bytes());
                    });
                }
            }
            wl_data_source::Event::Action { dnd_action } => st.source_action = to_action(dnd_action),
            wl_data_source::Event::Target { mime_type } => st.progress.lock().unwrap().accepted = mime_type.is_some(),
            wl_data_source::Event::DndDropPerformed => {
                st.progress.lock().unwrap().performed = Some(std::time::Instant::now());
                st.ctx.request_repaint();
            }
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
    compositor: Option<WlCompositor>,
    shm: Option<WlShm>,
    _seat: WlSeat,
    _pointer: WlPointer,
    serial: Arc<AtomicU32>,
    payload: SharedPayload,
    accept: AcceptMap,
    rx: Receiver<DndEvent>,
    dragging: Option<Vec<PathBuf>>,
    dragging_data: Option<String>,
    icon: Option<WlSurface>,
    release_pending: bool,
    progress: SharedProgress,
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
        let payload: SharedPayload = Arc::new(Mutex::new(None));
        let accept: AcceptMap = Arc::new(Mutex::new(HashMap::new()));
        let progress: SharedProgress = Arc::default();
        let mut st = State {
            globals: vec![],
            press_serial: serial.clone(),
            offers: HashMap::new(),
            current: None,
            enter_serial: 0,
            tx,
            ctx: ctx.clone(),
            conn: conn.clone(),
            payload: payload.clone(),
            accept: accept.clone(),
            source_action: None,
            progress: progress.clone(),
        };
        queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
        let find = |n: &str| st.globals.iter().find(|g| g.1 == n).map(|g| (g.0, g.2));
        let (sn, sv) = find("wl_seat").ok_or("no wl_seat")?;
        let (mn, mv) = find("wl_data_device_manager").ok_or("no wl_data_device_manager")?;
        let seat: WlSeat = registry.bind(sn, sv.min(5), &qh, ());
        let manager: WlDataDeviceManager = registry.bind(mn, mv.min(3), &qh, ());
        let pointer = seat.get_pointer(&qh, ());
        let device = manager.get_data_device(&seat, &qh, ());
        let compositor: Option<WlCompositor> = find("wl_compositor").map(|(n, v)| registry.bind(n, v.min(4), &qh, ()));
        let shm: Option<WlShm> = find("wl_shm").map(|(n, v)| registry.bind(n, v.min(1), &qh, ()));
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
        Ok(Dnd {
            conn,
            qh,
            manager,
            device,
            surface,
            compositor,
            shm,
            _seat: seat,
            _pointer: pointer,
            serial,
            payload,
            accept,
            rx,
            dragging: None,
            dragging_data: None,
            icon: None,
            release_pending: false,
            progress,
        })
    }

    /// Đang kéo (do app khởi động)?
    pub fn is_dragging(&self) -> bool {
        self.dragging.is_some() || self.dragging_data.is_some()
    }

    /// Khai báo kiểu dữ liệu riêng mà cửa sổ này nhận, và vùng nhận (toạ độ bề mặt =
    /// điểm egui × zoom). Gọi mỗi khung hình nếu vùng thay đổi; `zone = None` = cả cửa sổ.
    pub fn set_accept(&self, mime: &str, zone: Option<egui::Rect>) {
        self.accept.lock().unwrap().insert(mime.to_string(), zone);
    }

    /// Bắt đầu kéo dữ liệu riêng (vd. một tab) kèm ảnh đi theo con trỏ.
    /// Kết quả: `DragFinished(Some(_))` nếu có cửa sổ nhận, `DragFinished(None)` nếu không.
    pub fn start_drag_data(&mut self, mime: &str, data: String, image: Option<DragImage>) -> bool {
        let serial = self.serial.load(Ordering::Relaxed);
        if serial == 0 {
            return false;
        }
        *self.payload.lock().unwrap() = Some(Payload::Data { data: data.clone() });
        *self.progress.lock().unwrap() = DragProgress::default();
        let src = self.manager.create_data_source(&self.qh, ());
        src.offer(mime.to_string());
        if src.version() >= 3 {
            src.set_actions(DndAction::Move);
        }
        let icon = image.and_then(|img| self.make_icon(&img));
        self.device.start_drag(Some(&src), &self.surface, icon.as_ref(), serial);
        if let Some(i) = &icon {
            i.commit();
        }
        self.icon = icon;
        self.dragging_data = Some(data);
        let _ = self.conn.flush();
        true
    }

    /// Lần kéo đang diễn ra đã được thả chưa: `Some((đã bao lâu, có cửa sổ nhận không))`.
    /// Compositor đôi khi báo kết thúc (`DragFinished`) chậm vài giây sau khi thả;
    /// app có thể dựa vào đây để xử lý ngay.
    pub fn drop_released(&self) -> Option<(std::time::Duration, bool)> {
        let p = self.progress.lock().unwrap();
        p.performed.map(|t| (t.elapsed(), p.accepted))
    }

    /// Tạo bề mặt icon kéo từ ảnh RGBA (qua bộ nhớ chia sẻ).
    fn make_icon(&self, img: &DragImage) -> Option<WlSurface> {
        let (comp, shm) = (self.compositor.as_ref()?, self.shm.as_ref()?);
        let [w, h] = img.size;
        if w == 0 || h == 0 || img.rgba.len() < w * h * 4 {
            return None;
        }
        let len = w * h * 4;
        // SAFETY: memfd_create với tên hằng; fd trả về ta sở hữu.
        let fd = unsafe { libc::memfd_create(c"w11ui-drag".as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return None;
        }
        // SAFETY: fd hợp lệ, vừa tạo.
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let mut file = std::fs::File::from(fd);
        // ARGB8888 little-endian = B,G,R,A; alpha nhân sẵn
        let mut px = Vec::with_capacity(len);
        for c in img.rgba[..len].chunks_exact(4) {
            let a = c[3] as u32;
            px.extend_from_slice(&[(c[2] as u32 * a / 255) as u8, (c[1] as u32 * a / 255) as u8, (c[0] as u32 * a / 255) as u8, c[3]]);
        }
        file.write_all(&px).ok()?;
        let pool = shm.create_pool(file.as_fd(), len as i32, &self.qh, ());
        let buf = pool.create_buffer(0, w as i32, h as i32, (w * 4) as i32, wl_shm::Format::Argb8888, &self.qh, ());
        pool.destroy();
        let s = comp.create_surface(&self.qh, ());
        let scale = img.scale.max(1);
        if s.version() >= 3 {
            s.set_buffer_scale(scale);
        }
        s.attach(Some(&buf), -img.hotspot[0] / scale, -img.hotspot[1] / scale);
        s.damage(0, 0, w as i32, h as i32);
        Some(s)
    }

    /// Gọi trong `eframe::App::raw_input_hook`: trong lúc kéo, compositor giữ chuột nên
    /// cửa sổ không nhận được sự kiện nhả nút — chèn một sự kiện nhả giả khi kéo xong,
    /// để egui không tưởng chuột vẫn đang giữ.
    pub fn fix_input(&mut self, raw: &mut egui::RawInput) {
        if self.release_pending {
            self.release_pending = false;
            let pos = raw
                .events
                .iter()
                .rev()
                .find_map(|e| if let egui::Event::PointerMoved(p) = e { Some(*p) } else { None })
                .unwrap_or(egui::Pos2::ZERO);
            raw.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            });
            raw.events.push(egui::Event::PointerGone);
        }
    }

    /// Bắt đầu kéo các file ra ngoài. Gọi ngay khi egui báo `drag_started()` trên một mục.
    pub fn start_drag(&mut self, paths: &[PathBuf]) -> bool {
        let serial = self.serial.load(Ordering::Relaxed);
        if paths.is_empty() || serial == 0 {
            return false;
        }
        let uris: String = paths.iter().map(|p| file_uri(p) + "\r\n").collect();
        let plain = paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n");
        *self.payload.lock().unwrap() = Some(Payload::Files { uris, plain });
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
            match e {
                DndEvent::Drop { paths, from_self, .. } => *from_self = self.dragging.as_ref().is_some_and(|d| d == paths),
                DndEvent::DropData { data, from_self, .. } => *from_self = self.dragging_data.as_ref() == Some(data),
                _ => {}
            }
        }
        if out.iter().any(|e| matches!(e, DndEvent::DragFinished(_))) {
            self.dragging = None;
            self.dragging_data = None;
            if let Some(i) = self.icon.take() {
                i.destroy();
            }
            self.release_pending = true;
        }
        out
    }
}
