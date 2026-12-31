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

Chu kỳ bị kẹp trong 5 phút – 24 giờ, mặc định 30 phút. Dock chỉ chạy lệnh của tile **đang ghim và đang bật live**, với `nice`, và ngắt nếu chạy quá 20 giây.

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

- Bo `radius-lg` (8). Nền: `fill-control` (lớp trong mờ) trên nền phủ của Start screen (gần đặc; trong hơn khi bật blur). Có `accent` thì pha thêm accent ở alpha 20 % (tối) / 14 % (sáng). Viền 1 px `stroke-hairline`.
- Rê chuột: nền lên `fill-control-hover`, viền `stroke-control-hover`. Nhấn: thu về 97 % quanh tâm. Không có hiệu ứng nghiêng 3D.
- **ĐỀ XUẤT** Focus bàn phím: vòng focus chuẩn, mũi tên đi giữa các tile theo lưới, Enter mở. (Hiện có: gõ là tìm, Enter mở kết quả đầu, Esc lùi từng bước: bỏ đổi tên → xoá chữ tìm → về trang tile → đóng.)
- Tên app ở góc dưới trái, 12 regular, lề `space-8`, trên cỡ medium trở lên; small chỉ có icon. Tên một dòng, cắt bằng `…`.
- Badge: viên tròn cao 16, nền accent, chữ `text-on-accent` 11 semibold, cách góc trên phải `space-4`.
- Chữ trong frame: `title` 14 semibold, `lines` 12 regular `text-secondary`, `big` 40 light (`big-text`). Mọi chữ một dòng, cắt bằng `…`; chữ trên ảnh (`image`, `peek`) đặt trên dải tối dần ở đáy để luôn đọc được (≥ 4.5:1).
- Ảnh phủ kín (cắt, không méo), bo cùng góc với tile.

## Lật frame

Chuyển động duy nhất của Start screen, là **nội dung đổi** chứ không phải trang trí (ngoại lệ của nguyên tắc 5):

- Mỗi frame đứng 6 giây; frame mới trượt lên từ đáy trong 350 ms (ease-out), frame cũ trượt ra phía trên.
- Các tile lệch pha nhau (theo vị trí trên lưới) để không bao giờ lật cùng lúc.
- Tile đang rê chuột hoặc đang focus thì đứng yên.
- Hệ thống tắt hiệu ứng (`AnimationDurationFactor=0` trong `kdeglobals`) thì đổi frame ngay, không trượt.
- Chỉ một frame: không lật. Frame `icon` đứng chung vòng như frame khác, để người dùng vẫn nhận ra tile là của app nào.

## Chuột phải

Mở · Đổi cỡ → small / medium / wide / large · Tắt live tile (hoặc Bật) · Bỏ ghim khỏi Start · Mở vị trí file (nếu frame trỏ tới file).
Tắt live tile chỉ dừng hiện nội dung và dừng chạy lệnh cập nhật; file tile vẫn còn để bật lại là có ngay.
