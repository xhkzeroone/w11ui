# FindBox

Tìm trong nội dung của tab (văn bản, cây, bảng…) như Notepad của Windows 11: một **hộp nổi** ở góc trên bên phải vùng nội dung, **không** phải một thanh chạy ngang hết cửa sổ. Code: `w11ui::findbox::FindBox`.

```
┌──────────────────────────────────────────────────────┐
│ [›] [ Tìm…              3/12 ] Key Giá trị .* Aa  ↑ ↓ × │
│      [ Thay bằng…          ] [Thay] [Thay tất cả]    │  ← chỉ khi app có thay thế và › đang mở
│  Không thấy                                          │  ← dòng báo, chỉ khi có
└──────────────────────────────────────────────────────┘
```

- Khung flyout (`Frame::popup`, lề `INSET_FLYOUT` 6, bo `radius-lg` 8, bóng), rộng 380 + lề, nằm cách mép phải vùng nội dung 12 và mép trên 8. Vùng hẹp thì hộp hẹp lại (tối thiểu 200).
- Một hàng: nút › mở hàng thay thế (chỉ khi app có thay thế), ô tìm cao 30 chiếm phần còn lại, các nút bật/tắt tuỳ chọn, rồi ↑ ↓ × là nút icon 32 cách nhau 2. Ô tìm cách nhóm tuỳ chọn 8, nhóm tuỳ chọn cách ↑ 8.
- Số kết quả ("3/12", "Đang tìm…") là chữ nhỏ `text_secondary` ở **cuối ô tìm**, không phải một nhãn riêng.
- Tuỳ chọn (tìm trong key / giá trị, regex `.*`, hoa thường `Aa`…) là **nút bật/tắt hiện ngay trên hộp**, sau ô tìm (`FindBox::toggle`, chip cao 24, chữ nhỏ, đang bật = `subtle_selected`, không viền màu). Không giấu vào menu. Menu ⋯ (`FindBox::menu`) chỉ dùng khi app có quá nhiều tuỳ chọn không đủ chỗ.
- "Không thấy" và mẫu sai: một dòng chữ nhỏ màu `danger` dưới hộp. Kết quả thay thế ("Đã thay 12 chỗ"): cùng chỗ, màu `text_secondary`.
- Phím: Ctrl+F mở hộp và đưa focus vào ô; Enter / F3 tìm tiếp, Shift+Enter / Shift+F3 tìm lùi; Esc hoặc × đóng và trả focus về nội dung. Ctrl+H mở hộp với hàng thay thế (app có thay thế).
- Hộp thuộc về tab (xem nguyên tắc 7): đổi tab rồi quay lại thì hộp vẫn mở với chữ cũ; không tự đóng khi bấm vào nội dung.
- Hộp nằm **dưới** InfoBar của nội dung (lỗi, tệp đổi trên đĩa) để không che nút của thanh đó.

Khác với [SearchBox](../SearchBox/README.md): SearchBox là ô **lọc** danh sách nằm trên toolbar (file, dự án, request); FindBox **tìm và nhảy** tới từng chỗ trong tài liệu đang mở.
