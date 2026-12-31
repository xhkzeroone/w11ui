//! "Gửi vào cửa sổ đang mở": lần chạy sau của app chuyển tham số (vd. danh sách file) cho một
//! cửa sổ đang chạy, để nó mở thành tab mới, thay vì mở thêm cửa sổ.
//!
//! Mỗi cửa sổ (tiến trình) nghe một Unix socket `$XDG_RUNTIME_DIR/<app>/<pid>.sock`. Cửa sổ
//! được focus gần nhất ghi pid của nó vào `$XDG_RUNTIME_DIR/<app>/last`; [`forward`] gửi tới
//! cửa sổ đó trước, rồi tới các cửa sổ khác (mới nhất trước). Socket của tiến trình đã chết
//! (không kết nối được) bị xoá khi gặp.
//!
//! Cửa sổ nhận phải được đưa lên trước, không thì file mở ra một tab "im lìm" sau cửa sổ khác.
//! Trên Wayland chỉ làm được khi có activation token (app / desktop đã mở ta để trong
//! `XDG_ACTIVATION_TOKEN`): token được gửi kèm, cửa sổ nhận dùng nó ([`Instance::poll_raise`]).
//! Không có token thì [`forward`] trả `false`, và app mở cửa sổ mới (cửa sổ mới thì được focus).
//!
//! ```ignore
//! // main(): có cửa sổ đang mở thì đưa file cho nó rồi thoát
//! if w11ui::instance::forward("myapp", &files) { return Ok(()); }
//! // trong app: nghe, và mỗi khung hình
//! let inst = w11ui::instance::Instance::listen("myapp", ctx)?;
//! inst.set_focused(ctx.input(|i| i.focused));
//! for args in inst.poll_raise(ctx, frame) { /* mở args */ }
//! ```

use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// Thư mục chứa socket của `app`.
pub fn dir(app: &str) -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        // SAFETY: getuid không có điều kiện lỗi.
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("runtime-{}", unsafe { libc::getuid() }))
        });
    base.join(app)
}

/// Đánh dấu phần tử mang activation token trong một lần gửi (không phải tham số).
const TOKEN: &str = "\u{1}activation-token=";

/// Gửi `args` cho một cửa sổ đang chạy của `app`, kèm token trong môi trường
/// (`XDG_ACTIVATION_TOKEN`) để cửa sổ đó được đưa lên. `true` nếu có cửa sổ nhận; `false` cả
/// khi trên Wayland mà không có token (không đưa cửa sổ kia lên được: mở cửa sổ mới thay vào).
pub fn forward(app: &str, args: &[String]) -> bool {
    forward_with_token(app, args, crate::activation::token_from_env().as_deref())
}

/// Như [`forward`], với token do bên gọi đưa (vd. `startup_id` nhận qua D-Bus).
pub fn forward_with_token(app: &str, args: &[String], token: Option<&str>) -> bool {
    let token = token.filter(|t| !t.is_empty());
    if token.is_none() && crate::activation::is_wayland() {
        return false;
    }
    let mut msg: Vec<String> = token.map(|t| format!("{TOKEN}{t}")).into_iter().collect();
    msg.extend(args.iter().cloned());
    let d = dir(app);
    let mut cands: Vec<PathBuf> = vec![];
    // file đã mở ở một cửa sổ: gửi cho cửa sổ đó (nó chuyển tới tab đang có và lên trước)
    if let Some(pid) = owner(&d, args) {
        cands.push(d.join(format!("{pid}.sock")));
    }
    let args = &msg[..];
    if let Ok(pid) = std::fs::read_to_string(d.join("last")) {
        let pid = pid.trim();
        let p = d.join(format!("{pid}.sock"));
        if !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()) && !cands.contains(&p) {
            cands.push(p);
        }
    }
    if let Ok(rd) = std::fs::read_dir(&d) {
        let mut v: Vec<(std::time::SystemTime, PathBuf)> = rd
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "sock"))
            .map(|e| {
                (
                    e.metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::UNIX_EPOCH),
                    e.path(),
                )
            })
            .collect();
        v.sort();
        cands.extend(
            v.into_iter()
                .rev()
                .map(|(_, p)| p)
                .filter(|p| !cands.contains(p))
                .collect::<Vec<_>>(),
        );
    }
    for c in cands {
        match send(&c, args) {
            Ok(()) => return true,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
                ) =>
            {
                let _ = std::fs::remove_file(&c);
                let _ = std::fs::remove_file(c.with_extension("open"));
            }
            Err(_) => {}
        }
    }
    false
}

