# Live tile

Start screen của wdock (chế độ `metro`) là lưới tile chia nhóm. Kiểu **Fluent**, không phải Metro phẳng:
tile là một tấm glass bo góc như menu Start của Windows 11, không phải ô màu đặc. Mã: `w11ui::tile`.

## Ai làm gì

| | Việc |
|---|---|
| App | Ghi nội dung tile (`tile::publish`): chữ, số, đường dẫn ảnh, chọn mẫu. Không vẽ gì. |
| Lệnh `--tile` của app | Như trên nhưng không mở cửa sổ: lấy dữ liệu, ghi, thoát (vài giây). Dock chạy theo `X-W11-Tile-Interval`. |
| Dock | Vẽ theo mẫu, lật frame, hiện badge, bỏ nội dung hết hạn, chạy lệnh cập nhật. |

App chưa ghi tile nào vẫn có **tile tĩnh**: icon và tên. App không cần biết dock có Start screen hay không.
Nếu app đã mở file (có trong `recently-used.xbel`), dock tự làm tile **Gần đây**: frame icon, rồi frame `list`
với tối đa 4 file mới nhất app đó mở (từ cỡ medium). Tile app tự ghi luôn thay tile Gần đây.

## File

`$XDG_CACHE_HOME/w11ui/tiles/<desktop-id>.json` (không có `.desktop`). Ghi file tạm rồi đổi tên, nên dock không đọc phải file ghi dở.
Tối đa 256 KiB, 8 frame, 6 dòng mỗi frame. Trường lạ và mẫu lạ bị bỏ qua: app mới hơn dock không làm hỏng tile.

```json
{
  "frames": [
    { "template": "big-text", "title": "Hà Nội", "big": "24°", "lines": ["Mây rải rác", "H 27° L 19°"] },
    { "template": "text", "sizes": ["wide", "large"], "title": "Ngày mai", "lines": ["Mưa nhỏ, 22° / 18°"] }
  ],
  "badge": 3,
  "accent": "#2d7d9a",
  "expires": 1798772400
}
```

| Trường | Nghĩa |
|---|---|
| `frames[].template` | `icon` · `text` (mặc định) · `big-text` · `image` · `peek` · `list` |
| `frames[].sizes` | Chỉ hiện ở các cỡ này; bỏ trống là mọi cỡ |
| `frames[].image` | Đường dẫn **tuyệt đối** tới file ảnh; dock không tải từ mạng (app tải về cache của nó) |
| `badge` | Số ở góc trên phải; 0 hoặc thiếu là không hiện |
| `accent` | `#rrggbb`, pha vào nền glass |
| `expires` | Giây Unix; quá hạn thì quay về tile tĩnh (thời tiết cũ còn tệ hơn không có) |

Cập nhật khi app không chạy, trong `[Desktop Entry]`:

```
X-W11-Tile=wweather --tile
X-W11-Tile-Interval=1800
```

Chu kỳ bị kẹp trong 5 phút – 24 giờ, mặc định 30 phút. Dock chỉ chạy lệnh của tile **đang ghim và đang bật live**
(và chỉ khi Start đang ở kiểu toàn màn hình), với `nice -n 10`, không có stdin/stdout, và ngắt cả nhóm tiến trình
nếu chạy quá 20 giây. Lần chạy kế tiếp tính từ lúc file tile được ghi lần cuối, nên dock khởi động lại không chạy lại
mọi lệnh; chưa có file thì chạy ngay (mỗi app cách nhau 2 giây). Mã trường (`%f`, `%u`…) bị bỏ. Dock con trên
màn hình khác chỉ đọc tile, không chạy lệnh.

## Lưới

| Cỡ | Ô | px |
|---|---|---|
| small | 1 × 1 | 48 × 48 |
| medium | 2 × 2 | 104 × 104 |
| wide | 4 × 2 | 216 × 104 |
| large | 4 × 4 | 216 × 216 |

