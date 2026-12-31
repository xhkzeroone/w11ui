# Mở app và mở file

Một luật cho mọi nơi mở app hay file: dock, menu Start, fexplorer, "Open with", link trong app, D-Bus, dòng lệnh. Người dùng chỉ cần nhớ: **có cửa sổ rồi thì cửa sổ đó lên trước, không mở thêm; muốn cửa sổ mới thì phải nói rõ.**

## Hành vi

### Mở app (không kèm file)

| Từ | App chưa có cửa sổ | App đã có cửa sổ |
|---|---|---|
| Dock: bấm icon | Mở cửa sổ mới | 1 cửa sổ: đưa lên; nó đang được chọn thì thu nhỏ. Nhiều cửa sổ: đưa cửa sổ dùng gần nhất lên, bấm tiếp thì sang cửa sổ kế |
| Menu Start: lưới app, kết quả tìm, mục gần đây, chuột phải → Mở | Mở cửa sổ mới | Đưa cửa sổ dùng gần nhất lên |
| Dock: chuột giữa · chuột phải → Cửa sổ mới · `--new-window` | Mở cửa sổ mới | Mở cửa sổ mới |

"Đưa lên" luôn gồm cả bung ra nếu cửa sổ đang thu nhỏ, và nhận focus bàn phím.

### Mở file

Từ fexplorer (double-click, Enter, Open with), mục file trong menu Start, link trong app, `FileManager1.ShowItems`:

| App mở file đó | Kết quả |
|---|---|
| Chưa có cửa sổ | Mở cửa sổ mới có file |
| File đã mở ở một cửa sổ (bất kỳ cửa sổ nào) | Không mở tab thứ hai: cửa sổ đang giữ file lên trước và chuyển tới tab đó |
| Đã có cửa sổ, file chưa mở ở đâu | File thành **tab mới ở cửa sổ dùng gần nhất**, cửa sổ đó lên trước (cả khi đang thu nhỏ) |
| Không đưa được cửa sổ lên (Wayland, không có activation token: chạy lệnh từ terminal, app ngoài không đưa token) | Mở **cửa sổ mới**. Chạy từ terminal ra cửa sổ mới là đúng: không bao giờ thêm tab vào một cửa sổ nằm im phía sau |

Không có trường hợp nào tab mở ra mà cửa sổ không lên.

## Vì sao cần token

KWin chặn cửa sổ tự giành focus. Chỉ cửa sổ cầm **activation token** (`xdg_activation_v1`) mới được đưa lên. KWin cấp token cho app người dùng vừa bấm hay gõ vào (kèm serial của lần nhấn đó). Token đi theo chuỗi:

1. App mở (fexplorer, dock, menu Start) xin token rồi đặt vào `XDG_ACTIVATION_TOKEN` của tiến trình nó chạy.
2. Tiến trình đó thấy cửa sổ đang mở: gửi file **kèm token** qua socket (`w11ui::instance::forward`) rồi thoát.
3. Cửa sổ nhận dùng token để tự đưa lên, ngay trên luồng nghe socket. Không đợi khung hình, vì cửa sổ thu nhỏ không được vẽ lại.

Token chỉ dùng được một lần. Token app thừa hưởng lúc nó được mở là token cũ, không được chuyển tiếp.

## Luật cho mã

- [ ] Mở file / thư mục / URL bằng app mặc định: `w11ui::xdg::open_detached`. **Không** gọi `xdg-open`, `kde-open`, crate `open` trực tiếp: trên Plasma chúng đi qua KIO và làm rơi token.
- [ ] Mở bằng một app đã chọn (Open with): `w11ui::xdg::launch`. Hàm này tự xin token, hoặc xoá token cũ khi không xin được.
- [ ] `main()`: có file thì `w11ui::instance::forward(APP_ID, &files)`, trả `true` thì thoát. Không có file thì mở cửa sổ mới (app nào muốn "chạy lại là đưa cửa sổ cũ lên", như wslides, gửi danh sách rỗng). Có token sẵn từ nơi khác (D-Bus `startup_id`) thì dùng `forward_with_token`.
- [ ] App có cửa sổ: `Instance::listen` khi khởi động. Mỗi khung hình gọi `set_focused` và `poll_raise(ctx, frame)` (không dùng `poll`). Không tự gửi `ViewportCommand::Focus`: trên Wayland lệnh đó không có token nên bị chặn.
- [ ] Mỗi khung hình gọi `Instance::set_open(đường dẫn các tab)`: lần chạy sau tìm trong danh sách này (`<pid>.open` cạnh socket) để gửi file cho cửa sổ đang giữ nó. Không cửa sổ nào giữ thì gửi cho cửa sổ dùng gần nhất.
- [ ] Nhận file thì mở tab ở cuối dải tab. File đã mở trong cửa sổ thì chuyển tới tab đó (so đường dẫn sau `canonicalize`).
- [ ] Dock / menu Start: mở app là `Action::Open` (có cửa sổ thì đưa lên); `Action::Launch` chỉ dùng cho yêu cầu cửa sổ mới rõ ràng. Mở file là `Action::OpenFile`: xin token rồi chạy thẳng app mặc định.

## Khác biệt cần sửa

- Chỉ so **tham số đầu tiên** với tab của các cửa sổ. Mở nhiều file một lúc thì cả nhóm đi tới cửa sổ giữ file đầu tiên.
- So đúng đường dẫn tab. wgit (tab là gốc repo) và wapi (tab là project) nhận một thư mục con hay một file request thì không khớp, nên đi tới cửa sổ dùng gần nhất. wapi chưa báo `set_open`.
