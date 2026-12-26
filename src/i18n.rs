//! Chọn ngôn ngữ. Locale là toàn cục (của `rust-i18n`), nên đổi ở đây thì
//! cả thư viện lẫn ứng dụng (nếu app cũng dùng `rust-i18n`) đều đổi theo.

/// Các ngôn ngữ thư viện có bản dịch: (mã, tên hiển thị bằng chính ngôn ngữ đó).
pub const LANGUAGES: &[(&str, &str)] = &[("en", "English"), ("vi", "Tiếng Việt")];

/// Đoán ngôn ngữ từ biến môi trường: `APP_LANG` > `LC_ALL` > `LC_MESSAGES` > `LANG`.
/// Trả về mã có trong `supported`, mặc định `"en"`.
pub fn detect(supported: &[&str]) -> String {
    for var in ["APP_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            let code = v.split(['_', '.', '@', '-']).next().unwrap_or("").to_lowercase();
            if code.is_empty() || code == "c" || code == "posix" {
                continue;
            }
            if supported.contains(&code.as_str()) {
                return code;
            }
        }
    }
    "en".into()
}

pub fn set(locale: &str) {
    rust_i18n::set_locale(locale);
}

pub fn current() -> String {
    rust_i18n::locale().to_string()
}
