//! Global menu cho KDE Plasma: xuất menu qua `com.canonical.dbusmenu`
//! và gắn vào cửa sổ (Wayland: `org_kde_kwin_appmenu`, X11: AppMenu Registrar).
//!
//! ```ignore
//! let mut menu = GlobalMenu::<MyAction>::start(&ctx)?;
//! // mỗi khung hình:
//! menu.attach(frame);
//! menu.set(vec![MenuItem::submenu("_File", vec![MenuItem::action("Quit", MyAction::Quit).shortcut(&["Control", "q"])])]);
//! for a in menu.poll() { /* xử lý */ }
//! ```

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use zbus::zvariant::{OwnedValue, Type, Value};

use crate::appmenu;

pub const MENU_PATH: &str = "/MenuBar";

#[derive(Clone, Debug, PartialEq)]
pub enum Toggle {
    Check(bool),
    Radio(bool),
}

/// Một mục menu. `A` là kiểu hành động của ứng dụng.
#[derive(Clone, Debug)]
pub struct MenuItem<A> {
    pub label: String,
    pub action: Option<A>,
    pub enabled: bool,
    pub separator: bool,
    pub toggle: Option<Toggle>,
    pub shortcut: Option<Vec<String>>,
    pub icon: Option<String>,
    pub children: Vec<MenuItem<A>>,
}

impl<A> MenuItem<A> {
    pub fn action(label: impl Into<String>, a: A) -> Self {
        MenuItem {
            label: label.into(),
            action: Some(a),
            enabled: true,
            separator: false,
            toggle: None,
            shortcut: None,
            icon: None,
            children: vec![],
        }
    }
    pub fn submenu(label: impl Into<String>, children: Vec<MenuItem<A>>) -> Self {
        MenuItem {
            label: label.into(),
            action: None,
            enabled: true,
            separator: false,
            toggle: None,
            shortcut: None,
            icon: None,
            children,
        }
    }
    pub fn separator() -> Self {
        MenuItem { separator: true, ..MenuItem::submenu("", vec![]) }
    }
    /// Phím tắt theo cú pháp dbusmenu, vd. `&["Control", "Shift", "n"]`.
    pub fn shortcut(mut self, keys: &[&str]) -> Self {
        self.shortcut = Some(keys.iter().map(|s| s.to_string()).collect());
        self
    }
    /// Tên icon theo icon theme của hệ thống (freedesktop), vd. `"edit-copy"`.
    pub fn icon(mut self, name: &str) -> Self {
        self.icon = Some(name.into());
        self
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    pub fn checked(mut self, b: bool) -> Self {
        self.toggle = Some(Toggle::Check(b));
        self
    }
    pub fn radio(mut self, b: bool) -> Self {
        self.toggle = Some(Toggle::Radio(b));
        self
    }
}

// --- Cây nội bộ (hành động thay bằng chỉ số u32) ---------------------------------------------

#[derive(Clone, Debug, PartialEq)]
struct Node {
    label: String,
    action: Option<u32>,
    enabled: bool,
    separator: bool,
    toggle: Option<Toggle>,
    shortcut: Option<Vec<String>>,
    icon: Option<String>,
    children: Vec<Node>,
}

fn convert<A: Clone>(item: &MenuItem<A>, table: &mut Vec<A>) -> Node {
    let action = item.action.clone().map(|a| {
        table.push(a);
        (table.len() - 1) as u32
    });
    Node {
        label: item.label.clone(),
        action,
        enabled: item.enabled,
        separator: item.separator,
        toggle: item.toggle.clone(),
        shortcut: item.shortcut.clone(),
        icon: item.icon.clone(),
        children: item.children.iter().map(|c| convert(c, table)).collect(),
    }
}

/// Cây đã đánh số id theo thứ tự duyệt (id 0 = gốc).
struct Built {
    root: Node,
    index: Vec<Vec<usize>>,
}

impl Built {
    fn new(root: Node) -> Self {
        let mut index = vec![vec![]];
        fn walk(n: &Node, path: &mut Vec<usize>, index: &mut Vec<Vec<usize>>) {
            for (i, c) in n.children.iter().enumerate() {
                path.push(i);
                index.push(path.clone());
                walk(c, path, index);
                path.pop();
            }
        }
        walk(&root, &mut vec![], &mut index);
        Built { root, index }
    }
    fn get(&self, id: i32) -> Option<&Node> {
        let path = self.index.get(usize::try_from(id).ok()?)?;
        let mut n = &self.root;
        for &i in path {
            n = n.children.get(i)?;
        }
        Some(n)
    }
    fn child_id(&self, parent: &[usize], i: usize) -> i32 {
        let mut p = parent.to_vec();
        p.push(i);
        self.index.iter().position(|x| *x == p).unwrap_or(0) as i32
    }
}

fn props(n: &Node, filter: &[String]) -> HashMap<String, Value<'static>> {
    let mut m: HashMap<String, Value<'static>> = HashMap::new();
    if n.separator {
        m.insert("type".into(), Value::from("separator"));
    } else {
        m.insert("label".into(), Value::from(n.label.clone()));
        if !n.enabled {
            m.insert("enabled".into(), Value::from(false));
        }
        if let Some(icon) = &n.icon {
            m.insert("icon-name".into(), Value::from(icon.clone()));
        }
        match &n.toggle {
            Some(Toggle::Check(b)) => {
                m.insert("toggle-type".into(), Value::from("checkmark"));
                m.insert("toggle-state".into(), Value::from(i32::from(*b)));
            }
            Some(Toggle::Radio(b)) => {
                m.insert("toggle-type".into(), Value::from("radio"));
                m.insert("toggle-state".into(), Value::from(i32::from(*b)));
            }
            None => {}
        }
        if let Some(k) = &n.shortcut {
            m.insert("shortcut".into(), Value::from(vec![k.clone()]));
        }
        if !n.children.is_empty() {
            m.insert("children-display".into(), Value::from("submenu"));
        }
    }
    if !filter.is_empty() {
        m.retain(|k, _| filter.iter().any(|f| f == k));
    }
    m
}

