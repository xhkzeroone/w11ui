# SegmentedControl

Chọn một trong 2–4 chế độ xem (Soạn / Chia đôi / Xem): ô **34 × 30**, cách 2, chỉ icon (tooltip có tên).

- Ô đang chọn: nền `fill-subtle-selected` (như nút toggle đang bật), icon `text-strong`; không tô màu nhấn, không vạch dưới. Mọi trạng thái "đang bật / đang chọn" của nút trên toolbar dùng chung một nền này.
- Ô khác: Subtle, rê chuột `fill-subtle-hover`.
- Đổi bằng phím mũi tên khi đang focus; có phím tắt riêng cho từng chế độ.
- Không dùng cho lệnh (lệnh là IconButton), chỉ cho trạng thái loại trừ nhau.
