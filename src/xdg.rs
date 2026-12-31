//! Freedesktop helpers: MIME type detection (shared-mime-info), installed applications
//! (`.desktop` files), file associations (`mimeapps.list`), launching with field codes,
//! and icon-theme lookup — everything a file manager needs for "Open with".

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

// ---------------------------------------------------------------------------------------------
// XDG base directories

pub(crate) fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

fn env_dir(var: &str, default: impl FnOnce() -> PathBuf) -> PathBuf {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(default)
}

fn env_dirs(var: &str, default: &str) -> Vec<PathBuf> {
    let v = std::env::var(var).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.to_string());
    v.split(':').filter(|s| !s.is_empty()).map(PathBuf::from).collect()
}

pub fn config_home() -> PathBuf {
    env_dir("XDG_CONFIG_HOME", || home().join(".config"))
}

pub fn data_home() -> PathBuf {
    env_dir("XDG_DATA_HOME", || home().join(".local/share"))
}

/// `$XDG_DATA_HOME` + `$XDG_DATA_DIRS` (+ Flatpak exports), highest priority first.
pub fn data_dirs() -> Vec<PathBuf> {
    let mut v = vec![data_home()];
    v.extend(env_dirs("XDG_DATA_DIRS", "/usr/local/share:/usr/share"));
    for extra in [home().join(".local/share/flatpak/exports/share"), PathBuf::from("/var/lib/flatpak/exports/share")] {
        if !v.contains(&extra) {
            v.push(extra);
        }
    }
    v
}

/// Thư mục người dùng (xdg-user-dirs): `name` là `DESKTOP`, `DOCUMENTS`, `DOWNLOAD`, `PICTURES`,
/// `MUSIC`, `VIDEOS`, `TEMPLATES` hoặc `PUBLICSHARE`. Đọc `user-dirs.dirs`; không có thì dùng
/// tên tiếng Anh mặc định trong `$HOME`. Trả `None` nếu thư mục trỏ về chính `$HOME` (nghĩa
/// là "tắt" theo xdg-user-dirs). Không kiểm tra thư mục có tồn tại hay không.
pub fn user_dir(name: &str) -> Option<PathBuf> {
    let home = home();
    let key = format!("XDG_{name}_DIR");
    let text = fs::read_to_string(config_home().join("user-dirs.dirs")).unwrap_or_default();
    for l in text.lines() {
        let Some((k, v)) = l.trim().split_once('=') else { continue };
        if k.trim() != key {
            continue;
        }
        let v = v.trim().trim_matches('"');
        let p = match v.strip_prefix("$HOME") {
            Some(rest) => home.join(rest.trim_start_matches('/')),
            None if v.starts_with('/') => PathBuf::from(v),
            None => continue,
        };
        return (p != home).then_some(p);
    }
    let default = match name {
        "DESKTOP" => "Desktop",
        "DOCUMENTS" => "Documents",
        "DOWNLOAD" => "Downloads",
        "PICTURES" => "Pictures",
        "MUSIC" => "Music",
        "VIDEOS" => "Videos",
        "TEMPLATES" => "Templates",
        "PUBLICSHARE" => "Public",
        _ => return None,
    };
    Some(home.join(default))
}

/// Thư mục nhà của người dùng (`$HOME`).
pub fn home_dir() -> PathBuf {
    home()
}

// ---------------------------------------------------------------------------------------------
// MIME detection

struct MimeDb {
    /// (weight, pattern, mime, case_sensitive)
    globs: Vec<(u32, String, String, bool)>,
    /// child -> parents
    parents: HashMap<String, Vec<String>>,
    aliases: HashMap<String, String>,
    comments: HashMap<String, String>,
    /// mime -> tên icon chung (generic-icons), vd. text/x-rust -> text-x-generic
    generic: HashMap<String, String>,
    /// mime -> icon riêng do app khai báo (file `icons`, từ `<icon name=…/>` trong mime package)
    icons: HashMap<String, String>,
}