#[derive(Serialize, Type)]
struct Layout(i32, HashMap<String, Value<'static>>, Vec<Value<'static>>);

fn layout_of(b: &Built, id: i32, depth: i32, filter: &[String]) -> Layout {
    let node = b.get(id).unwrap_or(&b.root);
    let path = b.index.get(id as usize).cloned().unwrap_or_default();
    let mut children = Vec::new();
    if depth != 0 {
        for i in 0..node.children.len() {
            let Layout(a, p, c) = layout_of(b, b.child_id(&path, i), depth - 1, filter);
            children.push(Value::from((a, p, c)));
        }
    }
    Layout(id, props(node, filter), children)
}

struct Shared {
    built: Built,
    revision: u32,
    /// Bản (revision) mà widget Global Menu đã đọc của từng menu con, để `AboutToShow`
    /// biết nó cần đọc lại (nó giữ menu con đã đọc, `LayoutUpdated` chỉ làm mới cấp trên cùng).
    fetched: HashMap<i32, u32>,
}

struct MenuIface {
    shared: Arc<Mutex<Shared>>,
    tx: Sender<u32>,
    ctx: egui::Context,
    /// Có ai (widget Global Menu) đã đọc menu chưa.
    seen: Arc<std::sync::atomic::AtomicBool>,
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl MenuIface {
    fn get_layout(&self, parent_id: i32, recursion_depth: i32, property_names: Vec<String>) -> (u32, Layout) {
        if !self.seen.swap(true, std::sync::atomic::Ordering::Relaxed) {
            self.ctx.request_repaint();
        }
        let mut s = self.shared.lock().unwrap();
        let rev = s.revision;
        s.fetched.insert(parent_id, rev);
        (rev, layout_of(&s.built, parent_id, recursion_depth, &property_names))
    }

    fn get_group_properties(&self, ids: Vec<i32>, property_names: Vec<String>) -> Vec<(i32, HashMap<String, Value<'static>>)> {
        let s = self.shared.lock().unwrap();
        let ids: Vec<i32> = if ids.is_empty() { (0..s.built.index.len() as i32).collect() } else { ids };
        ids.into_iter().filter_map(|id| s.built.get(id).map(|n| (id, props(n, &property_names)))).collect()
    }

    fn get_property(&self, id: i32, name: String) -> zbus::fdo::Result<OwnedValue> {
        let s = self.shared.lock().unwrap();
        let n = s.built.get(id).ok_or_else(|| zbus::fdo::Error::InvalidArgs("id".into()))?;
        let v = props(n, &[name]).into_values().next().unwrap_or(Value::from(""));
        OwnedValue::try_from(v).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    fn event(&self, id: i32, event_id: String, _data: OwnedValue, _timestamp: u32) {
        if event_id != "clicked" {
            return;
        }
        let action = self.shared.lock().unwrap().built.get(id).and_then(|n| n.action);
        if let Some(a) = action {
            let _ = self.tx.send(a);
            self.ctx.request_repaint();
        }
    }

    fn event_group(&self, events: Vec<(i32, String, OwnedValue, u32)>) -> Vec<i32> {
        for (id, ev, data, ts) in events {
            self.event(id, ev, data, ts);
        }
        vec![]
    }

    /// Menu con sắp mở: `true` (cần đọc lại) khi menu đã đổi từ lần widget đọc nó.
    fn about_to_show(&self, id: i32) -> bool {
        let s = self.shared.lock().unwrap();
        s.fetched.get(&id) != Some(&s.revision)
    }

    fn about_to_show_group(&self, ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        let s = self.shared.lock().unwrap();
        let stale = ids.into_iter().filter(|id| s.fetched.get(id) != Some(&s.revision)).collect();
        (stale, vec![])
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn text_direction(&self) -> String {
        "ltr".into()
    }
    #[zbus(property)]
    fn status(&self) -> String {
        "normal".into()
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        vec![]
    }
}

/// Trạng thái gắn menu vào cửa sổ.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuStatus {
    Pending,
    Wayland,
    X11,
    Unavailable(String),
}

/// Global menu của một cửa sổ. Kiểu `A` là hành động của ứng dụng.
pub struct GlobalMenu<A> {
    conn: zbus::Connection,
    shared: Arc<Mutex<Shared>>,
    rx: Receiver<u32>,
    table: Vec<A>,
    reg: Option<appmenu::Registration>,
    status: MenuStatus,
    seen: Arc<std::sync::atomic::AtomicBool>,
}

impl<A: Clone> GlobalMenu<A> {
    /// Mở kết nối D-Bus (trên thread riêng) với menu rỗng.
    pub fn start(ctx: &egui::Context) -> Result<Self, String> {
        let shared = Arc::new(Mutex::new(Shared {
            built: Built::new(convert::<A>(&MenuItem::submenu("root", vec![]), &mut vec![])),
            revision: 1,
            fetched: HashMap::new(),
        }));
        let (tx, rx) = std::sync::mpsc::channel();
        let seen = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let iface = MenuIface { shared: shared.clone(), tx, ctx: ctx.clone(), seen: seen.clone() };
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("dbusmenu".into())
            .spawn(move || {
                zbus::block_on(async move {
                    let built = async {
                        zbus::connection::Builder::session()?
                            .internal_executor(false)
                            .serve_at(MENU_PATH, iface)?
                            .build()
                            .await
                    }
                    .await;
                    match built {
                        Ok(conn) => {
                            let _ = ready_tx.send(Ok(conn.clone()));
                            loop {
                                conn.executor().tick().await;
                            }
                        }
                        Err(e) => {
                            let _ = ready_tx.send(Err(e));
                        }
                    }
                })
            })
            .map_err(|e| e.to_string())?;
        let conn = ready_rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        Ok(GlobalMenu { conn, shared, rx, table: vec![], reg: None, status: MenuStatus::Pending, seen })
    }

    /// Gắn menu vào cửa sổ. Gọi được mỗi khung hình; chỉ chạy lần đầu.
    pub fn attach(&mut self, frame: &eframe::Frame) {
        if self.status != MenuStatus::Pending {
            return;
        }
        let service = self.conn.unique_name().map(|n| n.to_string()).unwrap_or_default();
        self.status = match appmenu::register(frame, &self.conn, &service, MENU_PATH) {
            Ok(r) => {
                let s = match r {
                    appmenu::Registration::Wayland { .. } => MenuStatus::Wayland,
                    appmenu::Registration::X11 => MenuStatus::X11,
                };
                self.reg = Some(r);
                s
            }
            Err(e) => MenuStatus::Unavailable(e),
        };
    }

    pub fn status(&self) -> &MenuStatus {
        &self.status
    }

    /// Menu đang hiện ở ngoài: đã gắn vào cửa sổ VÀ có widget Global Menu đã đọc nó
    /// (gắn được thôi chưa đủ: panel có thể không có widget). App có thể ẩn thanh menu riêng.
    pub fn is_shown(&self) -> bool {
        matches!(self.status, MenuStatus::Wayland | MenuStatus::X11) && self.seen.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Thay toàn bộ menu (các mục cấp cao nhất). Chỉ phát `LayoutUpdated` khi có thay đổi.
    pub fn set(&mut self, items: Vec<MenuItem<A>>) {
        let mut table = vec![];
        let root = convert(&MenuItem::submenu("root", items), &mut table);
        let rev = {
            let mut s = self.shared.lock().unwrap();
            if s.built.root == root {
                return;
            }
            s.built = Built::new(root);
            s.revision += 1;
            s.revision
        };
        self.table = table;
        let conn = self.conn.clone();
        std::thread::spawn(move || {
            let _ = zbus::block_on(conn.emit_signal(
                None::<zbus::names::BusName<'_>>,
                MENU_PATH,
                "com.canonical.dbusmenu",
                "LayoutUpdated",
                &(rev, 0i32),
            ));
        });
    }

    /// Các hành động người dùng đã bấm trên global menu kể từ lần gọi trước.
    pub fn poll(&self) -> Vec<A> {
        let mut out = vec![];
        while let Ok(i) = self.rx.try_recv() {
            if let Some(a) = self.table.get(i as usize) {
                out.push(a.clone());
            }
        }
        out
    }
}