Ô 48, khe `space-8`: cỡ lớn bằng đúng các ô nhỏ cộng khe, nên tile nào cũng thẳng hàng với nhau. Một nhóm rộng 6 ô medium (3 cột medium = 328 px).
Giữa hai nhóm `space-32`. Tên nhóm 14 semibold, `text-secondary`, cách tile `space-8`; bấm vào tên để đổi tên.

## Một tile

- Bo `radius-lg` (8). Nền: `fill-control` (lớp trong mờ) trên nền phủ của Start screen (gần đặc; trong hơn khi bật blur). Start screen nằm trên ảnh thì tile là **kính**: phần ảnh nền nằm sau tile, đã làm mờ (bản 320 px, sigma 5 ≈ 30 điểm trên màn 1920) và qua cùng lớp phủ với ảnh nền; kiểu Acrylic của dock thì thêm lớp màu theme (alpha 90) và lớp control trong mờ (trắng alpha 10 → 40 khi rê chuột; sáng: 70 → 170) thay `fill-control` đặc; kiểu Glass thì lớp kính lỏng (`glass::shape`, ánh loang, viền sáng, vầng sáng theo con trỏ), không viền hairline; tối: lớp phủ trên ảnh mờ nhẹ hơn (đen alpha 95) và tint 0.32, để kính sáng hơn nền sau nó một chút (hai lớp tối chồng nhau làm tile tối quá); sáng: tint 0.45. Bản mờ chưa làm xong: nền màu đục hơn. Có `accent` thì pha thêm accent ở alpha 20 % (tối) / 14 % (sáng). Viền 1 px `stroke-hairline`.
- Rê chuột: nền lên `fill-control-hover`, viền `stroke-control-hover`. Nhấn: thu về 97 % quanh tâm. Không có hiệu ứng nghiêng 3D.
- **ĐỀ XUẤT** Focus bàn phím: vòng focus chuẩn, mũi tên đi giữa các tile theo lưới, Enter mở. (Hiện có: gõ là tìm, Enter mở kết quả đầu, Esc lùi từng bước: bỏ đổi tên → xoá chữ tìm → về trang tile → đóng.)
- Tên app ở góc dưới trái, 12 regular, lề `space-8`, trên cỡ medium trở lên; small chỉ có icon. Tên một dòng, cắt bằng `…`.
- **Tile small không có frame live**: chỉ icon, và badge nếu có.
- Badge: viên tròn cao 16, nền accent của tile (không có thì accent hệ thống), chữ `text-on-accent` 11 semibold, cách góc trên phải `space-4`; trên 99 thì `99+`. Dòng chữ đầu của frame chừa chỗ cho badge.
- Chữ trong frame: `title` 14 semibold, `lines` 12 regular `text-secondary` (`list`: `text-primary`, cách nhau `space-4`), `big` 40 regular (`big-text`; chưa có font light). Mọi chữ một dòng, cắt bằng `…`; dòng không vừa chiều cao thì bỏ. Chữ trên ảnh (`image`, `peek`) đặt trên dải tối dần ở đáy để luôn đọc được (≥ 4.5:1).
- Frame chữ (`text`, `big-text`, `list`, nửa sau của `peek`) có tên app (`text-secondary`) ở góc dưới trái và icon app 16 ở góc dưới phải, để vẫn nhận ra tile của app nào. `big-text` cỡ wide: số to bên trái, chữ bên phải; cỡ khác: chữ dưới số.
- `image`: `title` (không có thì tên app) trắng trên dải tối. Ảnh không đọc được thì vẽ như frame chữ.
- Ảnh phủ kín (cắt, không méo), bo cùng góc với tile.

## Nền của Start screen

Cài đặt dock → Start → Nền: **Màu** (mặc định: lớp phủ gần đặc, trong hơn khi bật blur) · **Hình nền** (hình nền desktop
đang dùng: Plasma `plasma-org.kde.plasma.desktop-appletsrc`, màn hình đầu trước; GNOME `gsettings`; gói hình nền thì
lấy ảnh lớn nhất, `images_dark` khi tối) · **Ảnh** (tự chọn qua hộp thoại Mở).