/// Cửa sổ (pid) đang mở tab của tham số đầu tiên là đường dẫn có thật, theo các
/// `<pid>.open` ([`Instance::set_open`]).
fn owner(d: &Path, args: &[String]) -> Option<String> {
    let first = args.iter().map(Path::new).find(|p| p.exists())?;
    let first = std::fs::canonicalize(first).ok()?;
    let first = first.to_string_lossy();
    std::fs::read_dir(d).ok()?.flatten().find_map(|e| {
        let p = e.path();
        if p.extension()? != "open" {
            return None;
        }
        let list = std::fs::read_to_string(&p).ok()?;
        list.lines().any(|l| l == first).then(|| p.file_stem()?.to_str().map(str::to_string))?
    })
}

fn send(path: &Path, args: &[String]) -> io::Result<()> {
    let mut s = UnixStream::connect(path)?;
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    s.set_write_timeout(Some(Duration::from_secs(3)))?;
    let mut msg = Vec::new();
    for a in args {
        msg.extend_from_slice(a.as_bytes());
        msg.push(0);
    }
    s.write_all(&msg)?;
    s.shutdown(std::net::Shutdown::Write)?;
    let mut reply = String::new();
    s.read_to_string(&mut reply)?;
    if reply.trim() == "ok" {
        Ok(())
    } else {
        Err(io::Error::other("no reply"))
    }
}

/// Socket của cửa sổ này; bỏ đi (drop) thì xoá socket.
pub struct Instance {
    dir: PathBuf,
    sock: PathBuf,
    rx: Receiver<(Vec<String>, Option<String>)>,
    focused: bool,
    stop: Arc<AtomicBool>,
    /// `None`: chưa thử tạo; `Some(None)`: không có (X11, compositor không hỗ trợ).
    activation: Option<Option<Arc<crate::activation::Activation>>>,
    /// Cũng là [`Instance::activation`], cho luồng nghe: nó đưa cửa sổ lên ngay khi nhận, vì cửa
    /// sổ đang thu nhỏ không được vẽ lại (Wayland không gửi frame callback), nên
    /// [`Instance::poll_raise`] chỉ chạy khi cửa sổ đã hiện ra.
    shared: Arc<Mutex<Option<Arc<crate::activation::Activation>>>>,
    /// Danh sách đã báo lần trước ([`Instance::set_open`]), để chỉ ghi lại khi đổi.
    open: String,
}

