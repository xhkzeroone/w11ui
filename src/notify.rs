//! Desktop notifications (org.freedesktop.Notifications, Plasma's): an app says that work it
//! did in the background (a copy, a push…) is done or failed, also when its window is not in
//! front. Design: every job that changes the user's data says how it ended.

use std::collections::HashMap;

use zbus::zvariant::Value;

const DEST: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

/// One notification.
pub struct Note {
    /// The app's name as people see it ("File Explorer").
    pub app: String,
    /// The app's desktop file name without `.desktop`, also its icon name ("fexplorer").
    pub app_id: String,
    pub summary: String,
    pub body: String,
    /// Something failed: it stays until closed (Plasma's critical urgency).
    pub failed: bool,
    /// A button (also a click on the notification) and what it does.
    pub action: Option<(String, Box<dyn FnOnce() + Send>)>,
}

/// Show `n` (on its own thread: the D-Bus calls never hold up the window).
pub fn send(n: Note) {
    let _ = std::thread::Builder::new()
        .name("w11ui-notify".into())
        .spawn(move || {
            if let Err(e) = run(n) {
                eprintln!("notification: {e}");
            }
        });
}

fn run(n: Note) -> zbus::Result<()> {
    let conn = zbus::blocking::Connection::session()?;
    let proxy = zbus::blocking::Proxy::new(&conn, DEST, PATH, DEST)?;
    // listen before showing it, so a quick click is not missed
    let signals = n.action.as_ref().map(|_| proxy.receive_all_signals()).transpose()?;
    let actions: Vec<&str> = match &n.action {
        Some((label, _)) => vec!["default", label, "act", label],
        None => vec![],
    };
    let mut hints: HashMap<&str, Value> = HashMap::new();
    hints.insert("desktop-entry", Value::from(n.app_id.as_str()));
    hints.insert("urgency", Value::from(if n.failed { 2u8 } else { 1u8 }));
    let id: u32 = proxy.call(
        "Notify",
        &(
            n.app.as_str(),
            0u32,
            n.app_id.as_str(),
            n.summary.as_str(),
            n.body.as_str(),
            actions,
            hints,
            -1i32,
        ),
    )?;
    let (Some((_, act)), Some(signals)) = (n.action, signals) else {
        return Ok(());
    };
    // until it is clicked or goes away (Plasma says when it closes one)
    for m in signals {
        let h = m.header();
        match h.member().map(|m| m.as_str()) {
            Some("ActionInvoked") => {
                if let Ok((k, _key)) = m.body().deserialize::<(u32, String)>()
                    && k == id
                {
                    act();
                    break;
                }
            }
            Some("NotificationClosed") => {
                if let Ok((k, _why)) = m.body().deserialize::<(u32, u32)>()
                    && k == id
                {
                    break;
                }
            }
            _ => {}
        }
    }
    Ok(())
}