- Ảnh phủ kín màn hình (cắt, không méo), dưới một lớp phủ: đen alpha 140 (tối) / trắng alpha 150 (sáng), để chữ
  `text-primary` / `text-secondary` đọc được. Không blur ảnh.
- Tìm lại ảnh mỗi lần mở Start (hình nền có thể vừa đổi, vd. WSlides). Ảnh chưa nạp xong hoặc không đọc được: nền màu.

## Trang Ứng dụng

Như Windows 8.1: "Mọi ứng dụng ↓" ở góc dưới trái mở trang **Ứng dụng**, trượt lên từ dưới 48 điểm và hiện dần trong 250 ms (về: trượt xuống);
"Start ↑" ở cùng chỗ để về. Tiêu đề lớn đổi thành "Ứng dụng".

- Nhóm "Mới cài đặt" (nếu có), rồi `#`, rồi A–Z (chữ đầu của tên đã bỏ dấu). Chữ đầu nhóm 20 semibold.
- Mỗi nhóm là các **cột** mục xếp từ trên xuống, đủ hàng theo chiều cao màn hình; các nhóm xếp ngang và cuộn ngang
  như trang tile (bánh xe dọc cũng cuộn ngang, thanh cuộn mảnh ở đáy).
- Một mục 232 × 48: icon 32 trên khung như dock (trên ảnh nền: khung kính 40 như tile), tên 14 (tối đa 2 dòng) bên phải.
  Rê chuột: `subtle-hover`, bo `radius-md`. Trên ảnh nền mọi nền rê chuột (tile kính lỏng, mục app, chữ đầu nhóm, ô chữ cái)
  sáng hơn: trắng alpha 40 (tối) / 130 (sáng), nhấn 26 / 90; kính lỏng tối không thêm tint khi rê chuột. App mới cài: chấm accent ở góc icon (trừ trong nhóm "Mới cài đặt"). Chuột phải: Mở, ghim / bỏ ghim Start, dock.
- **Thu nhỏ**: bấm chữ đầu một nhóm → lưới `#`, A–Z (ô 88, tối đa 7 cột) giữa màn hình; chữ có app bấm được (nhảy tới
  nhóm đó), chữ không có app `text-disabled`. Bấm ra ngoài lưới hoặc Esc: về danh sách.
- Gõ là tìm, như trang tile.
- Trên ảnh nền, "Mọi ứng dụng ↓" / "Start ↑" là một viên kính như tile (luôn hiện, sáng lên khi rê chuột), không phải chữ trơn: chữ trơn chìm vào ảnh.

## Lật frame

Chuyển động duy nhất của Start screen, là **nội dung đổi** chứ không phải trang trí (ngoại lệ của nguyên tắc 5):

- Mỗi frame đứng 6 giây; frame mới trượt lên từ đáy trong 350 ms (ease-out), frame cũ trượt ra phía trên.
- Các tile lệch pha nhau (theo vị trí trên lưới) để không bao giờ lật cùng lúc.
- Tile đang rê chuột hoặc đang focus thì đứng yên.
- Hệ thống tắt hiệu ứng (`AnimationDurationFactor=0` trong `kdeglobals`) thì đổi frame ngay, không trượt.
- Chỉ một frame: không lật. Frame `icon` đứng chung vòng như frame khác, để người dùng vẫn nhận ra tile là của app nào.

## Chuột phải

Mở · Đổi cỡ → small / medium / wide / large · Tắt live tile (hoặc Bật; chỉ hiện khi tile có nội dung live hoặc đang tắt) · Bỏ ghim khỏi Start.
**ĐỀ XUẤT** Mở vị trí file (nếu frame trỏ tới file).
Tắt live tile chỉ dừng hiện nội dung và dừng chạy lệnh cập nhật; file tile vẫn còn để bật lại là có ngay.
