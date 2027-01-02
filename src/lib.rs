//! # w11ui
//!
//! Bộ khung giao diện kiểu Windows 11 cho ứng dụng egui/eframe trên Linux (ưu tiên KDE Plasma):
//!
//! - [`style`]: style Fluent-ish, font hệ thống, màu nhấn theo KDE.
//! - [`button`]: nút có chữ Accent / Standard / Danger (cao 30, bo 6, focus bàn phím).
//! - [`check`]: ô đánh dấu (16 × 16, bật = nền accent).
//! - [`tokens`]: số đo và màu của ngôn ngữ thiết kế W11 (khoảng cách, cỡ, bo góc, màu theo theme).
//! - [`colortheme`]: màu nền / màu chữ của vùng văn bản: chủ đề có sẵn và chọn tự do.
//! - [`icons`]: bộ icon vector tự vẽ (không cần font emoji hay icon theme).
//! - [`chrome`]: khung cửa sổ tự vẽ — title bar, 3 nút điều khiển, kéo cạnh để resize.
//! - [`tabs`]: thanh tab đặt trong title bar.
//! - [`dbusmenu`]: global menu cho Plasma (DBusMenu + KWin appmenu), generic theo kiểu action.
//! - [`dnd`]: kéo-thả trên Wayland: file với app khác, và tab giữa các cửa sổ như Chrome.
//! - [`tabdrag`]: kéo tab ra / gộp tab vào giữa các cửa sổ của cùng app (dựa trên [`dnd`]).
//! - [`xdg`]: MIME, ứng dụng đã cài, "Open with", icon theme.
//! - [`filechooser`]: hỏi tệp qua xdg-desktop-portal (mọi desktop), không có portal thì dùng [`filedialog`].
//! - [`filedialog`]: hộp thoại Mở / Lưu / Chọn thư mục kiểu Windows 11.
//! - [`foreign`]: đặt cửa sổ làm con của cửa sổ app khác (xdg-foreign, Wayland).
//! - [`textinput`]: bộ gõ qua text-input-v3 có surrounding text (Wayland).
//! - [`json`]: tài liệu JSON có vị trí (JSONC, JSON5, JSON Lines), đường dẫn, định dạng, tô màu,
//!   so sánh theo cấu trúc và cây thu / mở ảo hoá.
//! - [`minimap`]: bản thu nhỏ cả văn bản bên thanh cuộn (kiểu VS Code), bấm / kéo để cuộn.
//! - [`instance`]: lần chạy sau gửi file vào cửa sổ đang mở (Unix socket), đưa cửa sổ đó lên.
//! - [`tile`]: live tile: app ghi nội dung tile (JSON theo mẫu), Start screen của wdock vẽ.
//! - [`activation`]: đưa cửa sổ lên trước trên Wayland (xdg-activation token).
//! - [`i18n`]: chọn ngôn ngữ (dựa trên `rust-i18n`, dùng chung locale với app).

rust_i18n::i18n!("locales", fallback = "en");

pub mod activation;
pub mod appmenu;
pub mod button;
pub mod check;
pub mod chrome;
pub mod colortheme;
pub mod ctxmenu;
pub mod dnd;
pub mod dbusmenu;
pub mod filechooser;
pub mod filedialog;
pub mod findbox;
pub mod foreign;
pub mod i18n;
pub mod icons;
pub mod imgload;
pub mod instance;
pub mod json;
pub mod minimap;
pub mod notify;
pub mod style;
pub mod sysconf;
pub mod tabdrag;
pub mod taboverview;
pub mod tabs;
pub mod textinput;
pub mod tile;
pub mod tokens;
mod wlthread;
pub mod xdg;

pub use dbusmenu::{GlobalMenu, MenuItem, MenuStatus};
