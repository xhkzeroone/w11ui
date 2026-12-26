//! Gắn menu DBus vào cửa sổ để Plasma Global Menu nhận ra.
//! - Wayland: giao thức `org_kde_kwin_appmenu` của KWin (set_address(service, path)).
//! - X11: gọi `com.canonical.AppMenu.Registrar.RegisterWindow(xid, path)`.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_client::protocol::{wl_registry, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols_plasma::appmenu::client::{
    org_kde_kwin_appmenu::OrgKdeKwinAppmenu, org_kde_kwin_appmenu_manager::OrgKdeKwinAppmenuManager,
};

#[derive(Default)]
pub struct WlState {
    manager: Option<(u32, u32)>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for WlState {
    fn event(
        state: &mut Self,
        _: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, version } = event {
            if interface == "org_kde_kwin_appmenu_manager" {
                state.manager = Some((name, version));
            }
        }
    }
}

impl Dispatch<OrgKdeKwinAppmenuManager, ()> for WlState {
    fn event(_: &mut Self, _: &OrgKdeKwinAppmenuManager, _: <OrgKdeKwinAppmenuManager as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<OrgKdeKwinAppmenu, ()> for WlState {
    fn event(_: &mut Self, _: &OrgKdeKwinAppmenu, _: <OrgKdeKwinAppmenu as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

/// Giữ các đối tượng Wayland sống suốt vòng đời cửa sổ.
pub enum Registration {
    Wayland {
        _conn: Connection,
        _queue: EventQueue<WlState>,
        _manager: OrgKdeKwinAppmenuManager,
        _menu: OrgKdeKwinAppmenu,
    },
    X11,
}

pub fn register(
    frame: &eframe::Frame,
    bus: &zbus::Connection,
    service: &str,
    path: &str,
) -> Result<Registration, String> {
    let wh = frame.window_handle().map_err(|e| e.to_string())?.as_raw();
    let dh = frame.display_handle().map_err(|e| e.to_string())?.as_raw();
    match (wh, dh) {
        (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) => {
            register_wayland(d.display.as_ptr(), w.surface.as_ptr(), service, path)
        }
        (RawWindowHandle::Xlib(w), _) => register_x11(bus, w.window as u32, path),
        (RawWindowHandle::Xcb(w), _) => register_x11(bus, w.window.get(), path),
        _ => Err("Nền tảng cửa sổ không hỗ trợ global menu".into()),
    }
}

fn register_wayland(
    display: *mut std::ffi::c_void,
    surface: *mut std::ffi::c_void,
    service: &str,
    path: &str,
) -> Result<Registration, String> {
    // SAFETY: con trỏ wl_display/wl_surface lấy từ winit, còn sống tới khi cửa sổ đóng.
    let backend = unsafe { wayland_backend::client::Backend::from_foreign_display(display.cast()) };
    let conn = Connection::from_backend(backend);
    let mut queue = conn.new_event_queue::<WlState>();
    let qh = queue.handle();
    let registry = conn.display().get_registry(&qh, ());
    let mut st = WlState::default();
    queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
    let (name, version) = st.manager.ok_or("KWin không cung cấp org_kde_kwin_appmenu_manager")?;
    let manager: OrgKdeKwinAppmenuManager = registry.bind(name, version.min(2), &qh, ());

    // SAFETY: như trên — surface là wl_surface hợp lệ của cửa sổ chính.
    let sid = unsafe { wayland_backend::client::ObjectId::from_ptr(WlSurface::interface(), surface.cast()) }
        .map_err(|e| e.to_string())?;
    let surface = WlSurface::from_id(&conn, sid).map_err(|e| e.to_string())?;
    let menu = manager.create(&surface, &qh, ());
    menu.set_address(service.to_string(), path.to_string());
    queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
    Ok(Registration::Wayland { _conn: conn, _queue: queue, _manager: manager, _menu: menu })
}

fn register_x11(bus: &zbus::Connection, xid: u32, path: &str) -> Result<Registration, String> {
    let p = zbus::zvariant::ObjectPath::try_from(path).map_err(|e| e.to_string())?;
    zbus::block_on(bus.call_method(
        Some("com.canonical.AppMenu.Registrar"),
        "/com/canonical/AppMenu/Registrar",
        Some("com.canonical.AppMenu.Registrar"),
        "RegisterWindow",
        &(xid, p),
    ))
    .map_err(|e| e.to_string())?;
    Ok(Registration::X11)
}
