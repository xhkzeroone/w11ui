# Checklist áp ngôn ngữ thiết kế cho một app (mọi luật, không chọn lọc)

Mỗi app đi hết danh sách, đánh dấu từng dòng. Bố cục riêng chỉ giữ ở chỗ trang ghi là ngoại lệ (wgit theo OpenGit, nút cửa sổ Breeze).

## Khoảng cách và khung
- [ ] **Kiểu khung** (1-frame.md › Hai kiểu khung): app có tab → dải tab + toolbar có menu (menu ẩn khi Global Menu hiện); app **không tab** → `simple_title_bar` (chỉ tên) + `chrome::toolbar` (chỉ nút tính năng: ← / Mở ▾ trái; lệnh dùng nhiều, ⋯, nút pane phải), **không** `MenuBar` trong cửa sổ; lệnh ít dùng trong ⋯ hoặc bánh răng; vẫn xuất Global Menu đủ và giữ mọi phím tắt. Thiếu chỗ: `icons::text_button_compact(.., true)`.
- [ ] **Lệnh nào ở đâu** (1-frame.md): toolbar = cần trong hầu hết các lần mở app; ⋯ = thỉnh thoảng; Cài đặt = đặt một lần; chỗ riêng trong nội dung; chỉ menu + phím = lệnh cửa sổ, phím thuần. Menu / Global Menu có đủ mọi lệnh. Không lệnh nào ở hai chỗ nhìn thấy cùng lúc.
- [ ] Lệnh dùng nhiều nằm thẳng trên thanh (toolbar hoặc thanh tiêu đề có lệnh), không giấu trong ⋯; nút có chữ thì chữ **ngắn** (1–3 từ: "Tiếp", "Mở", "Xem trên web"), tên đủ ở tooltip và trong menu.
- [ ] Toolbar / menubar: `tokens::margin_bar()` (có thanh bên: 8 trái / 12 phải) hoặc `margin_bar_single()` (12 / 12), cao 36.
- [ ] MenuBar vẽ sau cùng; phần dồn phải vẽ trước trong `right_to_left`.
- [ ] Thanh trạng thái: **`w11ui::chrome::status_bar(ui, id, |ui| ..)`** cho mọi app (cao `STATUSBAR_H` **34** (vạch 1 + 4 + 24 + 4 + viền 1), `margin_status()`, nền `title_fill`, vạch trên, chữ nhỏ, nhóm cách 12 + `tokens::vsep`). Control trong thanh cao 24: nút icon `icons::status_button` (28 × 24, bo 4), nên nền hover / chọn cách mép trên dưới 4.
- [ ] Pane nội dung lề 12; thanh bên lề 8; hộp thoại lề 16; flyout 6.
- [ ] Mọi hàng dồn phải chung một mép (viền − 12), ô co giãn lấy phần còn lại.
- [ ] `item_spacing` 8 giữa control, 2 giữa nút icon liền nhau, vạch 1 × 16 giữa nhóm.
- [ ] Khoảng dọc theo bảng quan hệ (4 / 8 / 12 / 16 / 24 / 40).
- [ ] Không gì chạm mép vùng: panel trái/phải/dưới và thanh ngang có lề bốn phía; nền hover / chọn của hàng lùi 4 mỗi bên, 1 trên dưới (`tokens::row_fill_rect`), không chạm đường kẻ `|`.
- [ ] Panel / tool window mặc định và tối thiểu đủ cao để mọi nút của nó hiện trọn.
- [ ] **Panel kéo giãn được (`.resizable(true)`) không bao giờ tự giãn theo nội dung**: độ rộng (cao) là mặc định hoặc do người dùng kéo. Thân panel luôn mở bằng `let ui = &mut w11ui::chrome::contained(ui);` (hoặc `chrome::contain(ui, |ui| ..)`); nội dung quá khổ thì xuống dòng, cuộn hoặc bị cắt ở mép. Không có nó, egui nới panel vừa nội dung và nhớ lại: chỉ cần một `set_width(chỗ trống − lề)` trừ sai vài px là panel rộng thêm mỗi khung hình tới khi chạm `size_range` (lỗi đã lặp ở nhiều app).

