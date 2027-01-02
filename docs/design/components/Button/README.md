# Button

Nút có chữ cao 30, lề ngang 12, bo 6; ba kiểu: **Accent** (một việc chính mỗi vùng), **Standard** (việc phụ), **Subtle** (lệnh trên thanh công cụ).

- Accent: nền `accent`, chữ `text-on-accent` (đen khi accent sáng như `#4cc2ff`, trắng khi tối như `#005fb8`). Tối đa **một** nút accent trong một hộp thoại / một thanh.
- Standard: nền `fill-control`, viền 1 `stroke-divider`; rê chuột `fill-control-hover` + viền `stroke-control-hover`; nhấn `fill-control-pressed`.
- Subtle: không nền, không viền; rê `fill-subtle-hover`, nhấn `fill-subtle-pressed`, bật `fill-subtle-selected`.
- Tắt: nền `fill-disabled`, chữ `text-disabled`, không viền. Không ẩn nút chỉ vì tạm thời không dùng được.
- Focus bàn phím: vòng 2 px `focus-ring` cách mép 1 px (chỉ khi đi bằng Tab).
- Có icon: icon 16 bên trái, cách chữ 8; nút menu thêm chevron 10 bên phải, cách chữ 6 (`icons::text_button`). Bản gọn khi thiếu chỗ (`text_button_compact`): icon + chevron cách 4, lề 8 / 6, chữ thành tooltip.
- Trong hộp thoại: rộng tối thiểu 96, cách nhau 8, nút chính ở trái nút Huỷ.
- Chữ: động từ ngắn ("Lưu", "Mở thư mục"), không dấu chấm, không viết hoa toàn bộ.
