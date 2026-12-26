//! Kéo tab ra thành cửa sổ riêng, hoặc gộp vào cửa sổ khác của cùng ứng dụng.
//!
//! Wayland không cho biết vị trí toàn cục của cửa sổ, nên dùng mẹo sau:
//! khi tab được thả ra NGOÀI cửa sổ, tiến trình nguồn phát tín hiệu D-Bus `Offered`.
//! Ngay sau khi nhả chuột, compositor chuyển con trỏ sang cửa sổ nằm dưới nó —
//! nếu đó là một cửa sổ khác của app, cửa sổ đó thấy con trỏ đi vào và gọi `Claim`
//! để nhận tab (gộp). Nếu sau một khoảng ngắn không ai nhận, tab được tách ra
//! thành cửa sổ mới (ứng dụng tự quyết cách mở, vd. chạy tiến trình mới).

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_lite::StreamExt;

const PATH: &str = "/io/github/w11ui/Tabs";
const IFACE: &str = "io.github.w11ui.Tabs";
/// Thời gian chờ cửa sổ khác nhận tab.
const CLAIM_WINDOW: Duration = Duration::from_millis(700);

#[derive(Clone, Debug, PartialEq)]
pub enum TabTransfer {
    /// Cửa sổ này nhận được một tab từ cửa sổ khác.
    Received(String),
    /// Tab ta đưa ra (id) đã được cửa sổ khác nhận — hãy xoá nó khỏi cửa sổ này.
    Claimed(u64),
    /// Không cửa sổ nào nhận tab (id) — hãy tách nó ra cửa sổ mới.
    Unclaimed(u64),
}

struct Outgoing {
    id: u64,
    payload: String,
    claimed: bool,
}

struct Iface {
    app_id: String,
    outgoing: Arc<Mutex<Option<Outgoing>>>,
    tx: Sender<Msg>,
    ctx: egui::Context,
}

enum Msg {
    Offered { sender: String, id: u64 },
    Claimed(u64),
    Got(String),
}

#[zbus::interface(name = "io.github.w11ui.Tabs")]
impl Iface {
    /// Trả (thành công, payload). Chỉ người gọi đầu tiên nhận được tab.
    fn claim(&self, app_id: String, id: u64) -> (bool, String) {
        if app_id != self.app_id {
            return (false, String::new());
        }
        let mut o = self.outgoing.lock().unwrap();
        match o.as_mut() {
            Some(out) if out.id == id && !out.claimed => {
                out.claimed = true;
                let _ = self.tx.send(Msg::Claimed(id));
                self.ctx.request_repaint();
                (true, out.payload.clone())
            }
            _ => (false, String::new()),
        }
    }
}

pub struct TabBus {
    conn: zbus::Connection,
    app_id: String,
    outgoing: Arc<Mutex<Option<Outgoing>>>,
    out_at: Option<(u64, Instant)>,
    incoming: Option<(String, u64, Instant)>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ctx: egui::Context,
}

impl TabBus {
    /// `app_id` phân biệt các ứng dụng (chỉ cửa sổ cùng app mới gộp tab với nhau).
    pub fn start(ctx: &egui::Context, app_id: &str) -> Result<Self, String> {
        let (tx, rx) = channel();
        let outgoing = Arc::new(Mutex::new(None));
        let iface = Iface { app_id: app_id.into(), outgoing: outgoing.clone(), tx: tx.clone(), ctx: ctx.clone() };
        let (ready_tx, ready_rx) = channel();
        let (tx2, ctx2) = (tx.clone(), ctx.clone());
        std::thread::Builder::new()
            .name("w11ui-tabbus".into())
            .spawn(move || {
                zbus::block_on(async move {
                    let built = async {
                        zbus::connection::Builder::session()?.internal_executor(false).serve_at(PATH, iface)?.build().await
                    }
                    .await;
                    let conn = match built {
                        Ok(c) => c,
                        Err(e) => {
                            let _ = ready_tx.send(Err(e.to_string()));
                            return;
                        }
                    };
                    // Báo sẵn sàng trước: AddMatch bên dưới cần executor đang chạy mới nhận được trả lời
                    let _ = ready_tx.send(Ok(conn.clone()));
                    let me = conn.unique_name().map(|n| n.to_string()).unwrap_or_default();
                    let ticker = async {
                        loop {
                            conn.executor().tick().await;
                        }
                    };
                    let listener = async {
                        let rule = match zbus::MatchRule::builder()
                            .msg_type(zbus::message::Type::Signal)
                            .interface(IFACE)
                            .and_then(|b| b.member("Offered"))
                        {
                            Ok(b) => b.build(),
                            Err(e) => return eprintln!("TabBus: {e}"),
                        };
                        let mut stream = match zbus::MessageStream::for_match_rule(rule, &conn, None).await {
                            Ok(s) => s,
                            Err(e) => return eprintln!("TabBus: {e}"),
                        };
                        while let Some(Ok(msg)) = stream.next().await {
                            let hdr = msg.header();
                            let sender = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
                            if sender == me {
                                continue;
                            }
                            if let Ok((_app, id)) = msg.body().deserialize::<(String, u64)>() {
                                let _ = tx2.send(Msg::Offered { sender, id });
                                ctx2.request_repaint();
                            }
                        }
                    };
                    futures_lite::future::or(ticker, listener).await;
                })
            })
            .map_err(|e| e.to_string())?;
        let conn = ready_rx.recv().map_err(|e| e.to_string())??;
        Ok(TabBus { conn, app_id: app_id.into(), outgoing, out_at: None, incoming: None, tx, rx, ctx: ctx.clone() })
    }

