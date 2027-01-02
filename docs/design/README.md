# W11 — ngôn ngữ thiết kế của họ app w11ui

W11 là ngôn ngữ giao diện chung của các app viết bằng Rust + egui 0.38 trên thư viện **w11ui**, chạy trên KDE Plasma 6 Wayland: fexplorer, WNotepad, WMarkdown, WTerminal, WGit, WPhotos, WAPI. Hướng đã chọn: **khung và cách dùng của Windows 11, chi tiết lấy từ wapi** (panel bo tròn, nhãn màu, tab gạch chân, nút accent nổi bật, nút chữ nhẹ).

Mọi con số ở đây rút từ mã thật (w11ui b085009 và mã các app ngày 2026‑12‑28). Chỗ nào các app làm khác nhau, tài liệu chọn **một** luật và ghi phần lệch vào mục *Khác biệt cần sửa*. Giá trị đánh dấu **ĐỀ XUẤT** là luật mới, mã chưa làm theo.

## Nguyên tắc

1. **Giống Windows 11 ở chỗ người dùng đã quen**: title bar có tab (app nhiều tài liệu) hoặc chứa lệnh như Media Player (app không tab), ba nút cửa sổ, menu chuột phải có hàng icon trên cùng, nút chính bên trái nút Huỷ, Esc đóng, Enter đồng ý.
2. **Hoà vào KDE ở chỗ hệ thống quyết định**: màu nhấn từ `kdeglobals`, thứ tự và kiểu nút cửa sổ từ `kwinrc` (Breeze hoặc Windows), font hệ thống qua fontconfig, Global Menu khi Plasma có (app không tab không vẽ menu trong cửa sổ cả khi Global Menu tắt), hộp thoại là cửa sổ thật có khung hệ thống.
3. **Một bề mặt, ít viền**: thân cửa sổ là một màu (`surface-window`); thanh tiêu đề và thanh trạng thái tối hơn một bậc (`surface-title`); vùng nhập liệu sáng/tối nhất (`surface-field`). Tách vùng bằng một vạch 1px `stroke-divider`, không bằng bóng.
4. **Nút nhẹ là mặc định**: trong toolbar, menu, danh sách, mọi thứ không có nền cho tới khi rê chuột (`fill-subtle-hover`). Nút accent tối đa **một** cái mỗi vùng.
5. **Không chuyển động trang trí**: hover và chọn đổi ngay; chỉ spinner và chuyển động có sẵn của egui.
6. **Ai cũng đọc được**: chữ ≥ 4.5:1, viền control và icon ≥ 3:1, focus bàn phím luôn thấy, vùng bấm ≥ 24 px.
7. **Mỗi tab là một phiên riêng, không có lựa chọn dùng chung giữa các tab**: mọi trạng thái xem và mọi lựa chọn bật/tắt trong cửa sổ thuộc về tab đang mở. Ví dụ: panel và pane (ảnh thu nhỏ, mục lục, Preview, filmstrip, thông tin, tool window), kiểu xem và cách sắp xếp, hiện file ẩn, thanh trạng thái, word wrap, số dòng, zoom, ô tìm đang mở cùng chữ trong đó, vị trí cuộn và con trỏ. Đổi ở tab này thì tab khác không đổi theo; quay lại tab thì thấy đúng như lúc rời. Flyout của tab (ô tìm…) không tự đóng khi đổi tab hay khi bấm vào nội dung, chỉ đóng bằng Esc, nút × hoặc nút đã mở nó. Tab mới (nút +, Ctrl+T) nằm **cuối** dải tab, lần nào bấm cũng mở (người dùng mở bao nhiêu tab, kể cả bao nhiêu tab Bắt đầu, là việc của họ; app không chặn), và mở theo lựa chọn gần nhất (lựa chọn đó được lưu làm mặc định cho tab sau, không đổi tab đang mở). Chung cho cả app chỉ có những gì nằm trong hộp Cài đặt: ngôn ngữ, font, theme, hồ sơ terminal, danh sách mở gần đây.

