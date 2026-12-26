//! # w11ui
//!
//! Bộ khung giao diện kiểu Windows 11 cho ứng dụng egui/eframe trên Linux (ưu tiên KDE Plasma):
//!
//! - [`style`]: style Fluent-ish, font hệ thống, màu nhấn theo KDE.
//! - [`icons`]: bộ icon vector tự vẽ (không cần font emoji hay icon theme).
//! - [`chrome`]: khung cửa sổ tự vẽ — title bar, 3 nút điều khiển, kéo cạnh để resize.
//! - [`tabs`]: thanh tab đặt trong title bar.
//! - [`tabdrag`]: kéo tab ra thành cửa sổ riêng / gộp vào cửa sổ khác (qua D-Bus).
//! - [`dbusmenu`]: global menu cho Plasma (DBusMenu + KWin appmenu), generic theo kiểu action.
//! - [`dnd`]: kéo-thả file với app khác trên Wayland (cả kéo ra lẫn thả vào).
//! - [`xdg`]: MIME, ứng dụng đã cài, "Open with", icon theme.
//! - [`i18n`]: chọn ngôn ngữ (dựa trên `rust-i18n`, dùng chung locale với app).

rust_i18n::i18n!("locales", fallback = "en");

pub mod appmenu;
pub mod chrome;
pub mod dnd;
pub mod dbusmenu;
pub mod i18n;
pub mod icons;
pub mod style;
pub mod tabdrag;
pub mod tabs;
pub mod xdg;

pub use dbusmenu::{GlobalMenu, MenuItem, MenuStatus};