    /// Gọi khi một tab vừa được thả ra ngoài cửa sổ. `payload` mô tả tab (vd. đường dẫn).
    /// Trả về id; kết quả đến qua [`poll`](Self::poll): `Claimed(id)` hoặc `Unclaimed(id)`.
    pub fn offer(&mut self, payload: String) -> u64 {
        let id = (std::process::id() as u64) << 32 | (Instant::now().elapsed().as_nanos() as u64 ^ rand_u32() as u64);
        *self.outgoing.lock().unwrap() = Some(Outgoing { id, payload, claimed: false });
        self.out_at = Some((id, Instant::now()));
        let (conn, app) = (self.conn.clone(), self.app_id.clone());
        std::thread::spawn(move || {
            let _ = zbus::block_on(conn.emit_signal(None::<zbus::names::BusName<'_>>, PATH, IFACE, "Offered", &(app, id)));
        });
        self.ctx.request_repaint_after(CLAIM_WINDOW);
        id
    }

    /// Gọi mỗi khung hình.
    pub fn poll(&mut self, ctx: &egui::Context) -> Vec<TabTransfer> {
        let mut out = vec![];
        for m in self.rx.try_iter() {
            match m {
                Msg::Offered { sender, id } => self.incoming = Some((sender, id, Instant::now())),
                Msg::Claimed(id) => {
                    out.push(TabTransfer::Claimed(id));
                    self.out_at = None;
                }
                Msg::Got(p) => {
                    out.push(TabTransfer::Received(p));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        }
        // Có tab đang được mời và con trỏ vừa vào cửa sổ này -> nhận
        if let Some((sender, id, at)) = &self.incoming {
            if at.elapsed() > CLAIM_WINDOW {
                self.incoming = None;
            } else if ctx.input(|i| i.pointer.has_pointer()) {
                let (conn, sender, id, app) = (self.conn.clone(), sender.clone(), *id, self.app_id.clone());
                let (tx, c) = (self.tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let r = zbus::block_on(conn.call_method(Some(sender.as_str()), PATH, Some(IFACE), "Claim", &(app, id)));
                    if let Ok(reply) = r {
                        if let Ok((true, payload)) = reply.body().deserialize::<(bool, String)>() {
                            let _ = tx.send(Msg::Got(payload));
                            c.request_repaint();
                        }
                    }
                });
                self.incoming = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(30));
            }
        }
        // Hết giờ mà không ai nhận -> tách ra cửa sổ mới
        if let Some((id, at)) = self.out_at {
            if at.elapsed() > CLAIM_WINDOW {
                let mut o = self.outgoing.lock().unwrap();
                if o.as_ref().is_some_and(|x| x.id == id && !x.claimed) {
                    *o = None;
                    out.push(TabTransfer::Unclaimed(id));
                }
                self.out_at = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
        out
    }
}

fn rand_u32() -> u32 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    (t.subsec_nanos() ^ (t.as_secs() as u32).rotate_left(13)).wrapping_mul(2654435761)
}
