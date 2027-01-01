# Icon app

Icon trên launcher, taskbar, Alt+Tab, hộp Giới thiệu. Hiện mỗi app vẽ một kiểu: hình thư mục, tờ giấy, màn hình, ô vuông lẫn nhau; chuyển màu chéo ở app này, dọc ở app kia; bốn app chung một màu cam. Luật dưới đây (đã duyệt 28/12/2026) làm chúng thành **một bộ**: mọi app dùng chung một tấm kính vuông, chỉ khác nhau ở biểu tượng và sắc màu của nó. Bản vẽ lại nằm trong nhóm asset **App icons (đề xuất)**, đặt cạnh bản hiện tại (**App icons (hiện tại)**).

## 1. Một khung chung: tấm kính vuông

Khung vẽ **256 × 256**. Mọi app dùng **đúng một** tấm, không app nào có hình bao riêng.

| Phần | Số đo |
|---|---|
| Tấm | hình vuông **24, 24, 208 × 208**, bo **40** |
| Ô biểu tượng | **64–192** (128 × 128) ở giữa; biểu tượng không ra khỏi ô này |
| Viền ngoài | 1.5, đen 14% (tách tấm khỏi nền sáng) |
| Viền sáng trong | 2, trắng 95% ở trên → 35% ở dưới (mép kính bắt sáng) |
| Bóng | một bóng duy nhất `dy 4, σ 6, đen 22%` |

## 2. Kính mờ (frosted)

Phần tấm còn trống quanh biểu tượng là **kính mờ**, giống nhau ở mọi app:

1. Nền trắng.
2. **Quầng màu** của app nằm *sau* lớp kính: tròn bán kính 96, tâm (168, 180) — lệch xuống dưới‑phải, cùng chỗ ở mọi app — màu `oklch(0.80, C, sắc app)`, phủ 85%, nhoè `σ 30`, cắt theo tấm.
3. **Lớp kính** đè lên: trắng 78% ở trên → `#f3f5f9` 35% ở dưới.
4. **Hạt** rất mịn (fractal noise) 5% để mặt kính không bóng nhựa.

Kết quả: góc trên‑trái gần trắng, góc dưới‑phải ửng màu app. Không vẽ gì khác lên kính.

## 3. Màu: một dải độ sáng, chỉ đổi sắc

Biểu tượng tô **chuyển màu dọc** (trên sáng, dưới tối) theo một công thức chung trong OKLCH; mỗi app chỉ chọn **sắc (hue)**:

- trên `L 0.70`, dưới `L 0.53`, độ bão hoà `C 0.16` (cắt vào sRGB), chuyển màu trong ô 64–192;
- **luật mắt cho vàng**: sắc 60–120 cộng `L +0.07` (vàng và vàng chanh ở cùng L trông thành nâu, ô liu).

| App | Sắc | Biểu tượng trên → dưới | Quầng |
|---|---|---|---|
| WGit | 36 đỏ cam | `#e26847` → `#ab3511` | `#ffa289` |
| fexplorer | 78 hổ phách | `#eba503` → `#a97500` | `#f5af20` |
| WAPI | 150 xanh lục | `#33ac5a` → `#007835` | `#66da85` |
| WNotepad | 190 xanh ngọc | `#00a8a2` → `#00736e` | `#00d9d1` |
| WPhotos | 245 xanh dương | `#1899ec` → `#0068a5` | `#80c5ff` |
| WMarkdown | 300 tím | `#a278e4` → `#7347af` | `#c9acff` |
| WTerminal | 260 than chì (C 0.04) | `#8493ab` → `#56647a` | `#b3bfd2` |
| WWeather | 115 vàng chanh | `#b2bf2f` → `#7e8900` | `#bbc93c` |

Mã màu chính xác do `gen.py` tính; bảng để đối chiếu. App mới: chọn sắc cách các sắc trên ≥ 35° (còn hồng 350, để dành cho WCalendar).

## 4. Biểu tượng

- **Một** hình nói app làm gì: thư mục, nhánh git, `< → >`, trang có góc gấp, M↓, núi + mặt trời, `>_`, mây trước mặt trời.
- Nét **18** ở 256, **đầu tròn, góc tròn**; nút tròn bán kính 17; hình đặc bo 14.
- **Hai tông** như icon giao diện: phần chính 100%, phần phụ (mặt sau thư mục, dòng chữ, mặt trời, mũi tên, con trỏ) **45%** cùng màu.
- Chi tiết nhỏ nhất 12 ở 256. Không chữ (trừ ký hiệu M↓, `>_`), không bóng, không vật thứ hai đè lên.

## 5. Bản nhỏ 16 px

Mỗi app có thêm **`<app>-16.svg`** vẽ trên lưới 16:

- Tấm 1.5–14.5 bo 3, viền đen 20%, nền trắng → ánh màu app rất nhạt (`oklch 0.94`); **bỏ** quầng, hạt, bóng.
- Biểu tượng một màu phẳng (`L 0.58` của sắc app), nét **1.5 px** trên lưới nửa pixel, ô biểu tượng 4–12.
- Bản 256 dùng được từ **24 px** trở lên.

## 6. Tệp và cài đặt

- Tệp SVG giao cho app **không có filter, clipPath, mask, pattern** (KDE dùng QtSvg, không hỗ trợ): quầng màu là radialGradient tô thẳng lên tấm, bóng đổ là vài lớp chữ nhật mờ. `app-icons/qtsafe.py` đổi bản từ `gen.py` sang dạng này; bản có filter giữ ở `app-icons/with-filters/`.
- `assets/<app-id>.svg` (256) và `assets/<app-id>-16.svg`. Tên tệp = app id (`w11notepad`, `wgit`…) để khớp `Icon=` trong `.desktop`.
- `install.sh` chép bản 256 vào `hicolor/scalable/apps/`, bản 16 vào `hicolor/16x16/apps/`, rồi `gtk-update-icon-cache`.
- Icon kiểu tệp (MIME, vd. `w11notepad-text.svg`): trang giấy trắng, góc dưới‑phải gắn icon 16 của app phóng lên 96.
- Trang bắt đầu và hộp Giới thiệu vẽ icon app ở **72** (`size-icon-hero`).

## 7. Kiểm tra trước khi nhận một icon mới

- Đặt cạnh 6 icon còn lại ở 32 và 48 px, nền sáng và nền tối: cùng tấm, cùng độ đậm, không icon nào nặng hơn hẳn.
- Che biểu tượng: chỉ còn quầng màu vẫn đoán được app nào.
- Thu về 16 px (bản `-16`): biểu tượng còn đọc được.

## Bản đề xuất (chưa đưa vào repo nào)

Bảy icon ở `design-system/app-icons/` trong thư mục ghi chú, sinh bằng `gen.py` (mọi số đo ở một chỗ), kèm ảnh so sánh `compare-light.png` / `compare-dark.png` (hàng 1: hiện tại; hàng 2: đề xuất 128 px; hàng 3: đề xuất 32 px rồi 16 px). Bản trước (mỗi app một khung, nền đặc màu) ở `app-icons/v1-superseded/`, không dùng nữa.