## Tab
- [ ] Tab mới (nút +, Ctrl+T) thêm vào **cuối** dải tab, **lần nào cũng thêm**: không chặn, không giới hạn số tab, kể cả khi tab đang mở hay một tab khác đã là trang Bắt đầu.
- [ ] **Không lựa chọn nào dùng chung giữa các tab**: panel, pane, tool window, kiểu xem, sắp xếp, file ẩn, thanh trạng thái, word wrap, số dòng, zoom, ô tìm đang mở (cùng chữ), cuộn, con trỏ nằm trong struct tab. Đổi ở tab 1 thì tab 2 không đổi; quay lại tab thấy y như lúc rời. Giá trị mới chỉ lưu vào `Settings` làm mặc định cho tab tạo sau. Chung cả app chỉ có những gì trong hộp Cài đặt (ngôn ngữ, font, theme, hồ sơ terminal, gần đây).
- [ ] Flyout của tab (ô tìm…) không tự đóng khi đổi tab hay bấm vào nội dung; chỉ Esc, × hoặc nút đã mở nó.
- [ ] Tìm trong nội dung (Ctrl+F) là **FindBox** nổi ở góc trên phải như Notepad (`w11ui::findbox`), không phải thanh ngang hết cửa sổ; số kết quả ở cuối ô, tuỳ chọn là nút bật/tắt hiện ngay trên hộp (không giấu vào menu ⋯), "Không thấy" là dòng nhỏ dưới hộp ([FindBox](components/FindBox/README.md)).

## Việc chạy nền với dữ liệu
- [ ] Việc thay đổi dữ liệu của người dùng (chép, di chuyển, xoá, giải nén, push, pull, commit…) **luôn cho thấy nó đang chạy và nó kết thúc ra sao**: quá 300 ms thì có cửa sổ tiến trình (việc gì, ở đâu, bao nhiêu phần trăm, đang làm tới đâu; đóng cửa sổ chỉ là ẩn), thanh trạng thái cũng hiện; xong, lỗi hay bị dừng đều gửi thông báo hệ thống (`w11ui::notify`, lỗi thì để đó tới khi người dùng đóng). Việc bấm liên tục (stage một file) chỉ báo khi lỗi.
- [ ] Đang có việc như vậy thì **không đóng cửa sổ** (hộp thoại nói việc gì đang chạy), không đóng tab và không tách tab đang chứa nó. Dừng là dừng an toàn: không để lại tệp viết dở, không đụng tới bản gốc (như Ctrl+C của git).

## Mở app và file
- [ ] Theo [Mở app và mở file](5-open.md): file thành tab ở cửa sổ dùng gần nhất và cửa sổ đó **lên trước** (cả khi thu nhỏ); không có token thì mở cửa sổ mới. Mở file bằng `xdg::open_detached` / `xdg::launch`, không `xdg-open`; nhận bằng `Instance::poll_raise`.

