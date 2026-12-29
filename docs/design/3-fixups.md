# Khác biệt cần sửa

Chỗ các app (và w11ui) đang làm khác nhau hoặc trượt trợ năng, luật đã chọn, và nơi cần sửa. Đường dẫn tính từ repo của từng app; `w11ui/…` là submodule (bản b085009). **Chưa sửa gì** — bảng này để duyệt trước.

Cột *Mức*: **A** = trợ năng hoặc sai rõ (nên sửa trước) · **B** = lệch giữa các app, thấy bằng mắt · **C** = chỉ là số lẻ, sửa khi đụng tới.

## Màu và chữ

| # | Hiện tại | Luật | Sửa ở | Mức |
|---|---|---|---|---|
| 1 | Chữ trên nút accent **trắng cố định**: trắng trên `#4cc2ff` (accent tối mặc định) = 2.0:1, trên Breeze `#3daee9` = 2.5:1 | `text-on-accent` theo độ chói của accent (> 0.18 → đen) | wgit `manage.rs:17`, `app.rs:1845, 1872, 2231, 2319`, `frame.rs:1223, 2576`, `merge.rs:297`, `rebase_dlg.rs:187`; wphotos `app.rs:221`, `edit.rs:861, 1432`; wmarkdown `app.rs:2534`; wapi `widgets.rs:299, 339`. filedialog `primary_button` (mod.rs:2099) đã đen ở theme tối nhưng chưa xét accent KDE | A |
| 2 | Chữ phụ theme tối = `text × 0.6` ≈ `#5f5f5f` trên `#1b1b1b` = **2.7:1** | `text-secondary` `#a3a3a3` (6.8:1) | `w11ui/src/style.rs` install: đặt `visuals.weak_text_color` | A |
| 3 | Nhãn theme tối `#8c8c8c` (egui), chữ nút `#d7d7d7` — hai màu cho cùng một vai | `text-primary` `#d7d7d7` / `#3c3c3c` cho cả hai | `style.rs`: `widgets.noninteractive.fg_stroke` | B |
| 4 | Lỗi/cảnh báo dùng mặc định egui `#ff0000`, `#ff8f00`/`#ff6400`; wgit có đỏ riêng `#d13438` | `danger`, `warning` | `style.rs` (error_fg_color, warn_fg_color); wgit `manage.rs:13`, `app.rs:2302`, `rebase_dlg.rs:200` | B |
| 5 | Ô nhập không có viền khi chưa focus (egui inactive.bg_stroke rỗng); filedialog tự đặt viền `stroke-divider` 1.75:1 | Viền `stroke-field` (≥ 3:1), focus: viền accent + đáy 2px | `style.rs` (inactive/hovered bg_stroke của TextEdit) hoặc helper `widgets::field` | A |
| 6 | Nền rê chuột: menu dùng đen/trắng alpha 12/14, wgit alpha 14/14, widget w11ui dùng xám đặc `#dcdcdc`/`#404040` (gần như không thấy trên title bar sáng) | `fill-subtle-hover` alpha 14 cho mọi thứ không viền | `w11ui/src/icons.rs:636, 657, 786` (button, text_button, side_row), `tabs.rs:98, 141, 202`; wapi `widgets.rs` tool_button, `ui.rs:999`; `ctxmenu.rs:34` (12 → 14) | B |
| 7 | Nền chọn: selection 0.22/0.32, segmented wmarkdown 0.16/0.30, badge wapi 0.16/0.28, wgit alpha 70 | Một `accent-tint` 0.20 / 0.30 | `style.rs:set_accent`; wmarkdown `app.rs:2641`; wapi `ui.rs:920`; wgit `frame.rs:49` | C |
| 8 | Hàng đang chọn: side_row = nền interact_selectable + vạch 3×16 bo 2 ở x+1; wapi request_row = hover × 1.4 + vạch 3×(h−14) ở x+0 | `fill-subtle-selected` + vạch 3×16 bo 1.5 ở x+1 | `icons.rs:786–790`; wapi `ui.rs:999–1000` | C |
| 9 | Nhấn nút thường theme sáng `#a5a5a5` (tối hơn hover nhiều) | `fill-control-pressed` `#d2d2d2` | `style.rs` (widgets.active.weak_bg_fill, light) | C |
| 10 | Nút accent: wapi sáng lên khi rê (×1.12), các app khác **không đổi màu** khi rê/nhấn (egui giữ nguyên `fill`) | `accent-hover` (pha 10%), `accent-pressed` (20%) | helper chung `widgets::accent_button` thay cho mọi `Button::fill(accent)` | B |
| 11 | Nhãn POST theme sáng `#b35c00` = 4.45:1 | `label-orange` `#a85400` (5.0:1) | wapi `model.rs:200` | C |