impl Instance {
    /// Bắt đầu nghe; mỗi lần nhận được tham số thì gọi `ctx.request_repaint()`.
    pub fn listen(app: &str, ctx: &egui::Context) -> io::Result<Instance> {
        let dir = dir(app);
        std::fs::create_dir_all(&dir)?;
        let sock = dir.join(format!("{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&sock);
        let listener = UnixListener::bind(&sock)?;
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let shared: Arc<Mutex<Option<Arc<crate::activation::Activation>>>> = Arc::default();
        let shared2 = shared.clone();
        std::thread::Builder::new()
            .name("instance".into())
            .spawn(move || {
                for s in listener.incoming() {
                    if stop2.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(mut s) = s else { continue };
                    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
                    let mut buf = Vec::new();
                    if s.read_to_end(&mut buf).is_err() {
                        continue;
                    }
                    let mut token = None;
                    let args: Vec<String> = buf
                        .split(|&b| b == 0)
                        .filter(|a| !a.is_empty())
                        .map(|a| String::from_utf8_lossy(a).into_owned())
                        .filter(|a| match a.strip_prefix(TOKEN) {
                            Some(t) => {
                                token = Some(t.to_string());
                                false
                            }
                            None => true,
                        })
                        .collect();
                    // đưa cửa sổ lên ngay (bung ra nếu đang thu nhỏ); chưa có Activation thì để
                    // poll_raise làm
                    if let Some(t) = &token {
                        if let Some(a) = shared2.lock().unwrap().as_ref() {
                            a.activate(t);
                            token = None;
                        }
                    }
                    if tx.send((args, token)).is_err() {
                        break;
                    }
                    let _ = s.write_all(b"ok\n");
                    ctx.request_repaint();
                }
            })?;
        Ok(Instance {
            dir,
            sock,
            rx,
            focused: false,
            stop,
            activation: None,
            shared,
            open: String::new(),
        })
    }

    /// Các lần nhận được tham số từ lần chạy sau (có thể rỗng: chỉ cần đưa cửa sổ lên).
    /// Không đưa cửa sổ lên: dùng [`Instance::poll_raise`].
    pub fn poll(&self) -> Vec<Vec<String>> {
        self.rx.try_iter().map(|(a, _)| a).collect()
    }

    /// Như [`Instance::poll`], và khi có lần gửi tới thì đưa cửa sổ lên trước (Wayland: bằng
    /// token gửi kèm; X11: `ViewportCommand::Focus`). Gọi mỗi khung hình: lần đầu cũng chuẩn bị
    /// để [`crate::activation::token`] (và [`crate::xdg::launch`]) xin được token cho app nó mở.
    pub fn poll_raise(&mut self, ctx: &egui::Context, frame: &eframe::Frame) -> Vec<Vec<String>> {
        let act = self
            .activation
            .get_or_insert_with(|| {
                let a = crate::activation::Activation::new(frame).ok();
                *self.shared.lock().unwrap() = a.clone();
                a
            })
            .clone();
        let mut out = vec![];
        let mut raise = false;
        for (args, token) in self.rx.try_iter() {
            // kết nối thử không gửi gì (vd. hỏi "còn cửa sổ nào không") thì không đưa lên
            raise |= !args.is_empty() || token.is_some();
            out.push(args);
            if let (Some(a), Some(t)) = (&act, token) {
                a.activate(&t);
            }
        }
        if raise {
            if act.is_none() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            // đang thu nhỏ thì mở ra lại
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        }
        out
    }

    /// Gọi mỗi khung hình với đường dẫn các tab đang mở: lần chạy sau mở một file trong số đó
    /// thì gửi nó cho cửa sổ này (thay vì cửa sổ dùng gần nhất). Ghi `<pid>.open` khi đổi.
    pub fn set_open<'a>(&mut self, paths: impl IntoIterator<Item = &'a Path>) {
        let mut now = String::new();
        for p in paths {
            now.push_str(&p.to_string_lossy());
            now.push('\n');
        }
        if now == self.open {
            return;
        }
        let canon: String = now
            .lines()
            .map(|l| std::fs::canonicalize(l).map_or_else(|_| l.to_string(), |c| c.to_string_lossy().into_owned()))
            .map(|l| l + "\n")
            .collect();
        let path = self.dir.join(format!("{}.open", std::process::id()));
        let tmp = path.with_extension("open.tmp");
        if std::fs::write(&tmp, canon).and_then(|_| std::fs::rename(&tmp, &path)).is_ok() {
            self.open = now;
        }
    }

    /// Gọi mỗi khung hình với trạng thái focus của cửa sổ: cửa sổ vừa được focus thành nơi nhận
    /// mặc định.
    pub fn set_focused(&mut self, focused: bool) {
        if focused && !self.focused {
            let _ = std::fs::write(self.dir.join("last"), std::process::id().to_string());
        }
        self.focused = focused;
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // Activation phải huỷ cùng app (trước khi winit đóng wl_display), không nằm lại ở luồng nghe
        *self.shared.lock().unwrap() = None;
        self.stop.store(true, Ordering::Relaxed);
        // đánh thức luồng nghe để nó thoát
        let _ = UnixStream::connect(&self.sock);
        let _ = std::fs::remove_file(&self.sock);
        let _ = std::fs::remove_file(self.dir.join(format!("{}.open", std::process::id())));
        let last = self.dir.join("last");
        if std::fs::read_to_string(&last).is_ok_and(|p| p.trim() == std::process::id().to_string())
        {
            let _ = std::fs::remove_file(last);
        }
    }
}