## Control
- [ ] Hộp thoại: `chrome::dialog_window` + `chrome::dialog_body(ui, nội dung, nút)` (nút bám đáy phải, cách đáy/phải 16). Không `egui::Modal` trong cửa sổ. **Khung tự vẽ, không dùng khung hệ thống** (từ 2026-12-28): thanh trên 40 chỉ có nút Đóng, không chữ tiêu đề; viền 1 px; kéo thanh để dời, kéo cạnh để đổi cỡ. Cửa sổ riêng như wfiledialog: `simple_title_bar` (chữ tiêu đề thay tab, đủ nút) + `window_frame`.
- [ ] Nút có chữ: `w11ui::button::{accent, standard, danger, subtle}`; hàng nút hộp thoại `.dialog()` (≥ 96), nút chính bên trái nút Huỷ, một nút accent mỗi vùng.
- [ ] Nút icon 32 × 30, icon 16, nền Subtle (`icons::subtle_fill`), bo 6, vòng focus.
- [ ] Ô nhập cao 30, có viền `stroke_field` (style chung), ô tìm có icon 14.
- [ ] Checkbox `w11ui::check::checkbox`; mục chọn `check::option(_value)`; radio egui.
- [ ] Bản gọn 24 (`.compact()`, chip lọc) chỉ trong hàng dày.
- [ ] Nút đang bật (pane mở) và ô đang chọn của SegmentedControl: **nền xám `subtle_selected`** (đen 30 / trắng 36), bo 6, không tô màu nhấn, không vạch dưới. Một kiểu cho mọi app (`icons::button(.., active)`, `icons::subtle_fill(.., on)`).
- [ ] Hàng danh sách / bảng 28, bo 6; rê `subtle_hover`; chọn trong nội dung `accent_tint`; chọn ở điều hướng `subtle_selected` + viên 3 × 16.
- [ ] Cây: thụt 16, chevron 10 + 6.
- [ ] Tab: bo 8, nút × 24 (w11ui::tabs).
- [ ] InfoBar: `tokens::infobar_frame`.
- [ ] Badge: số cao 16 nền `accent_tint`; nhãn chữ cao 24, lề 10, nền màu nhãn × 0.16 / 0.24, chữ đậm màu nhãn; màu nhãn giữ nghĩa (xanh lá thành công/GET, cam đã sửa/POST, xanh dương thông tin/PUT/remote, tím nhánh/PATCH, đỏ lỗi/DELETE).
- [ ] Spinner 14 trong dòng, 24 trong pane, 32 toàn cửa sổ.
- [ ] Trang trống: icon 32 `text_secondary`, cách đỉnh 40, tiêu đề 15 đậm, câu phụ `text_secondary`.
- [ ] Nút mở pane phải: nút cuối toolbar, `Icon::PreviewPane`, Alt+P, mục check trong Xem.

## Màu, chữ, icon
- [ ] Không màu cứng trong giao diện: dùng `tokens::colors` (`danger`, `warning`, `success`, `accent_tint`, `subtle_*`, `stroke_*`, `text_*`). Màu dữ liệu (đồ thị, diff, cú pháp, nhãn) giữ.
- [ ] Chữ trên accent: `on_accent` (không trắng cố định).
- [ ] Danh sách điều hướng (sidebar, breadcrumb, ô This PC): icon **khối màu Windows 11** `icons::place` / `side_row` (`paint_nav`), không dùng icon nút.
- [ ] Menu chuột phải / popup: luôn qua `ctxmenu` (`begin` trong `context_menu`/`Popup::menu`, hoặc `ctxmenu::panel` cho menu tự mở bằng Area); mục có lệnh tương ứng trên thanh công cụ thì có icon đó (Xuất, Tải lại, Sao chép…); chữ luôn thẳng một cột (ctxmenu chừa ô icon).
- [ ] Icon lệnh, menu: **hai màu** (`icons::paint_color`): nét `text_primary` + một phần nhấn `tone_blue` (vàng nâu cho bìa/giấy); vùng kín nhấn tô `tone × 0.16 / 0.22`. Tắt = một màu `text_disabled` (`icons::paint`). Không màu riêng từng icon (`accent_of` đã bỏ khỏi w11ui). Ổ đĩa, file, thư mục lớn là hình minh hoạ, giữ màu.
- [ ] Nét icon tự vẽ `tokens::icon_stroke(size)` (1.33 ở 16); cỡ 10 / 14 / 16 / 18 / 24 / 32.
- [ ] Cỡ chữ theo tokens: 11.5 / 12 / 13.5 / 15 / 20 / 26, mono 12.5.

## Icon app
- [ ] `assets/<app>.svg` = bản tấm kính mờ đã duyệt; `<app>-16.svg` cài vào `hicolor/16x16/apps`.
- [ ] SVG icon app **không dùng filter, clipPath, mask, pattern**: KDE vẽ bằng QtSvg, bỏ qua chúng (quầng màu tràn ra ngoài tấm, mất bóng). Sinh bằng `gen.py` rồi chạy `app-icons/qtsafe.py`; kiểm bằng render Qt (PyQt6 QSvgRenderer) so với rsvg.

## Kiểm
- [ ] Chụp tối + sáng (HOME giả), đo mép phải, chiều cao control.
- [ ] `cargo fmt`, `cargo test`, `cargo clippy` sạch; gỡ móc chụp tạm.
- [ ] Cài bằng `install.sh` của app.
