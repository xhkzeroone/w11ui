# Icon

Ba loại icon, mỗi loại một luật:

| Loại | Vẽ bằng | Ở đâu |
|---|---|---|
| **Icon nét** (line) | `icons::paint` — tự vẽ, một màu | toolbar, menu, nút, tab, sidebar |
| **Icon hai màu** | `icons::paint_color` — nét chính + phần nhấn xanh/vàng nâu | toolbar và menu chuột phải khi bật |
| **Icon tệp / địa điểm** | icon theme hệ thống (`icons::file`, `place`, `folder`), tự vẽ làm dự phòng | danh sách tệp, sidebar Explorer, tab tài liệu |

## Lưới

- Icon vẽ trong **ô vuông chuẩn hoá [0, 1]²** (`struct M`: `m.p(x, y)`, `m.r(…)`, `m.s(v)`), nên cùng một hình chạy ở mọi cỡ.
- **Vùng sống 0.08–0.92** (≈ 1.3 px mỗi bên ở 16 px). Hình tròn/vuông "đầy" dùng hết 0.06–0.94; hình mảnh (chevron, ×) co vào 0.15–0.85 cho cân thị giác.
- Tâm ở **(0.5, 0.5)**. Nét ngang/dọc chính đặt ở toạ độ mà `0.5 × cỡ` rơi vào giữa pixel khi nét lẻ.
- Nhóm hình tối đa **3 khối**; chi tiết nhỏ hơn 0.12 cạnh thì bỏ.

## Nét

- Độ dày: **`(cỡ / 12)` kẹp trong [1.2, 2.2]** → 14 px: 1.2 · 16: 1.33 · 18: 1.5 · 24: 2.0 · 32+: 2.2. Không tự đặt số khác (wapi `paint_send` 1.4, `paint_save` 1.3 → theo công thức).
- Ngoại lệ có chủ ý: ký hiệu nút cửa sổ 1.0 (Windows), 1.15 × k (Breeze); dòng chữ trong icon tài liệu × 0.8.
- **Đầu nét và góc**: egui chỉ có đầu bằng (butt) và góc nhọn (miter). Vì vậy: đoạn thẳng ≥ 2 × nét; tránh góc nhọn < 60° (miter đâm ra); bo góc hình chữ nhật bằng `m.s(0.06–0.10)`; vòng cung vẽ bằng `arc(…)` 24 đoạn.
- Không tô đặc hình lớn bằng màu chữ; chỉ chấm nhỏ (bán kính ≤ 0.08) và nút đầu kẹp giấy được tô.

## Hai màu (như Windows 11)

- Nét chính màu **chữ** của control (`text-primary`, hoặc màu do caller truyền).
- **Một** vùng nhấn: màu `icon-tone-blue` (`#0067c0` / `#4cc2ff`, cố định, không theo accent của app), hoặc `icon-tone-amber` `#e0a33a` cho thứ bằng giấy/bìa (Dán, Thư mục mới).
- Vùng nhấn là **thứ được tác động / thứ mới**: tờ phía trước của Sao chép, hai vòng kéo của Cắt, dấu + của Mới, nắp thùng rác, mũi tên của Sắp xếp giảm.
- Hình kín của vùng nhấn có **nền tô** = màu nhấn × 0.16 (sáng) / × 0.22 (tối), rồi viền màu nhấn.
- Icon **bị tắt** luôn vẽ một màu `text-disabled` bằng `paint`, không hai màu.
- Icon chưa có bản hai màu thì `paint_color` rơi về `paint` — không sao, không bắt buộc mọi icon có hai màu.

## Cỡ quang học

| Cỡ | Token | Dùng |
|---|---|---|
| 10 | `size-icon-xs` | chevron, × trong nút nhỏ, ký hiệu nút cửa sổ |
| 14 | `size-icon-sm` | kính lúp trong ô tìm, + của tab mới, đinh ghim |
| **16** | `size-icon-md` | **mặc định**: toolbar, menu, tab, nút, hàng icon menu chuột phải |
| 18 | `size-icon-nav` | hàng sidebar điều hướng |
| 24 | `size-icon-lg` | hàng hai dòng, tile nhỏ |
| 32 | `size-icon-xl` | hộp thoại câu hỏi/lỗi, trang trống trong pane |
| 48 / 96 | — | icon tệp ở chế độ xem lưới (vừa / lớn) |
| 72 | `size-icon-hero` | logo app trên trang bắt đầu, hộp Giới thiệu |

Cỡ nằm ngoài bảng (13, 17, 20, 22, 36) → làm tròn về bảng (xem *Khác biệt cần sửa*). Icon luôn nằm trong ô vuông chẵn pixel, căn giữa theo control.

## Màu icon

- Icon trong control: màu chữ của control đó (`text-primary`; trên accent là `text-on-accent`; khi chọn `text-strong` hoặc `accent` cho toggle).
- Icon phụ (chevron, kính lúp, đinh ghim, × trong hàng): `text-secondary`.
- Icon địa điểm có màu riêng như Windows 11 (`icons::accent_of`): Home `#e8a33d`, Desktop `#3a8dde`, Documents `#5b8fd6`, Downloads `#2ea06b`, Pictures `#3b9cd9`, Music `#e06c4c`, Videos `#8b5cd6`, PC/ổ đĩa `#6e869c`, Thùng rác `#8a8a8a`.
- Icon loại tệp tự vẽ: trang giấy gấp góc + nhãn đuôi (≥ 30 px) hoặc dải màu (nhỏ hơn); màu theo `icons::kind_color`.

## Vẽ một icon mới cho khớp

1. Thêm biến thể vào `enum Icon` (tên là **thứ**, không phải hành động cụ thể của một app: `Send`, `Save`, `Clock` thay cho `paint_send` riêng của wapi).
2. Phác trên lưới 16 × 16: hình chính trong 0.08–0.92, tối đa 3 khối, nét theo công thức.
3. Viết nhánh trong `icons::paint` bằng `line`, `poly`, `rect_stroke`, `circle_stroke`, `arc` với toạ độ chuẩn hoá — không dùng px tuyệt đối.
4. Nếu Windows 11 vẽ nó hai màu, thêm nhánh trong `paint_color` (một vùng nhấn, có nền tô).
5. Nếu freedesktop có tên tương ứng, thêm vào `theme_names` (chỉ cho icon địa điểm/tệp).
6. Kiểm ở **14, 16, 18, 24** px, theme sáng và tối, trạng thái tắt; đặt cạnh Copy/Paste/Delete xem độ đậm có ngang không.

## Icon app

Icon của chính app (launcher, taskbar) có luật riêng: xem mục **Icon app**.