## Cách dùng hệ thống này

- **Tokens** (màu, chữ, khoảng cách, bo góc, kích thước) nằm trong `tokens.json`, hai theme **Sáng** và **Tối** (theme đầu là mặc định). Trong Rust chúng là module đề xuất `w11ui::tokens` (mục *Mã đề xuất*): `tokens::SPACE_8`, `tokens::RADIUS_MD`, `tokens::color(&visuals).text_secondary`… Không viết số trần trong app.
- **Màu đi theo cặp**: mỗi `text-*` có ghi nó đọc được trên nền nào. Chữ trên nền accent là `text-on-accent`, **không bao giờ là trắng cố định** (trắng trên xanh Windows tối `#4cc2ff` chỉ 2.0:1).
- **Mỗi component** có trang riêng: số đo, trạng thái (thường / rê chuột / nhấn / tắt / focus), luật khoảng cách và bản xem trước. Bản xem trước là HTML tĩnh dựng lại đúng số đo của widget egui, không phải mã chạy được.
- Tài liệu dùng px của egui (điểm logic, nhân theo hệ số scale của màn hình).

## Nền tảng

### Lưới và khoảng cách

Lưới **4 px**. Thang: `2 · 4 · 6 · 8 · 12 · 16 · 24 · 32 · 48`. `2` và `6` chỉ dùng **bên trong** một control hoặc giữa các nút icon liền nhau; giữa các component và giữa các nhóm luôn là bội của 4. **Không dùng 3, 5, 10, 14** (ngoại lệ duy nhất: lề dọc toolbar 3 px để toolbar cao đúng 36).

| Quan hệ | Khoảng | Token |
|---|---|---|
| Hai nút icon liền nhau trong toolbar / title bar | 2 | `space-2` |
| Icon → chữ trong nút, hàng, tab | 8 | `space-8` |
| Nhãn → ô nhập cùng hàng | 8 | `space-8` |
| Nhãn đặt trên → ô nhập | 4 | `space-4` |
| Hai hàng của một form | 8 | `space-8` |
| Các nút trong chân hộp thoại | 8 | `space-8` |
| Hai nhóm nút trong toolbar | 12 (hoặc vạch ngăn với 6 mỗi bên) | `space-12` |
| Các mục thanh trạng thái | 12, nhóm ngăn bằng vạch | `space-12` |
| Hai phần (section) trong pane | 16 | `space-16` |
| Nội dung hộp thoại → hàng nút | 16 | `space-16` |
| Khối lớn trên trang bắt đầu | 24 | `space-24` |
| Mép trên → nội dung trang trống / trang bắt đầu | 48 (pane nhỏ: 32) | `space-48` |

**Từ component tới viền khung** (lề trong):

| Vùng | Trái/phải | Trên/dưới | Token |
|---|---|---|---|
| Title bar (sau nút cửa sổ bên trái) | 6 | — | — |
| Thanh tiêu đề có lệnh (app không tab) | 6 (sau nút cửa sổ bên trái + 8) | 4 trước nút cửa sổ; 12 khi nút cửa sổ đều ở trái | — |
| Toolbar, menubar, command bar | 8 trái (theo thanh bên), 12 phải (theo pane) | 3 | `inset-sidebar`, `inset-pane`, `inset-bar-y` |
| Thanh trạng thái | 12 | căn giữa trong 30 | `inset-status` |
| Sidebar điều hướng | 8 | 8 | `inset-sidebar` |
| Pane nội dung (thông tin, request, outline) | 12 | 12 | `inset-pane` |
| Hộp thoại (cửa sổ hệ thống) | 16 | 16 | `inset-dialog` |
| Menu, popup | 6 | 6 | `inset-flyout` |

Với nút icon 32 px (icon 16 ở giữa), lề 8 của toolbar làm icon đầu tiên cách viền cửa sổ **16 px**; chữ thanh trạng thái cách viền 12.