## Kích thước, khoảng cách, bo góc

| # | Hiện tại | Luật | Sửa ở | Mức |
|---|---|---|---|---|
| 12 | Bo control 5 (style, icons::button, text_button, side_row, + tab), wapi 6 cho khung, 5 cho nút; wgit 6 | `radius-md` **6** | `style.rs:52`; `icons.rs:636, 657, 786`; `tabs.rs:202`; wapi `widgets.rs` (5.0 → 6) | B |
| 13 | Bo trên tab và chân tab 7 | `radius-lg` 8 | `tabs.rs:93, 215` | C |
| 14 | Nút accent cao 32 (filedialog 104×32, wphotos 140×32), 30 (wapi), 26 (wgit, wmarkdown: egui mặc định) | `size-control` 30, rộng ≥ 96 trong hộp thoại | filedialog `mod.rs:1625, 2102`; wphotos `app.rs:227`; wgit, wmarkdown dùng helper chung | B |
| 15 | Lề ngang nút có chữ 10 | `pad-button-x` 12 | `style.rs:49` | C |
| 16 | Ô nhập cao 26 (egui), 28 (filedialog), ≈30 (URL bar wapi) | `size-control` 30 | `style.rs:51` (`interact_size.y` 26 → 30 cho TextEdit/Combo) hoặc helper | B |
| 17 | Thanh trạng thái: notepad/wmarkdown/wapi lề 12×3 (cao ≈ 22), wgit 30 cố định, wphotos lề 10×2 nền `surface-window`, fexplorer khung mặc định (8×2, nền window) | Cao **30**, lề 12, nền `surface-title`, vạch trên | notepad `app.rs:1322`; wmarkdown `app.rs:1632`; wapi `ui.rs:228`; wphotos `app.rs:1429–1433`; fexplorer `app.rs:2501` | B |
| 18 | Toolbar: wmarkdown/wphotos/wapi lề 6/8/3/3, notepad + wterminal menubar 6/6/2/2, wgit cmdbar 8/8/5/5, fexplorer khung mặc định + add_space | Lề 8/8/3/3, cao 36 | wmarkdown `app.rs:1543`; wphotos `app.rs:1330`; wapi `ui.rs:84`; notepad `app.rs:1281`; wterminal `app.rs:256`; fexplorer `app.rs:2097, 2271` | B |
| 19 | Sidebar mặc định 200 (filedialog), 210 (fexplorer), 230 (outline wmarkdown), 250 (wapi); lề 6×4, mặc định, 8/6/10/6, 8/6/8/6 | 240 (160–400), lề 8 | `filedialog/mod.rs:1459`; fexplorer `app.rs:2576`; wmarkdown `app.rs:1679`; wapi `ui.rs:310` | C |
| 20 | Pane: wphotos thông tin 14/12/12/8, wapi request 14/14/10/6, response 14/14/8/6 | `inset-pane` 12 | wphotos `app.rs:1601`; wapi `ui.rs:573, 591` | C |
| 21 | Hộp thoại: thân theo CentralPanel (lề 8); chân filedialog 14/14/12/14; nút 104×32 và 96×30 trong cùng module | Lề 16; nút 96×30 | `chrome.rs:364` (dialog_window: frame lề 16); `filedialog/mod.rs:1524, 1625, 2102` | B |
| 22 | Hàng request wapi 30, các danh sách khác 28 | `size-row` 28 | wapi `ui.rs:995` | C |
| 23 | Nút × trong tab 22×22 (dưới vùng bấm 24) | 24 | `tabs.rs:127` | A |
| 24 | Toast: wphotos 2.5 s, lề 14×8; wmarkdown/wapi 4 s trên thanh trạng thái | 4 s; toast lề 12×8 | wphotos `app.rs:2093, 2106` | C |
| 25 | Thanh thông tin wgit lề 10×6; hộp lỗi wapi lề 10, nền × 0.12 | Lề 12×8; nền × 0.16 / × 0.24 | wgit `views.rs:597`; wapi `ui.rs:813–815` | C |
| 26 | Bóng popup egui mặc định lệch phải `[6, 10]` blur 8 | `shadow-flyout` `[0, 8]` blur 16 | `style.rs` (popup_shadow) | C |
| 35 | Nút dồn phải sau `egui::MenuBar` lố ra 6 px (MenuBar chiếm hết bề rộng còn lại + `item_spacing.x`) | Phần phải vẽ trước, MenuBar sau (mục **Khoảng cách** §5) | wphotos `app.rs:1355`; wmarkdown `app.rs:1567`; wapi **đã sửa** | A |
| 36 | Mép phải các hàng khác nhau: toolbar 1, đầu pane 13, hàng URL 37 px (wapi) | Mọi hàng dồn phải cách viền 12 (**Khoảng cách** §3) | wapi **đã sửa** (toolbar `margin_bar()`, pane 14 → 12, ô URL tính đúng phần còn lại); các app khác: đo lại | A |
| 37 | `item_spacing.x` của w11ui = 6 (giữa mọi widget cạnh nhau) | 8 giữa hai control; 2 giữa nút icon liền nhau | `style.rs` `item_spacing`; kiểm lại các hàng dày đặc trước khi đổi | B |
| 38 | Nút mở pane phải: wapi đặt `>_` trong hàng URL; wmarkdown gợi ý Outline không có phím | Nút cuối bên phải toolbar, `icons::button`, gợi ý `Tên (Alt+P)` (**Khung** › Nút mở / đóng pane) | wapi **đã sửa**; wmarkdown `app.rs:1571` thêm phím vào gợi ý | A |