fn mime_db() -> &'static MimeDb {
    static DB: OnceLock<MimeDb> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = MimeDb { globs: vec![], parents: HashMap::new(), aliases: HashMap::new(), comments: HashMap::new(), generic: HashMap::new(), icons: HashMap::new() };
        for dir in data_dirs().iter().rev() {
            let m = dir.join("mime");
            if let Ok(t) = fs::read_to_string(m.join("globs2")) {
                for l in t.lines().filter(|l| !l.starts_with('#')) {
                    let f: Vec<&str> = l.splitn(4, ':').collect();
                    if f.len() >= 3 {
                        let cs = f.get(3).is_some_and(|x| x.contains("cs"));
                        db.globs.push((f[0].parse().unwrap_or(50), f[2].to_string(), f[1].to_string(), cs));
                    }
                }
            }
            if let Ok(t) = fs::read_to_string(m.join("subclasses")) {
                for l in t.lines() {
                    if let Some((c, p)) = l.split_once(' ') {
                        db.parents.entry(c.into()).or_default().push(p.into());
                    }
                }
            }
            if let Ok(t) = fs::read_to_string(m.join("icons")) {
                for l in t.lines() {
                    if let Some((mt, icon)) = l.split_once(':') {
                        db.icons.insert(mt.into(), icon.into());
                    }
                }
            }
            if let Ok(t) = fs::read_to_string(m.join("generic-icons")) {
                for l in t.lines() {
                    if let Some((mt, icon)) = l.split_once(':') {
                        db.generic.insert(mt.into(), icon.into());
                    }
                }
            }
            if let Ok(t) = fs::read_to_string(m.join("aliases")) {
                for l in t.lines() {
                    if let Some((a, c)) = l.split_once(' ') {
                        db.aliases.insert(a.into(), c.into());
                    }
                }
            }
        }
        // ưu tiên weight cao, rồi pattern dài
        db.globs.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.len().cmp(&a.1.len())));
        db
    })
}

fn glob_match(pat: &str, name: &str, cs: bool) -> bool {
    let (p, n) = if cs { (pat.to_string(), name.to_string()) } else { (pat.to_lowercase(), name.to_lowercase()) };
    if let Some(suffix) = p.strip_prefix('*') {
        if !suffix.contains(['*', '?', '[']) {
            return n.ends_with(suffix);
        }
    }
    if !p.contains(['*', '?', '[']) {
        return n == p;
    }
    if let Some(prefix) = p.strip_suffix('*') {
        if !prefix.contains(['*', '?', '[']) {
            return n.starts_with(prefix);
        }
    }
    false
}

/// MIME type chỉ theo tên file (không đọc file).
pub fn mime_from_name(name: &str) -> Option<String> {
    mime_db().globs.iter().find(|g| glob_match(&g.1, name, g.3)).map(|g| g.2.clone())
}

/// Các tên icon (theo icon theme) cho một MIME type, từ cụ thể đến chung:
/// `application/pdf` -> `application-pdf`, icon chung (generic-icons), kiểu cha, `<media>-x-generic`.
pub fn mime_icon_names(mime: &str) -> Vec<String> {
    let db = mime_db();
    let mut out = vec![];
    for m in mime_with_parents(mime) {
        if let Some(i) = db.icons.get(&m) {
            out.push(i.clone());
        }
        out.push(m.replace('/', "-"));
        if let Some(g) = db.generic.get(&m) {
            out.push(g.clone());
        }
    }
    if let Some((media, _)) = mime.split_once('/') {
        out.push(format!("{media}-x-generic"));
    }
    out.push("unknown".into());
    out.dedup();
    out
}

