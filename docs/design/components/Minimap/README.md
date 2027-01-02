# Minimap

Bản thu nhỏ cả văn bản, kiểu VS Code, ở mép phải vùng văn bản, **giữa chữ và thanh cuộn** (`w11ui::minimap`).

- Rộng **110**, chừa **14** bên phải cho thanh cuộn nổi; vùng văn bản chừa tổng **132** (`RESERVE`) để chữ xuống dòng trước minimap.
- Mỗi dòng cao **2 px**, mỗi ký tự rộng **1 px** (tab tới bội của 4), tối đa 110 cột; khoảng trắng để trống. Ký tự theo màu tô cú pháp của app, nhân 0.7; không có màu thì màu chữ.
- Khối nền (kết quả tìm, đánh dấu, tô từ đang chọn) vẽ phía sau ký tự, đúng cột, cao cả dòng.
- Nền = nền vùng văn bản.
- **Khung phần đang xem**: phủ cả bề rộng; tối: trắng alpha 18 (rê / kéo 34); sáng: đen alpha 16 (30). Cao ít nhất 6.
- Văn bản cao hơn minimap: minimap cuộn theo, khung đi từ đỉnh tới đáy minimap đúng tỉ lệ vị trí cuộn.
- **Bấm** chỗ khác: đoạn đó ra giữa vùng xem, rồi kéo tiếp từ đó. **Kéo khung**: cuộn, khung giữ chỗ con trỏ đã nắm.
- Chỉ vẽ các dòng trên màn hình (app chỉ cần đưa các dòng đó): văn bản hàng triệu dòng cũng nhẹ như văn bản ngắn.
- Bật / tắt ở menu **View › Minimap**, mặc định **tắt**, lưu trong cài đặt của app.