## Chữ và icon

| # | Hiện tại | Luật | Sửa ở | Mức |
|---|---|---|---|---|
| 27 | Cỡ chữ lẻ: 12.5 (tiêu đề cửa sổ đơn, gợi ý wapi, outline trống), 13 (tiêu đề outline, mono wapi, chip trạng thái), 14 (tab và hàng wapi) | `small` 12 · `body` 13.5 · `mono` 12.5 | `chrome.rs:208`; wmarkdown `app.rs:1694, 1698`; wapi `ui.rs:915, 1020, 1023`, `widgets.rs` (`mono(13.0)` → TextStyle::Monospace) | C |
| 28 | Icon cỡ lẻ: hàng icon menu 17, đinh ghim 13, kính lúp wapi 13, chevron 9, icon Gần đây 22, trang trống 36 | 16 · 14 · 14 · 10 · 24 · 32 | `ctxmenu.rs:141`; `icons.rs:668, 804`; wapi `ui.rs:286, 329, 827`, `widgets.rs:185`, `json_view.rs:238` | C |
| 29 | wapi tự vẽ icon riêng (Send, Save, Clock) nét cố định 1.3/1.4 | Đưa vào `icons::Icon`, nét theo công thức | wapi `widgets.rs:247, 257, 282` → `w11ui/src/icons.rs` | B |
| 30 | Vạch chỉ báo: tab wapi 2.5 px thu vào 8; segmented wmarkdown 2 px thu vào 9 | `stroke-indicator` 3 px, bo 1.5, thu vào 8 | wapi `ui.rs:953`; wmarkdown `app.rs:2643–2646` | C |
| 31 | Spinner 13, 26, 28, 32 | 14 trong dòng · 24 trong pane · 32 toàn cửa sổ | wgit `frame.rs:724`; wapi `ui.rs:751`; wphotos `edit.rs:1208` | C |

## Hành vi

| # | Hiện tại | Luật | Sửa ở | Mức |
|---|---|---|---|---|
| 32 | Widget tự vẽ (icons::button, text_button, side_row, tab, segmented, nút cửa sổ, tool_button wapi) **không vẽ focus** khi đi bằng Tab | Vòng `focus-ring` 2 px | helper `tokens::paint_focus` gọi trong từng widget | A |
| 33 | Checkbox egui: ô xám, dấu tích màu chữ | Đã tích: nền accent + dấu tích `text-on-accent`; chưa tích: viền `stroke-field` | `style.rs` hoặc helper `widgets::checkbox` | B |
| 34 | Chưa có switch | Component Switch (40 × 20) | `w11ui` mới | C |

## Ngoại lệ được giữ

- **wgit** theo bố cục OpenGit (`~/code/opengit-src`): menubar + command bar, dải nút công cụ 44 px bên trái (nút 32×32 bo 8), tab tiêu đề công cụ kiểu nền tô (`header_tab`), status bar 30. Giữ nguyên bố cục; chỉ áp màu, chữ, khoảng cách của hệ thống này.
- **Nút cửa sổ kiểu Breeze**: ô 22 px rộng (nhỏ hơn 24) vì theo đúng cỡ của KDE.
- **Lề dọc toolbar 3 px**: giữ chiều cao 36.
