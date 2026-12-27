//! Cửa sổ con của cửa sổ một app khác (xdg-foreign-unstable-v2, Wayland).
//!
//! App khác (vd. Firefox qua xdg-desktop-portal) "export" cửa sổ của nó và đưa ta một chuỗi
//! handle (`wayland:HANDLE` trong portal). Ở đây ta "import" handle đó trên cùng kết nối Wayland
//! của cửa sổ egui và đặt cửa sổ của ta làm con (transient) của nó: compositor đặt hộp thoại
//! nổi trên và căn giữa cửa sổ cha, thu nhỏ cùng cha.
//!
//! ```ignore
//! // trong ui(), khi đã có `frame` (giữ `Parent` sống cùng cửa sổ):
//! self.parent = w11ui::foreign::set_parent(frame, "wayland:abc...").ok();
//! ```

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_client::backend::ObjectId;
use wayland_client::protocol::{wl_registry, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::xdg::foreign::zv2::client::{
    zxdg_imported_v2::{self, ZxdgImportedV2},
    zxdg_importer_v2::ZxdgImporterV2,
};

#[derive(Default)]
struct State {
    importer: Option<(u32, u32)>,
    destroyed: bool,
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(st: &mut Self, _: &wl_registry::WlRegistry, ev: wl_registry::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = ev {
            if interface == "zxdg_importer_v2" {
                st.importer = Some((name, version));
            }
        }
    }
}
impl Dispatch<ZxdgImporterV2, ()> for State {
    fn event(_: &mut Self, _: &ZxdgImporterV2, _: <ZxdgImporterV2 as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ZxdgImportedV2, ()> for State {
    fn event(st: &mut Self, _: &ZxdgImportedV2, ev: zxdg_imported_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let zxdg_imported_v2::Event::Destroyed = ev {
            st.destroyed = true;
        }
    }
}

/// Quan hệ cha–con đang có hiệu lực; huỷ thì cửa sổ thôi là con (huỷ trước khi đóng cửa sổ).
pub struct Parent {
    conn: Connection,
    _queue: EventQueue<State>,
    importer: ZxdgImporterV2,
    imported: ZxdgImportedV2,
}

impl Drop for Parent {
    fn drop(&mut self) {
        self.imported.destroy();
        self.importer.destroy();
        let _ = self.conn.flush();
    }
}

/// Đặt cửa sổ chính của `frame` làm con của cửa sổ có handle `handle` (chuỗi export của
/// xdg-foreign v2; tiền tố `wayland:` của portal được bỏ đi). Lỗi nếu không chạy Wayland,
/// compositor không có `zxdg_importer_v2`, hoặc handle không hợp lệ (compositor báo `destroyed`).
pub fn set_parent(frame: &eframe::Frame, handle: &str) -> Result<Parent, String> {
    let handle = handle.strip_prefix("wayland:").unwrap_or(handle);
    if handle.is_empty() {
        return Err("empty handle".into());
    }
    let wh = frame.window_handle().map_err(|e| e.to_string())?.as_raw();
    let dh = frame.display_handle().map_err(|e| e.to_string())?.as_raw();
    let (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) = (wh, dh) else {
        return Err("xdg-foreign: not a Wayland window".into());
    };
    // SAFETY: con trỏ wl_display/wl_surface lấy từ winit, sống cùng cửa sổ.
    let backend = unsafe { wayland_client::backend::Backend::from_foreign_display(d.display.as_ptr().cast()) };
    let conn = Connection::from_backend(backend);
    let mut queue: EventQueue<State> = conn.new_event_queue();
    let qh = queue.handle();
    let registry = conn.display().get_registry(&qh, ());
    let mut st = State::default();
    queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
    let (name, version) = st.importer.ok_or("compositor has no zxdg_importer_v2")?;
    let importer: ZxdgImporterV2 = registry.bind(name, version.min(1), &qh, ());
    // SAFETY: wl_surface hợp lệ của cửa sổ chính.
    let sid = unsafe { ObjectId::from_ptr(WlSurface::interface(), w.surface.as_ptr().cast()) }.map_err(|e| e.to_string())?;
    let surface = WlSurface::from_id(&conn, sid).map_err(|e| e.to_string())?;
    let imported = importer.import_toplevel(handle.to_string(), &qh, ());
    imported.set_parent_of(&surface);
    queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
    if st.destroyed {
        imported.destroy();
        importer.destroy();
        let _ = conn.flush();
        return Err(format!("xdg-foreign: handle {handle} is not valid"));
    }
    Ok(Parent { conn, _queue: queue, importer, imported })
}