Các vùng xếp chồng dùng **chung mép phải** (viền − 12) và chung mép trái trong mỗi cột: luật đầy đủ ở mục **Khoảng cách**.

### Chữ

Một họ sans của hệ thống (fontconfig `sans-serif`, trên Plasma thường là Noto Sans), họ đậm riêng `style::bold()`, họ mono hệ thống (Hack). Cỡ gốc `Options::body_size = 13.5`.

| Style | Cỡ / dòng | Đậm | Dùng cho |
|---|---|---|---|
| `caption` | 11.5 / 16 | 400 | dòng thứ hai, badge, nhãn thumbnail |
| `small` | 12 / 16 | 400 | thanh trạng thái, gợi ý, tiêu đề cột |
| `body` | 13.5 / 20 | 400 | mặc định: nhãn, nút, menu, tab |
| `body-strong` | 13.5 / 20 | 700 | tiêu đề nhóm trong pane |
| `subtitle` | 15 / 22 | 700 | câu hỏi của hộp thoại, tên tài liệu sửa tại chỗ |
| `title` | 20 / 28 | 700 | tiêu đề trang trong app (`Heading`) |
| `display` | 26 / 32 | 700 | tên app trên trang bắt đầu, hộp Giới thiệu |
| `mono` | 12.5 / 18 | 400 | code, URL, JSON, hash |

Luật: chữ trong giao diện viết hoa đầu câu ("Mở thư mục", không "Mở Thư Mục"). Không dùng chữ nghiêng cho giao diện. Không dùng cỡ khác ngoài bảng (12.5, 13, 14 hiện có → gộp về `small` / `body`).

### Màu

Ba lớp nền, sáng/tối:

| Lớp | Sáng | Tối | Ở đâu |
|---|---|---|---|
| `surface-title` | `#e6e8ec` | `#131313` | title bar, thanh trạng thái, chân hộp thoại |
| `surface-window` | `#f8f8f8` | `#1b1b1b` | thân cửa sổ, tab đang chọn, menu |
| `surface-field` | `#ffffff` | `#0a0a0a` | ô nhập, vùng soạn thảo, terminal |

Ba mức chữ: `text-strong` (đen/trắng), `text-primary` (`#3c3c3c` / `#d7d7d7`), `text-secondary` (`#616161` / `#a3a3a3`), cộng `text-disabled`. Màu nhấn `accent` lấy từ KDE, mặc định xanh Windows `#005fb8` / `#4cc2ff`. Bốn màu trạng thái `success`, `warning`, `danger`, `info` và năm **màu nhãn** `label-*` (chỉ để phân loại: method HTTP, nhánh git, loại tệp).

Nền tô của trạng thái (thanh thông tin, chip, hộp lỗi) là màu đó **× 0.16 ở theme sáng, × 0.24 ở theme tối**, viền màu đó × 0.5; chữ trên nền tô là chính màu đó hoặc `text-primary`.

### Bo góc

`radius-sm 4` cho thứ nằm trong bề mặt khác (hàng menu, nút × nhỏ) · `radius-md 6` cho mọi control và hàng · `radius-lg 8` cho bề mặt nổi (menu, popup, tooltip, toast) và góc trên của tab · `radius-pill` cho badge/chip/switch. Bo góc lồng nhau: bên trong = bên ngoài − lề (menu 8, lề 6 → hàng ≈ 2…4, dùng 4).

### Độ nổi

| Mức | Gì | Cách vẽ |
|---|---|---|
| 0 | thân cửa sổ, pane | `surface-window`, không viền |
| 1 | thẻ / khung bo tròn trong nội dung | `surface-field` hoặc nền tô, `radius-md`, viền `stroke-divider` hoặc không, **không bóng** |
| 2 | menu, popup combo, tooltip, toast | `surface-flyout`, viền 1px `stroke-divider`, `radius-lg`, `shadow-flyout` |
| 3 | cửa sổ, hộp thoại | cửa sổ thật; bóng do KWin vẽ |

