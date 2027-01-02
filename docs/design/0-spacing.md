# Khoảng cách

Luật này áp cho **mọi** màn hình của mọi app: control cách viền bao nhiêu, cách nhau bao nhiêu, và thẳng hàng với cái gì. Một khoảng không có trong mục này là khoảng sai. Số đo tính bằng px logic (egui point), từ **mép trong viền cửa sổ** (viền 1 px không tính).

## 1. Ba luật gốc

1. **Lưới 4.** Mọi khoảng giữa hai component là một trong `4 · 8 · 12 · 16 · 24 · 32 · 48`. `2` và `6` chỉ dùng *bên trong* một control hoặc giữa hai nút icon liền nhau. Không dùng 3, 5, 10, 14 (ngoại lệ: lề dọc 3 của toolbar để thanh cao đúng 36).
2. **Lề theo vùng.** Mỗi vùng có một lề trong cố định (bảng mục 2). Control đầu và cuối của một hàng chạm đúng lề đó, không thụt thêm, không lố ra.
3. **Căn cột.** Các vùng xếp chồng theo chiều dọc dùng **chung mép**: mọi thứ dồn phải kết thúc trên cùng một đường dọc, mọi thứ ở đầu hàng bắt đầu trên cùng một đường dọc (mục 3).

## 2. Lề từ viền vào

| Vùng | Trái | Phải | Trên / dưới | Token |
|---|---|---|---|---|
| Title bar (dải tab) | 6 | nút cửa sổ sát viền | — | — |
| Thanh tiêu đề có lệnh (app không tab) | 6 | 4 trước nút cửa sổ; **12** khi nút cửa sổ đều ở trái | nút 30 giữa thanh 40 | `command_title_bar` |
| Toolbar, menubar, command bar | **8** (= thanh bên) | **12** (= pane) | 3 | `inset-sidebar`, `inset-pane`, `inset-bar-y` |
| Thanh bên điều hướng | 8 | 8 | 8 | `inset-sidebar` |
| Pane nội dung (request, kết quả, thông tin, outline) | 12 | 12 | 12 (đầu pane có tiêu đề: 10) | `inset-pane` |
| Thanh trạng thái | 12 | 12 | căn giữa trong 30 | `inset-status` |
| Hộp thoại (cửa sổ hệ thống) | 16 | 16 | 16 | `inset-dialog` |
| Menu, popup, flyout | 6 | 6 | 6 | `inset-flyout` |
| Thanh thông tin trong pane | theo pane | theo pane | — | — |

Toolbar có lề trái và phải khác nhau vì nó nằm trên **hai cột**: đầu trái của nó đứng trên thanh bên (8), đầu phải đứng trên pane (12). App không có thanh bên: toolbar 12 cả hai đầu.

## 3. Căn cột

**Mép phải chung.** Trong một cửa sổ, nút cuối của toolbar, nút cuối ở đầu pane (Lưu), nút cuối của hàng nhập (Gửi), dải tab nội dung và chữ cuối của thanh trạng thái kết thúc trên **cùng một đường**: viền phải − 12. Ví dụ wapi:

```
│ Tệp  Request  Xem                         ⏱ Lịch sử   [● dev ⌄] │  toolbar   ← 12 →│
│ users › Lấy user                                     [💾 Lưu] │  đầu pane  ← 12 →│
│ [GET ⌄ │ {{host}}/users/42                    ] [>_] [➤ Gửi] │  hàng URL  ← 12 →│
│ dòng trạng thái …                      → http://127.0.0.1/… │  status    ← 12 →│
```

**Mép trái chung.** Trong một cột, chữ và control đầu hàng bắt đầu trên cùng một đường: menu "Tệp" thẳng với ô tìm của thanh bên (8); tiêu đề pane, ô URL, dải tab, bảng thẳng với nhau (12).

**Ô co giãn lấy phần còn lại.** Trong hàng có ô co giãn (ô URL, ô tìm, tên request), ô đó rộng đúng *phần còn lại* sau khi trừ các nút và khoảng giữa chúng. Không giữ chỗ bằng số cố định (`available_width() − 160`): khi chữ trên nút đổi (dịch, "Gửi" → "Huỷ") nút sẽ không còn chạm lề.

## 4. Khoảng giữa các phần tử

| Quan hệ | Khoảng |
|---|---|
| Hai nút icon liền nhau (toolbar, title bar) | 2 |
| Icon → chữ trong nút, hàng, tab | 8 |
| Hai nút có chữ cạnh nhau; ô nhập → nút của nó (ô URL → `>_` → Gửi) | 8 |
| Hai nhóm nút trong toolbar | 12, hoặc vạch dọc 1 × 16 với 6 mỗi bên |
| Các mục thanh trạng thái | 12, nhóm ngăn bằng vạch |
| Nhãn đặt trên → ô nhập | 4 |
| Nhãn bên trái → ô nhập | 8 (cột nhãn 92–120, chữ nhãn căn phải) |
| Hai hàng của một form; hai ô nhập xếp dọc | 8 |
| Hai nhóm của một form | 24 |
| Đầu pane (tiêu đề + nút) → hàng nhập | 8 |
| Hàng nhập → dải tab | 8 |
| Dải tab → nội dung tab | 8 |
| Hai phần (section) trong pane | 16 |
| Nội dung hộp thoại → hàng nút | 16 |
| Các nút trong chân hộp thoại | 8 |
| Hàng trong danh sách, cây, bảng, menu | 0 (menu: 1) — hàng đã có chiều cao riêng |
| Tiêu đề nhóm trong danh sách → hàng đầu | 0; nhóm → nhóm 8 |
| Mép trên → trang trống / trang bắt đầu | 40–48 (pane nhỏ 32) |

Chiều dọc của một hàng: mọi control trong hàng cao **30** (bản gọn 24) và căn giữa theo trục ngang của hàng, nên nút, ô nhập, hộp chọn đứng cùng mép trên và mép dưới.

## 5. Làm đúng trong egui

- Hàng có phần dồn phải: vẽ **phần bên phải trước** trong `Layout::right_to_left`, rồi phần còn lại; hoặc tính trước bề rộng phần phải (vd. `widgets::tool_button_width`) nếu cần giữ thứ tự Tab trái → phải.
- `egui::MenuBar` chiếm **hết** bề rộng còn lại của hàng và cộng thêm `item_spacing.x`: đặt nó *sau* phần bên phải (trong `left_to_right` lồng trong `right_to_left`), nếu không phần bên phải lố ra 6 px.
- Lề lấy từ `w11ui::tokens` (`INSET_PANE`, `INSET_SIDEBAR`, `INSET_STATUS`, `margin_bar()`…), không viết số trần.
- Kiểm bằng ảnh chụp: đo khoảng từ mép phải của nút cuối mỗi hàng tới viền; mọi hàng phải ra cùng một số.

## 6. Ngoại lệ đã biết

- wgit giữ bố cục OpenGit (command bar, thanh trạng thái 30) nhưng vẫn dùng lề và mép chung ở trên.
- Nút cửa sổ Breeze nằm trong ô 22 cách viền 6 — đó là phần của KDE, không căn theo cột.