/// MIME type của một đường dẫn: theo tên (globs), không khớp thì đoán text/binary.
pub fn mime_of(path: &Path) -> String {
    let Ok(meta) = fs::metadata(path) else { return "application/octet-stream".into() };
    if meta.is_dir() {
        return "inode/directory".into();
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let db = mime_db();
    if let Some(g) = db.globs.iter().find(|g| glob_match(&g.1, &name, g.3)) {
        return g.2.clone();
    }
    if meta.len() == 0 {
        return "application/x-zerosize".into();
    }
    let mut buf = [0u8; 1024];
    let n = fs::File::open(path).and_then(|mut f| io::Read::read(&mut f, &mut buf)).unwrap_or(0);
    if buf[..n].starts_with(b"#!") || (!buf[..n].contains(&0) && std::str::from_utf8(&buf[..n]).is_ok()) {
        "text/plain".into()
    } else if buf[..n].starts_with(b"\x7fELF") {
        "application/x-executable".into()
    } else {
        "application/octet-stream".into()
    }
}

/// MIME type và tất cả các kiểu cha (vd. text/x-rust -> text/plain -> application/octet-stream).
pub fn mime_with_parents(mime: &str) -> Vec<String> {
    let db = mime_db();
    let canon = db.aliases.get(mime).cloned().unwrap_or_else(|| mime.to_string());
    let mut out = vec![canon.clone()];
    let mut i = 0;
    while i < out.len() {
        let cur = out[i].clone();
        let mut ps = db.parents.get(&cur).cloned().unwrap_or_default();
        if ps.is_empty() && cur.starts_with("text/") && cur != "text/plain" {
            ps.push("text/plain".into());
        }
        for p in ps {
            if !out.contains(&p) {
                out.push(p);
            }
        }
        i += 1;
    }
    out
}

/// Mô tả MIME type theo ngôn ngữ hiện tại (vd. "Rust source code"), nếu có.
pub fn mime_comment(mime: &str) -> Option<String> {
    let db = mime_db();
    if let Some(c) = db.comments.get(mime) {
        return Some(c.clone());
    }
    let (top, sub) = mime.split_once('/')?;
    for dir in data_dirs() {
        if let Ok(t) = fs::read_to_string(dir.join("mime").join(top).join(format!("{sub}.xml"))) {
            let lang = rust_i18n::locale().to_string();
            let localized = format!("<comment xml:lang=\"{lang}\">");
            let pick = |tag: &str| t.find(tag).and_then(|i| t[i + tag.len()..].split("</comment>").next().map(str::to_string));
            return pick(&localized).or_else(|| pick("<comment>"));
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Desktop entries

#[derive(Clone, Debug)]
pub struct DesktopApp {
    /// Desktop file ID, vd. `org.kde.kate.desktop`
    pub id: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub exec: String,
    pub icon: Option<String>,
    pub mime_types: Vec<String>,
    pub terminal: bool,
    pub no_display: bool,
    pub path: PathBuf,
}

fn parse_desktop(path: &Path, id: String, lang: &str) -> Option<DesktopApp> {
    let txt = fs::read_to_string(path).ok()?;
    let mut in_main = false;
    let mut kv: HashMap<String, String> = HashMap::new();
    for line in txt.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            kv.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    if kv.get("Type").map(String::as_str) != Some("Application") || kv.get("Hidden").is_some_and(|v| v == "true") {
        return None;
    }
    let loc = |key: &str| {
        kv.get(&format!("{key}[{lang}]"))
            .or_else(|| kv.get(&format!("{key}[{}]", lang.split('_').next().unwrap_or(lang))))
            .or_else(|| kv.get(key))
            .cloned()
    };
    Some(DesktopApp {
        id,
        name: loc("Name")?,
        generic_name: loc("GenericName"),
        exec: kv.get("Exec")?.clone(),
        icon: kv.get("Icon").cloned(),
        mime_types: kv.get("MimeType").map(|m| m.split(';').filter(|s| !s.is_empty()).map(String::from).collect()).unwrap_or_default(),
        terminal: kv.get("Terminal").is_some_and(|v| v == "true"),
        no_display: kv.get("NoDisplay").is_some_and(|v| v == "true"),
        path: path.to_path_buf(),
    })
}

#[derive(Default)]
struct Assoc {
    default: HashMap<String, Vec<String>>,
    added: HashMap<String, Vec<String>>,
    removed: HashMap<String, Vec<String>>,
}

fn parse_mimeapps(path: &Path, a: &mut Assoc, seen_default: &mut HashSet<String>) {
    let Ok(t) = fs::read_to_string(path) else { return };
    let mut sec = "";
    for line in t.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            sec = match line {
                "[Default Applications]" => "d",
                "[Added Associations]" => "a",
                "[Removed Associations]" => "r",
                _ => "",
            };
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let ids: Vec<String> = v.split(';').filter(|s| !s.is_empty()).map(String::from).collect();
        let k = k.trim().to_string();
        match sec {
            // file đầu tiên (ưu tiên cao nhất) thắng
            "d" if seen_default.insert(k.clone()) => {
                a.default.insert(k, ids);
            }
            "a" => a.added.entry(k).or_default().extend(ids),
            "r" => a.removed.entry(k).or_default().extend(ids),
            _ => {}
        }
    }
}

/// Danh sách ứng dụng đã cài + liên kết MIME. Tạo bằng [`AppDb::load`] (khá nhanh, nên cache lại).
pub struct AppDb {
    apps: Vec<DesktopApp>,
    by_id: HashMap<String, usize>,
    assoc: Assoc,
}

impl AppDb {
    pub fn load() -> Self {
        let lang = rust_i18n::locale().to_string();
        let mut apps = vec![];
        let mut by_id = HashMap::new();
        for dir in data_dirs() {
            let root = dir.join("applications");
            let mut stack = vec![root.clone()];
            while let Some(d) = stack.pop() {
                let Ok(rd) = fs::read_dir(&d) else { continue };
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.extension().is_some_and(|x| x == "desktop") {
                        let id = p.strip_prefix(&root).unwrap_or(&p).to_string_lossy().replace('/', "-");
                        if by_id.contains_key(&id) {
                            continue; // thư mục ưu tiên cao hơn đã có
                        }
                        if let Some(app) = parse_desktop(&p, id.clone(), &lang) {
                            by_id.insert(id, apps.len());
                            apps.push(app);
                        }
                    }
                }
            }
        }
        let mut assoc = Assoc::default();
        let mut seen = HashSet::new();
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
        let mut files = vec![];
        for d in desktop.split(':').filter(|s| !s.is_empty()) {
            files.push(config_home().join(format!("{d}-mimeapps.list")));
        }
        files.push(config_home().join("mimeapps.list"));
        for d in env_dirs("XDG_CONFIG_DIRS", "/etc/xdg") {
            files.push(d.join("mimeapps.list"));
        }
        for d in data_dirs() {
            files.push(d.join("applications/mimeapps.list"));
        }
        for f in files {
            parse_mimeapps(&f, &mut assoc, &mut seen);
        }
        AppDb { apps, by_id, assoc }
    }

    pub fn get(&self, id: &str) -> Option<&DesktopApp> {
        self.by_id.get(id).map(|&i| &self.apps[i])
    }

    /// Mọi ứng dụng hiển thị được, sắp theo tên.
    pub fn all(&self) -> Vec<&DesktopApp> {
        let mut v: Vec<&DesktopApp> = self.apps.iter().filter(|a| !a.no_display).collect();
        v.sort_by_key(|a| a.name.to_lowercase());
        v
    }

    /// Ứng dụng mặc định cho MIME type (theo mimeapps.list, có xét kiểu cha).
    pub fn default_for(&self, mime: &str) -> Option<&DesktopApp> {
        for m in mime_with_parents(mime) {
            if let Some(ids) = self.assoc.default.get(&m) {
                if let Some(a) = ids.iter().find_map(|id| self.get(id)) {
                    return Some(a);
                }
            }
            if let Some(a) = self.candidates(&m).into_iter().next() {
                return Some(a);
            }
        }
        None
    }

    fn candidates(&self, mime: &str) -> Vec<&DesktopApp> {
        let removed = self.assoc.removed.get(mime);
        let is_removed = |id: &str| removed.is_some_and(|r| r.iter().any(|x| x == id));
        let mut out: Vec<&DesktopApp> = vec![];
        let added = self.assoc.added.get(mime).into_iter().flatten().filter_map(|id| self.get(id));
        let declared = self.apps.iter().filter(|a| a.mime_types.iter().any(|m| m == mime));
        for a in added.chain(declared) {
            if !is_removed(&a.id) && !out.iter().any(|x| x.id == a.id) {
                out.push(a);
            }
        }
        out
    }

    /// Các ứng dụng mở được MIME type này: mặc định đứng đầu, rồi đến app cho kiểu cha.
    pub fn apps_for(&self, mime: &str) -> Vec<&DesktopApp> {
        let mut out: Vec<&DesktopApp> = vec![];
        if let Some(d) = self.default_for(mime) {
            out.push(d);
        }
        for m in mime_with_parents(mime) {
            if m == "application/octet-stream" && !out.is_empty() {
                break;
            }
            for a in self.candidates(&m) {
                if !out.iter().any(|x| x.id == a.id) {
                    out.push(a);
                }
            }
        }
        out
    }

    /// Đặt ứng dụng mặc định (ghi vào `~/.config/mimeapps.list`).
    pub fn set_default(&mut self, mime: &str, app_id: &str) -> io::Result<()> {
        let path = config_home().join("mimeapps.list");
        let txt = fs::read_to_string(&path).unwrap_or_default();
        let mut out = String::new();
        let mut in_default = false;
        let mut written = false;
        for line in txt.lines() {
            if line.trim_start().starts_with('[') {
                if in_default && !written {
                    out.push_str(&format!("{mime}={app_id};\n"));
                    written = true;
                }
                in_default = line.trim() == "[Default Applications]";
            } else if in_default && line.split_once('=').is_some_and(|(k, _)| k.trim() == mime) {
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        if !written {
            if !in_default {
                out.push_str("\n[Default Applications]\n");
            }
            out.push_str(&format!("{mime}={app_id};\n"));
        }
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, out)?;
        self.assoc.default.insert(mime.into(), vec![app_id.into()]);
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Launching

/// Tách dòng Exec theo quy tắc trích dẫn của Desktop Entry Spec.
fn split_exec(exec: &str) -> Vec<String> {
    let mut args = vec![];
    let mut cur = String::new();
    let mut in_q = false;
    let mut has = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                in_q = !in_q;
                has = true;
            }
            '\\' if in_q => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            ' ' | '\t' if !in_q => {
                if has || !cur.is_empty() {
                    args.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            _ => cur.push(c),
        }
    }
    if has || !cur.is_empty() {
        args.push(cur);
    }
    args
}

/// Mở thư mục chứa `p` trong trình quản lý file, chọn sẵn `p` (org.freedesktop.FileManager1,
/// Dolphin có hỗ trợ). Không có dịch vụ đó thì mở thư mục bằng `xdg-open`. Chạy trên luồng nền.
pub fn show_in_folder(p: &Path) {
    let p = p.to_path_buf();
    std::thread::spawn(move || {
        let shown = zbus::blocking::Connection::session().is_ok_and(|c| {
            c.call_method(
                Some("org.freedesktop.FileManager1"),
                "/org/freedesktop/FileManager1",
                Some("org.freedesktop.FileManager1"),
                "ShowItems",
                &(vec![file_uri(&p)], ""),
            )
            .is_ok()
        });
        if !shown {
            if let Some(dir) = p.parent() {
                let _ = open_detached(dir);
            }
        }
    });
}

/// Mở `target` (file, thư mục, URL) bằng app mặc định, tách khỏi app này, kèm activation token
/// mới ([`crate::activation::token`]) để cửa sổ của app đó được đưa lên trước, kể cả khi nó chỉ
/// thêm một tab vào cửa sổ đang mở.
///
/// File / thư mục cục bộ: chạy thẳng app mặc định ([`launch`]), vì `xdg-open` trên Plasma đi
/// qua `kde-open` (KIO), làm rơi mất token. Còn lại (URL, không có app mặc định): `xdg-open`;
/// không có token thì bỏ token cũ app này thừa hưởng lúc được mở (đã dùng rồi).
pub fn open_detached(target: impl AsRef<std::ffi::OsStr>) -> io::Result<()> {
    let target = target.as_ref();
    let path = Path::new(target);
    if path.is_absolute() && path.exists() {
        let db = AppDb::load();
        if let Some(app) = db.default_for(&mime_of(path)) {
            return launch(app, &[path.to_path_buf()]);
        }
    }
    let mut cmd = Command::new("xdg-open");
    cmd.arg(target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0);
    match crate::activation::token() {
        Some(t) => cmd.env("XDG_ACTIVATION_TOKEN", &t).env("DESKTOP_STARTUP_ID", &t),
        None => cmd.env_remove("XDG_ACTIVATION_TOKEN").env_remove("DESKTOP_STARTUP_ID"),
    };
    let child = cmd.spawn()?;
    let _ = std::thread::Builder::new().name("w11ui-reap".into()).spawn(move || {
        let mut child = child;
        let _ = child.wait();
    });
    Ok(())
}

pub fn file_uri(p: &Path) -> String {
    let mut s = String::from("file://");
    for b in p.to_string_lossy().as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => s.push(*b as char),
            _ => s.push_str(&format!("%{b:02X}")),
        }
    }
    s
}

fn expand(app: &DesktopApp, files: &[PathBuf]) -> Vec<Vec<String>> {
    let args = split_exec(&app.exec);
    let multi = args.iter().any(|a| a.contains("%F") || a.contains("%U"));
    let single = args.iter().any(|a| a.contains("%f") || a.contains("%u"));
    // %f/%u chỉ nhận một file -> chạy nhiều lần
    let groups: Vec<Vec<PathBuf>> = if !multi && single && files.len() > 1 {
        files.iter().map(|f| vec![f.clone()]).collect()
    } else {
        vec![files.to_vec()]
    };
    groups
        .into_iter()
        .map(|g| {
            let mut out = vec![];
            let mut used = false;
            for a in &args {
                match a.as_str() {
                    "%F" => {
                        out.extend(g.iter().map(|p| p.display().to_string()));
                        used = true;
                    }
                    "%U" => {
                        out.extend(g.iter().map(|p| file_uri(p)));
                        used = true;
                    }
                    "%i" => {
                        if let Some(i) = &app.icon {
                            out.push("--icon".into());
                            out.push(i.clone());
                        }
                    }
                    _ => {
                        let mut s = String::new();
                        let mut it = a.chars();
                        while let Some(c) = it.next() {
                            if c != '%' {
                                s.push(c);
                                continue;
                            }
                            match it.next() {
                                Some('%') => s.push('%'),
                                Some('f') => {
                                    if let Some(p) = g.first() {
                                        s.push_str(&p.display().to_string());
                                    }
                                    used = true;
                                }
                                Some('u') => {
                                    if let Some(p) = g.first() {
                                        s.push_str(&file_uri(p));
                                    }
                                    used = true;
                                }
                                Some('c') => s.push_str(&app.name),
                                Some('k') => s.push_str(&app.path.display().to_string()),
                                _ => {}
                            }
                        }
                        if !s.is_empty() {
                            out.push(s);
                        }
                    }
                }
            }
            // App không khai báo field code: nối file vào cuối
            if !used {
                out.extend(g.iter().map(|p| p.display().to_string()));
            }
            out
        })
        .collect()
}

/// Mở các file bằng ứng dụng (tách khỏi tiến trình hiện tại). Kèm activation token
/// ([`crate::activation::token`]) để cửa sổ của app đó, mới hay đang mở, được đưa lên trước.
pub fn launch(app: &DesktopApp, files: &[PathBuf]) -> io::Result<()> {
    for argv in expand(app, files) {
        let token = crate::activation::token();
        let Some((prog, rest)) = argv.split_first() else { continue };
        let mut cmd = if app.terminal {
            let mut c = Command::new("konsole");
            c.arg("-e").arg(prog).args(rest);
            c
        } else {
            let mut c = Command::new(prog);
            c.args(rest);
            c
        };
        if let Some(dir) = files.first().and_then(|f| f.parent()) {
            cmd.current_dir(dir);
        }
        match &token {
            Some(t) => cmd.env("XDG_ACTIVATION_TOKEN", t).env("DESKTOP_STARTUP_ID", t),
            None => cmd.env_remove("XDG_ACTIVATION_TOKEN").env_remove("DESKTOP_STARTUP_ID"),
        };
        reap(cmd.process_group(0).spawn()?);
    }
    Ok(())
}

/// Chờ tiến trình con thoát ở một luồng riêng, để nó không thành zombie (app được mở chuyển
/// yêu cầu sang cửa sổ đang chạy rồi thoát ngay, hoặc người dùng đóng nó, khi app mở nó còn sống).
/// Không dùng SIGCHLD = SIG_IGN: làm hỏng `Command::output()` của chính app và bị app con thừa hưởng.
pub fn reap(mut child: std::process::Child) {
    let _ = std::thread::Builder::new().name("w11ui-reap".into()).spawn(move || {
        let _ = child.wait();
    });
}

// ---------------------------------------------------------------------------------------------
// Icon theme lookup

struct IconIndex {
    map: HashMap<String, PathBuf>,
}

/// Tên icon theme đang dùng (vd. "Fluent-orange-dark").
pub fn icon_theme_name() -> String {
    current_icon_theme()
}

fn current_icon_theme() -> String {
    let kde = config_home().join("kdeglobals");
    if let Ok(t) = fs::read_to_string(kde) {
        let mut in_icons = false;
        for l in t.lines() {
            let l = l.trim();
            if l.starts_with('[') {
                in_icons = l == "[Icons]";
            } else if in_icons {
                if let Some(v) = l.strip_prefix("Theme=") {
                    return v.to_string();
                }
            }
        }
    }
    "breeze".into()
}

fn icon_base_dirs() -> Vec<PathBuf> {
    let mut v = vec![home().join(".icons")];
    v.extend(data_dirs().into_iter().map(|d| d.join("icons")));
    v
}

fn theme_chain() -> Vec<String> {
    let mut chain = vec![current_icon_theme()];
    let mut i = 0;
    while i < chain.len() && chain.len() < 12 {
        let t = chain[i].clone();
        for base in icon_base_dirs() {
            if let Ok(txt) = fs::read_to_string(base.join(&t).join("index.theme")) {
                if let Some(l) = txt.lines().find(|l| l.starts_with("Inherits=")) {
                    for p in l["Inherits=".len()..].split(',') {
                        let p = p.trim().to_string();
                        if !p.is_empty() && !chain.contains(&p) {
                            chain.push(p);
                        }
                    }
                }
                break;
            }
        }
        i += 1;
    }
    for f in ["breeze", "Adwaita", "hicolor"] {
        if !chain.iter().any(|c| c == f) {
            chain.push(f.into());
        }
    }
    chain
}

/// Chỉ mục icon theme hiện tại; `None` = chưa quét (hoặc theme vừa đổi, đang quét lại).
static ICON_INDEX: std::sync::RwLock<Option<std::sync::Arc<IconIndex>>> = std::sync::RwLock::new(None);

fn icon_index() -> std::sync::Arc<IconIndex> {
    if let Some(i) = ICON_INDEX.read().unwrap().clone() {
        return i;
    }
    let i = match read_icon_cache() {
        Some(i) => i,
        None => {
            let i = build_icon_index();
            write_icon_cache(&i);
            i
        }
    };
    let i = std::sync::Arc::new(i);
    *ICON_INDEX.write().unwrap() = Some(i.clone());
    i
}

/// Icon theme vừa đổi: quét lại ở nền (trong lúc quét, app dùng icon tự vẽ).
pub fn reload_icon_theme() {
    *ICON_INDEX.write().unwrap() = None;
    warm_up_icons();
}

/// File đệm chỉ mục icon (như `icon-theme.cache` của GTK / bộ đệm icon của KDE): quét theme mất
/// ~150 ms, đọc file đệm vài ms, nên icon theme có ngay từ khung hình đầu.
fn icon_cache_file() -> PathBuf {
    let base = match std::env::var_os("XDG_CACHE_HOME") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => home().join(".cache"),
    };
    base.join("w11ui").join("icon-index")
}

/// Dòng đầu file đệm: theme đang dùng (đổi theme thì file đệm không còn dùng được).
fn icon_cache_header() -> String {
    format!("w11ui-icon-index 1 {}", current_icon_theme())
}

fn read_icon_cache() -> Option<IconIndex> {
    let txt = fs::read_to_string(icon_cache_file()).ok()?;
    let mut lines = txt.lines();
    if lines.next()? != icon_cache_header() {
        return None;
    }
    let map = lines.filter_map(|l| l.split_once('\t')).map(|(k, v)| (k.to_string(), PathBuf::from(v))).collect();
    Some(IconIndex { map })
}

fn write_icon_cache(idx: &IconIndex) {
    let f = icon_cache_file();
    let _ = fs::create_dir_all(f.parent().unwrap());
    let mut out = icon_cache_header();
    let mut keys: Vec<_> = idx.map.iter().collect();
    keys.sort();
    for (k, v) in keys {
        let v = v.to_string_lossy();
        if !k.contains(['\t', '\n']) && !v.contains(['\t', '\n']) {
            out.push('\n');
            out.push_str(k);
            out.push('\t');
            out.push_str(&v);
        }
    }
    // ghi file tạm rồi đổi tên: app khác đang đọc không thấy file dở dang
    let tmp = f.with_extension(format!("tmp{}", std::process::id()));
    if fs::write(&tmp, out).is_ok() {
        let _ = fs::rename(&tmp, &f);
    }
}

/// Nạp chỉ mục icon từ file đệm (nhanh, gọi trước khung hình đầu); `false` nếu chưa có file đệm
/// cho theme này. Sau đó vẫn nên gọi [`refresh_icon_index`] ở nền để cập nhật.
pub fn load_icon_cache() -> bool {
    if ICON_INDEX.read().unwrap().is_some() {
        return true;
    }
    match read_icon_cache() {
        Some(i) => {
            *ICON_INDEX.write().unwrap() = Some(std::sync::Arc::new(i));
            true
        }
        None => false,
    }
}

/// Quét lại icon theme (chặn luồng gọi) và ghi file đệm; `true` nếu chỉ mục đổi so với đang dùng
/// (vd. vừa cài thêm icon), khi đó chỗ gọi nên vẽ lại.
pub fn refresh_icon_index() -> bool {
    let fresh = build_icon_index();
    let cur = ICON_INDEX.read().unwrap().clone();
    if cur.as_ref().is_some_and(|c| c.map == fresh.map) {
        return false;
    }
    write_icon_cache(&fresh);
    *ICON_INDEX.write().unwrap() = Some(std::sync::Arc::new(fresh));
    true
}

fn build_icon_index() -> IconIndex {
    {
        let mut map: HashMap<String, (i32, PathBuf)> = HashMap::new();
        // điểm: theme ưu tiên trước; trong theme thì svg/scalable hoặc png gần 48px
        for (rank, theme) in theme_chain().iter().enumerate() {
            for base in icon_base_dirs() {
                let root = base.join(theme);
                let mut stack = vec![root];
                while let Some(d) = stack.pop() {
                    let Ok(rd) = fs::read_dir(&d) else { continue };
                    for e in rd.flatten() {
                        let p = e.path();
                        let ft = e.file_type();
                        if ft.as_ref().is_ok_and(|t| t.is_dir()) || (ft.as_ref().is_ok_and(|t| t.is_symlink()) && p.is_dir()) {
                            stack.push(p);
                            continue;
                        }
                        let Some(ext) = p.extension().and_then(|x| x.to_str()) else { continue };
                        if ext != "svg" && ext != "png" {
                            continue;
                        }
                        let name = p.file_stem().unwrap().to_string_lossy().to_string();
                        let ds = d.to_string_lossy();
                        // Kích thước theo tên thư mục: "scalable" tốt nhất, rồi gần 48px.
                        // Bản < 32px thường là kiểu nét đơn sắc cho panel -> chỉ dùng khi không còn gì khác.
                        let comps: Vec<&str> = ds.split('/').collect();
                        let size = comps.iter().rev().find_map(|c| {
                            if c.starts_with("scalable") {
                                Some(None)
                            } else {
                                c.split(['x', '@']).next().and_then(|x| x.parse::<i32>().ok()).map(Some)
                            }
                        });
                        let mut size_score = match size {
                            Some(None) | None => 0,
                            Some(Some(n)) => (n - 48).abs() + if n < 32 { 300 } else { 0 },
                        };
                        if ds.contains("symbolic") || name.ends_with("-symbolic") {
                            size_score += 1000;
                        }
                        let score = rank as i32 * 100 + size_score;
                        if map.get(&name).is_none_or(|(s, _)| score < *s) {
                            map.insert(name, (score, p));
                        }
                    }
                }
            }
        }
        for d in data_dirs() {
            if let Ok(rd) = fs::read_dir(d.join("pixmaps")) {
                for e in rd.flatten() {
                    let p = e.path();
                    if let Some(stem) = p.file_stem() {
                        map.entry(stem.to_string_lossy().to_string()).or_insert((100_000, p));
                    }
                }
            }
        }
        IconIndex { map: map.into_iter().map(|(k, (_, p))| (k, p)).collect() }
    }
}

/// Đường dẫn file icon cho tên icon (theo icon theme hiện tại, có kế thừa).
/// Lần gọi đầu sẽ quét icon theme (nên gọi trước ở thread nền bằng [`warm_up_icons`]).
pub fn icon_path(name: &str) -> Option<PathBuf> {
    let p = Path::new(name);
    if p.is_absolute() {
        return p.exists().then(|| p.to_path_buf());
    }
    icon_index().map.get(name).cloned()
}

/// Quét trước icon theme ở thread nền để menu "Open with" mở tức thì.
pub fn warm_up_icons() {
    std::thread::spawn(warm_up_icons_now);
}

/// Như [`warm_up_icons`] nhưng chạy ngay trên luồng gọi (chờ quét xong).
pub fn warm_up_icons_now() {
    let _ = icon_index();
    let _ = mime_db();
}

/// URI dùng được với `egui::Image` (cần loader file + svg của egui_extras).
pub fn icon_uri(name: &str) -> Option<String> {
    icon_path(name).map(|p| format!("file://{}", p.display()))
}

/// Như [`icon_uri`] nhưng không chờ: trả `None` nếu icon theme chưa quét xong.
pub fn icon_uri_ready(name: &str) -> Option<String> {
    let p = Path::new(name);
    if p.is_absolute() {
        return p.exists().then(|| format!("file://{}", p.display()));
    }
    let idx = ICON_INDEX.read().unwrap().clone()?;
    idx.map.get(name).map(|p| format!("file://{}", p.display()))
}

#[cfg(test)]
mod tests {
    /// Tiến trình con đã thoát được thu, không còn nằm lại dạng zombie.
    #[test]
    fn reap_leaves_no_zombie() {
        let c = std::process::Command::new("true").spawn().unwrap();
        let pid = c.id();
        super::reap(c);
        for _ in 0..100 {
            if !std::path::Path::new(&format!("/proc/{pid}")).exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("tiến trình {pid} vẫn còn (zombie)");
    }
}
