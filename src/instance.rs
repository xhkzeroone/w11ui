//! "Gửi vào cửa sổ đang mở": lần chạy sau của app chuyển tham số (vd. danh sách file) cho một
//! cửa sổ đang chạy, để nó mở thành tab mới, thay vì mở thêm cửa sổ.
//!
//! Mỗi cửa sổ (tiến trình) nghe một Unix socket `$XDG_RUNTIME_DIR/<app>/<pid>.sock`. Cửa sổ
//! được focus gần nhất ghi pid của nó vào `$XDG_RUNTIME_DIR/<app>/last`; [`forward`] gửi tới
//! cửa sổ đó trước, rồi tới các cửa sổ khác (mới nhất trước). Socket của tiến trình đã chết
//! (không kết nối được) bị xoá khi gặp.
//!
//! ```ignore
//! // main(): có cửa sổ đang mở thì đưa file cho nó rồi thoát
//! if w11ui::instance::forward("myapp", &files) { return Ok(()); }
//! // trong app: nghe, và mỗi khung hình
//! let inst = w11ui::instance::Instance::listen("myapp", ctx)?;
//! inst.set_focused(ctx.input(|i| i.focused));
//! for args in inst.poll() { /* mở args */ }
//! ```

use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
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

/// Gửi `args` cho một cửa sổ đang chạy của `app`. `true` nếu có cửa sổ nhận.
pub fn forward(app: &str, args: &[String]) -> bool {
    let d = dir(app);
    let mut cands: Vec<PathBuf> = vec![];
    if let Ok(pid) = std::fs::read_to_string(d.join("last")) {
        let pid = pid.trim();
        if !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()) {
            cands.push(d.join(format!("{pid}.sock")));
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
            }
            Err(_) => {}
        }
    }
    false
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
    rx: Receiver<Vec<String>>,
    focused: bool,
    stop: Arc<AtomicBool>,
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
                    let args: Vec<String> = buf
                        .split(|&b| b == 0)
                        .filter(|a| !a.is_empty())
                        .map(|a| String::from_utf8_lossy(a).into_owned())
                        .collect();
                    if tx.send(args).is_err() {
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
        })
    }

    /// Các lần nhận được tham số từ lần chạy sau (có thể rỗng: chỉ cần đưa cửa sổ lên).
    pub fn poll(&self) -> Vec<Vec<String>> {
        self.rx.try_iter().collect()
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
        self.stop.store(true, Ordering::Relaxed);
        // đánh thức luồng nghe để nó thoát
        let _ = UnixStream::connect(&self.sock);
        let _ = std::fs::remove_file(&self.sock);
        let last = self.dir.join("last");
        if std::fs::read_to_string(&last).is_ok_and(|p| p.trim() == std::process::id().to_string())
        {
            let _ = std::fs::remove_file(last);
        }
    }
}
