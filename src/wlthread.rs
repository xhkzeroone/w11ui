//! Luồng phụ đọc một hàng đợi Wayland riêng trên `wl_display` của winit
//! (`Backend::from_foreign_display`): bộ gõ (text-input) và kéo thả (DnD).
//!
//! Vì sao không dùng `blocking_dispatch` trong vòng lặp: khi chương trình thoát, winit gọi
//! `wl_display_disconnect` (lúc huỷ event loop ở cuối `main`) trong khi luồng phụ còn đang chờ
//! trong `wl_display_read_events` hoặc vừa lỗi và huỷ các proxy của nó → chạm vào bộ nhớ đã giải
//! phóng → SIGSEGV. Ở đây luồng chờ đồng thời trên fd của Wayland và một eventfd dừng; đối tượng
//! sở hữu [`Helper`] (TextInput, Dnd — thuộc app, bị huỷ trước event loop) dừng và đợi luồng kết
//! thúc khi bị huỷ, lúc `wl_display` vẫn còn sống. Nếu luồng gặp lỗi kết nối, nó không huỷ đối
//! tượng Wayland nào nữa (`mem::forget`), vì lúc đó display có thể đang bị đóng.

use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use wayland_client::backend::WaylandError;
use wayland_client::EventQueue;

/// Luồng phụ đang chạy; huỷ = dừng và đợi nó kết thúc.
pub(crate) struct Helper {
    stop: OwnedFd,
    done: Receiver<()>,
    handle: Option<std::thread::JoinHandle<()>>,
}

/// Chạy `queue` trên luồng `name` cho tới khi [`Helper`] bị huỷ hoặc kết nối lỗi.
/// `keep`: các đối tượng phải sống cùng luồng (vd. proxy đã bind), huỷ cùng lúc với nó.
pub(crate) fn spawn<S, K>(name: &str, mut queue: EventQueue<S>, mut state: S, keep: K) -> Result<Helper, String>
where
    S: Send + 'static,
    K: Send + 'static,
{
    // SAFETY: eventfd với cờ hằng; fd trả về ta sở hữu.
    let fd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    // SAFETY: fd hợp lệ, vừa tạo.
    let stop = unsafe { OwnedFd::from_raw_fd(fd) };
    let stop_thread = stop.try_clone().map_err(|e| e.to_string())?;
    let (tx, done) = channel();
    let handle = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            if run(&mut queue, &mut state, &stop_thread) {
                // Được yêu cầu dừng: display còn sống, huỷ bình thường.
                drop(keep);
                drop(state);
                drop(queue);
            } else {
                // Kết nối lỗi (có thể do display đang bị đóng): không chạm vào nó nữa.
                std::mem::forget(keep);
                std::mem::forget(state);
                std::mem::forget(queue);
            }
            let _ = tx.send(());
        })
        .map_err(|e| e.to_string())?;
    Ok(Helper { stop, done, handle: Some(handle) })
}

/// `true` = dừng theo yêu cầu, `false` = lỗi kết nối.
fn run<S>(queue: &mut EventQueue<S>, state: &mut S, stop: &OwnedFd) -> bool {
    loop {
        if queue.dispatch_pending(state).is_err() || queue.flush().is_err() {
            return false;
        }
        let Some(guard) = queue.prepare_read() else { continue };
        let mut fds = [
            libc::pollfd { fd: guard.connection_fd().as_raw_fd(), events: libc::POLLIN | libc::POLLERR, revents: 0 },
            libc::pollfd { fd: stop.as_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 },
        ];
        // SAFETY: mảng pollfd hợp lệ, độ dài đúng.
        while unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, -1) } < 0 {
            if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return false;
            }
        }
        if fds[1].revents != 0 {
            drop(guard); // huỷ lượt đọc (wl_display_cancel_read)
            return true;
        }
        match guard.read() {
            Ok(_) => {}
            Err(WaylandError::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return false,
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let one: u64 = 1;
        // SAFETY: ghi 8 byte từ biến cục bộ vào eventfd ta sở hữu.
        unsafe { libc::write(self.stop.as_raw_fd(), (&one as *const u64).cast(), 8) };
        // Luồng chỉ cần một lượt poll để thấy yêu cầu; nếu nó bị kẹt (vd. trong một callback),
        // đừng treo cả chương trình lúc thoát.
        if self.done.recv_timeout(Duration::from_secs(1)).is_ok() {
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }
}