### Chuyển động

Hover, nhấn, chọn: **đổi ngay** (`duration-state 0ms`). Chỉ còn: chuyển động có sẵn của egui (200 ms), spinner, toast (hiện 4 s). Việc ngắn hơn 300 ms không hiện spinner. Khi KDE tắt hiệu ứng (`AnimationDurationFactor=0` trong `kdeglobals`), đặt `animation_time = 0` và spinner chỉ đứng yên (ĐỀ XUẤT: `sysconf` đọc khoá này).

## Focus bàn phím và trợ năng

- **Vòng focus**: 2 px `focus-ring` (đen ở theme sáng, trắng ở theme tối), vẽ **ngoài** control 1 px, bo góc = bo của control + 1. Mọi widget tự vẽ (`icons::button`, `text_button`, tab, segmented, hàng sidebar, nút cửa sổ) phải vẽ nó khi `response.has_focus()`. Hiện không widget tự vẽ nào làm việc này (ĐỀ XUẤT: `tokens::paint_focus`).
- **Ô nhập đang focus**: viền 1 px `accent` + đáy 2 px `accent` (thay cho vòng focus).
- **Thứ tự Tab** đi theo thứ tự đọc: title bar → toolbar → sidebar → nội dung → thanh trạng thái. Esc đóng popup trước, rồi hộp thoại.
- **Tương phản** (đã đo): `text-primary` 10.4:1 / 12.0:1, `text-secondary` 5.8:1 / 6.8:1 trên `surface-window`; viền ô nhập `stroke-field` 3.3:1 / 4.0:1; accent trên nền 5.9:1 / 8.6:1. Màu cần phân biệt khác nhau cả về độ sáng, không chỉ sắc độ; trạng thái luôn có thêm icon hoặc chữ, không chỉ màu.
- **Vùng bấm** tối thiểu 24 × 24 (`size-control-compact`); control thường 30. Nút × trong tab hiện 22 × 22 → 24.
- **Tooltip** cho mọi nút chỉ có icon: "Tên hành động (Phím tắt)".
- Phím tắt giữ chuẩn Windows/KDE: Ctrl+T tab mới, Ctrl+W đóng tab, Ctrl+Tab đổi tab, F2 đổi tên, Del xoá, Alt+← / Alt+→, F11 toàn màn hình.

## Các mục khác của tài liệu

- [Khoảng cách](0-spacing.md): thang khoảng cách, lề từng vùng, khoảng giữa các control.
- [Khung cửa sổ](1-frame.md): hai kiểu khung (có tab: dải tab + toolbar có menu; không tab: thanh tiêu đề có lệnh, không toolbar), nút cửa sổ, sidebar, thanh trạng thái, hộp thoại.
- [Icon](2-icons.md) và [icon app](2b-app-icons.md): lưới, nét, hai màu, cỡ quang học, cách vẽ icon mới.
- [Khác biệt cần sửa](3-fixups.md): bảng từng chỗ các app lệch nhau và luật đã chọn.
- [Mã](4-code.md): module `w11ui::tokens` (nay ở `src/tokens.rs`).
- [Mở app và mở file](5-open.md): từ dock, menu Start, fexplorer, app khác: có cửa sổ rồi thì cửa sổ đó lên trước, file thành tab; không đưa lên được thì mở cửa sổ mới.
- [Live tile](6-tiles.md): app ghi nội dung tile (JSON theo mẫu, có hạn), dock vẽ kiểu Fluent trên Start screen; lưới 48 / khe 8, lật frame 6 giây.
- [Checklist](rules-checklist.md): mọi luật, để đi hết từng dòng khi áp cho một app.
- [Components](components/): từng control (số đo, trạng thái, khoảng cách). Tokens máy đọc được: [`tokens.json`](tokens.json).
