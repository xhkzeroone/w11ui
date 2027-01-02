# Khung cửa sổ

Cửa sổ chính tự vẽ khung (`with_decorations(false)`, `chrome::native_options`), tối thiểu **560 × 360**. Từ trên xuống:

```
┌──────────────────────────────────────────────────────────────┐ ─┐
│ [tab ▾][tab][+]           vùng kéo cửa sổ        ─  □  ✕     │  │ title bar 40   surface-title
├──────────────────────────────────────────────────────────────┤ ─┤
│ File  Edit  View   ⟨nút⟩ ⟨nút⟩ │ ⟨nút⟩        ⟨toggle⟩ ⟨⋯⟩     │  │ toolbar 36     surface-window
├──────────┬───────────────────────────────────────┬───────────┤ ─┤ vạch 1px stroke-divider
│ sidebar  │  nội dung                              │  pane     │  │
│ 240      │  (vùng field / danh sách / canvas)     │  300      │  │
│ lề 8     │                                        │  lề 12    │  │
├──────────┴───────────────────────────────────────┴───────────┤ ─┤
│ Dòng 1, Cột 1  │  UTF-8                               100%    │  │ thanh trạng thái 30  surface-title
└──────────────────────────────────────────────────────────────┘ ─┘
 viền 1px stroke-divider khi không phóng to; kéo cạnh 6 px để đổi kích thước
```

App **không tab** (trình phát, app một trang): title bar chỉ có tên (tên tệp dài thoải mái), toolbar có các nút tính năng, **không** dải menu:

```
┌──────────────────────────────────────────────────────────────┐ ─┐
│ tên-tệp-rất-dài.mkv - Media Player     vùng kéo       ─  □  ✕ │  │ title bar 40 (simple_title_bar)
├──────────────────────────────────────────────────────────────┤ ─┤
│ [Mở ▾]                    [Phụ đề ▾] [Tốc độ ▾] [📷] │ [⋯] [▯] │  │ toolbar 36 (chrome::toolbar), không menu
├──────────┬───────────────────────────────────────┬───────────┤ ─┤
│ sidebar  │  nội dung                              │  pane     │  │
└──────────┴───────────────────────────────────────┴───────────┘ ─┘
```

## Hai kiểu khung: có tab và không tab

Mỗi app chọn **một** kiểu, theo việc nó làm, và giữ nguyên cho mọi cửa sổ của nó. Cả hai luôn có hai hàng trên cùng (title bar 40 + toolbar 36): không gộp lệnh lên title bar (một hàng như header bar của GTK không phải Windows), không thêm hàng menu thứ ba.


| | **App có tab** (notepad, wmarkdown, wterminal, fexplorer…) | **App không tab** (trình phát, app một trang: wvideo, wmusic, wcalendar…) |
|---|---|---|
| Title bar 40 | dải tab + nút +, vùng kéo, nút cửa sổ | `simple_title_bar`: chỉ tên (app, hoặc tệp đang mở - app), vùng kéo, nút cửa sổ |
| Toolbar 36 | menu (File, Edit, View…) rồi lệnh, toggle dồn phải | `chrome::toolbar`: chỉ **nút tính năng** (← Quay lại, Mở ▾ bên trái; lệnh dùng nhiều, ⋯, nút pane bên phải) |
| Menu trong cửa sổ | có khi Global Menu tắt | **không**: lệnh ít dùng ở ⋯ hoặc bánh răng Cài đặt (trên toolbar hoặc thanh bên); Global Menu của Plasma vẫn xuất đủ; mọi lệnh giữ phím tắt |

- App có tab: **không đặt menu, ô tìm kiếm hay nút lệnh trong title bar** ngoài dải tab và nút +. (Lệnh thuộc toolbar.)
- App không tab: lệnh không bao giờ lên title bar, nên tên tệp dài không đẩy nút nào đi.
- Chọn **có tab** khi người dùng mở nhiều tài liệu cùng lúc trong một cửa sổ; **không tab** khi app là một nơi (thư viện, trình phát, lịch, thời tiết) hoặc chỉ mở một thứ mỗi lúc.
- Chỉ có tiêu đề, không lệnh nào (hộp thoại, cửa sổ phụ): `simple_title_bar`.

## Viền và đổi kích thước

- Viền **1 px** `stroke-divider` vẽ trong mép (`StrokeKind::Inside`), chỉ khi cửa sổ không phóng to / toàn màn hình (`chrome::window_frame`, gọi **cuối** `ui()`).
- Vùng kéo cạnh **6 px** ở cả bốn cạnh và góc. Góc cửa sổ vuông (KWin bo nếu theme có).

## Title bar — 40 px, `surface-title`

- Nút cửa sổ đọc từ `kwinrc` (`ButtonsOnLeft`/`ButtonsOnRight`, `library`). Không đọc được thì kiểu Windows, 3 nút bên phải.
- Thứ tự từ trái: [nút cửa sổ bên trái + 8] · **6** · nội dung app (tab hoặc tiêu đề) · vùng kéo · nút cửa sổ bên phải.
- **Vùng kéo**: kéo = di chuyển cửa sổ, đúp = phóng to/khôi phục, chuột phải = menu cửa sổ KWin (Alt+F3). Luôn chừa vùng kéo ≥ 48 px (`tab_strip(…, min_drag)`), kể cả khi nhiều tab.
- Chữ tiêu đề `small` (12) cách mép trái 6 + 8.

### Nút cửa sổ

| | Kiểu Windows | Kiểu Breeze |
|---|---|---|
| Ô | 46 × 40, sát mép, không lề | vòng 18 trong ô 22 × 40, lề cạnh 6 |
| Ký hiệu | 10 × 10, nét 1 px | lưới 18 của breezebutton.cpp, nét 1.15 |
| Rê chuột | nền `fill-control-hover`; Đóng: `close-hover` `#c42b1c`, ký hiệu trắng | vòng đầy màu chữ, ký hiệu màu nền; Đóng: vòng `#da4453` |
| Nhấn | Đóng × 0.85 | vòng × 0.75 |
| Cửa sổ không focus | ký hiệu `text-secondary` | như trái |
| Tooltip | Thu nhỏ / Phóng to / Khôi phục / Đóng | như trái |

### Tab trong title bar (`tabs::tab_strip`)

- Tab cao **34** (cách đỉnh 6), rộng chia đều trong **72–240**.
- **Nhiều tab**: hết chỗ chia 72 thì tab đang chọn giữ **72** (icon + ×), các tab khác thu xuống tới **40** và chỉ còn icon (không tên, không ×; chuột giữa vẫn đóng, rê vào hiện tên; có thay đổi chưa lưu: chấm bán kính 3 ở góc trên phải icon). Vẫn không vừa thì dải tab **cuộn ngang**: nút ‹ › rộng 36 ở hai đầu (như nút +: vùng rê 30 × 28 bo `radius-md`, icon 14) (mờ `text-disabled` khi đã tới đầu/cuối), lăn chuột trên dải tab cũng cuộn, tab đang chọn (bấm, phím tắt, tab mới, kéo đổi chỗ) tự cuộn vào tầm nhìn, kéo tab sát mép thì cuộn theo. Nút +, vùng kéo và nút cửa sổ không bao giờ bị tab đè.
- **Xem tất cả tab** (`taboverview`, như Safari): nút 40 cạnh nút + (vùng rê 30 × 28 bo `radius-md`, icon ba ô vuông lồng nhau 14), chỉ khi có từ 2 tab; đang mở thì nền `fill-subtle-selected`. Bấm → lưới phủ phần nội dung cửa sổ (dưới thanh tiêu đề, nền `surface-title`, hiện dần 0.12 s), lề 24, khe 16, ô rộng gần 260 (số cột theo bề rộng), ảnh theo tỉ lệ vùng nội dung, bo 8, viền 1 `stroke-divider` (rê vào: `stroke-control-hover`; tab đang mở: 2 `accent`). Dưới ảnh: icon 16 · tên · × như trên tab (có thay đổi chưa lưu: chấm). Bấm ô → mở tab đó, lưới đóng; × hay chuột giữa → đóng tab, lưới vẫn mở. Phím: mũi tên đi giữa các ô (ô đang chọn có vòng 2 `text-primary`), Enter mở, Esc đóng; bấm lại nút cũng đóng. Ảnh do w11ui tự chụp (app không làm gì): ngay trước khi lưới hiện, lúc ấn chuột xuống tab khác hay nút +, và sau mỗi 2 s có khung hình; tab chưa xem lần nào từ lúc mở app thì ô chỉ có icon 48.
- Tab đang chọn: nền `surface-window`, bo trên **8** (`radius-lg`) và hai **chân** cong bán kính 8 nối mềm xuống thân cửa sổ; chữ `text-strong`.
- Tab khác: không nền; rê chuột → `fill-subtle-hover` thu vào 2 × 3, `radius-md`. Giữa hai tab không chọn (và không kề tab đang chọn) có vạch 1 px `stroke-divider`, thu vào 8 trên/dưới.
- Bên trong: icon **16** tâm cách mép trái 18 (tức icon từ 10 tới 26) · **8** · tên (cắt bớt ở cuối) · nút × **24** tâm cách mép phải 16.
- Nút × hiện ở tab đang chọn và tab đang rê; ẩn khi chỉ còn một tab. Có thay đổi chưa lưu: chấm tròn bán kính 3.5 màu chữ thay cho ×, rê vào thì thành ×. Chuột giữa đóng tab.
- Nút **+** (tab mới): ô 40, nền hover 30 × 28 `radius-md`, dấu + **14**. Tab mới (nút +, Ctrl+T) luôn thêm vào **cuối** dải tab, không chèn ngay sau tab đang mở.
- **Trạng thái theo tab** (nguyên tắc 7): panel, pane, tool window, kiểu xem, sắp xếp, file ẩn, thanh trạng thái, word wrap, số dòng, zoom và ô tìm đang mở là của từng tab. Giá trị nằm trong struct tab của app, không nằm trong struct app hay `Settings`. Khi người dùng bật/tắt, giá trị mới được lưu vào `Settings` chỉ để làm mặc định cho tab tạo sau. Đổi tab thì không đóng flyout của tab cũ: quay lại là thấy nó vẫn mở.
- Kéo tab: ngang để đổi chỗ; kéo xuống > 28 px hoặc ra ngoài cửa sổ để tách thành cửa sổ mới; bóng tab bay theo chuột (`radius-md`, viền accent 1 px). Tab từ cửa sổ khác bay tới: vạch chèn **3 px** accent.

## Toolbar — 36 px, `surface-window`

- Lề: có thanh bên 8 trái (thẳng với thanh bên) / 12 phải (thẳng với pane) — `tokens::margin_bar()`; không thanh bên 12 / 12 — `margin_bar_single()`; 3 trên/dưới; vạch 1 px `stroke-divider` ở dưới (`show_separator_line(true)`). Xem mục **Khoảng cách**.
- **App có tab:** menu (File, Edit, View…) ở đầu trái, lệnh của tài liệu sau đó, các toggle hiển thị (View/Edit/Split, ô Outline, pane thông tin) dồn phải. Khi Plasma Global Menu đang hiện (`GlobalMenu::is_shown()`), bỏ menu; hàng còn lại các nút.
- **App không tab:** `chrome::toolbar(ui, id, margin, trái, phải)`, không có menu dù Global Menu tắt. Trái: điều hướng (← Quay lại) rồi lệnh mở (Mở ▾). Phải: lệnh dùng nhiều, ⋯, vạch ngăn, nút pane (cuối cùng).
- Hàng thứ hai (command bar) chỉ khi bố cục tham chiếu của app có (wgit theo OpenGit; hộp thoại tệp có hàng điều hướng + hàng lệnh như Explorer).

### Lệnh nào ở đâu

Mỗi lệnh có **một** chỗ để nhìn thấy (toolbar, ⋯, Cài đặt, hoặc chỗ riêng của nó trong nội dung). Menu (Global Menu, menu bar của app có tab) là **danh mục đầy đủ**: có mọi lệnh kèm phím tắt, kể cả lệnh đã có chỗ khác.

| Chỗ | Lệnh | Phép thử | Ví dụ |
|---|---|---|---|
| **Toolbar** | việc chính của app; lệnh đổi trạng thái người dùng chỉnh **trong lúc** dùng; điều hướng; nút pane | người dùng cần nó **trong hầu hết các lần mở app** | Mở ▾, ← Quay lại, Hôm nay ‹ ›, Sự kiện mới, Tiếp, Làm mới; Phụ đề ▾, Âm thanh ▾, Tốc độ ▾, °C/°F, Luôn nằm trên; pane |
| **⋯** (app không tab) / menu (app có tab) | lệnh **thỉnh thoảng** dùng; chọn nhanh khi app không có hộp Cài đặt; Giới thiệu | vài lần mở app mới cần một lần | Nhập, Lịch mới, Đăng ký URL, Đồng bộ phụ đề, Chương, Tỉ lệ khung hình, Vừa khung, Tuần bắt đầu |
| **Cài đặt** (bánh răng ở thanh bên / toolbar, hoặc mục Cài đặt… trong ⋯) | tuỳ chọn đặt **một lần** rồi để đó | đổi xong không ai đổi lại trong cùng buổi | thư mục thư viện, ngôn ngữ, ReplayGain, giải mã phần cứng, tiếp tục từ chỗ dừng |
| **Chỗ riêng trong nội dung** | lệnh gắn với một thứ trên màn hình | có một vật để bấm vào | phát / tạm dừng trên thanh điều khiển, menu chuột phải của một dòng, + trong thanh bên |
| **Chỉ menu + phím tắt** | lệnh cửa sổ; lệnh bàn phím thuần; lệnh đã có chỗ riêng | không cần nút vì đã có ×, phím hoặc chỗ riêng | Cửa sổ mới, Đóng cửa sổ, Thoát, tua ±10 s, âm lượng ↑ ↓, Alt+1..4 |

- Một lệnh **không** nằm ở hai chỗ nhìn thấy cùng lúc (toolbar và ⋯, toolbar và Cài đặt, thanh bên và ⋯). Hai ngoại lệ: **trang trống** có nút của việc đầu tiên (Mở tệp…, Thêm thư mục nhạc…) dù lệnh đó ở toolbar hay Cài đặt, vì lúc đó nội dung không có gì khác; **toàn màn hình** ẩn toolbar thì ⋯ của thanh điều khiển có thêm các lệnh của toolbar.
- Toolbar tối đa khoảng **7 nút mỗi bên**; hơn nữa thì lệnh ít dùng nhất xuống ⋯ trước, không dồn thêm hàng.
- Cân nhắc lại khi một lệnh trong ⋯ được dùng trong hầu hết các lần mở app: đưa nó lên toolbar.

### Nút lệnh trên toolbar

- Nút nhẹ (subtle) cao 30: nút icon 32 × 30 (`icons::button`), nút icon + chữ (`icons::text_button`), nút segmented. Hai nút liền nhau cách **2**, hai nhóm cách **12** hoặc vạch dọc 1 × 16 (`tokens::vsep`) với 6 mỗi bên.
- Lệnh **dùng nhiều** nằm thẳng trên toolbar, không giấu trong ⋯. Ví dụ trình phát video: Mở ▾ · Phụ đề ▾ · Âm thanh ▾ · Tốc độ ▾ · Chụp khung hình · │ · pane.
- **Chữ trên nút ngắn**: 1–3 từ ("Tiếp", "Mở", "Xem trên web"); tên đầy đủ nằm ở tooltip và ở mục menu. Nút chỉ icon luôn có tooltip `Tên (phím)`.
- Nút có menu: thêm ▾ (`text_button(.., true)`, mở bằng `Popup::menu(&resp)`); lúc menu mở nút có nền `subtle_selected`. Nút của một giá trị (Tốc độ) ghi **giá trị đang dùng** ("Bình thường", "1.5×"), tên lệnh ở tooltip.
- **Thiếu chỗ**: so `ui.available_width()` với tổng bề rộng nút; không đủ thì mọi nút có chữ thành nút gọn (`icons::text_button_compact(.., true)`: icon + ▾, chữ thành tooltip). Bỏ chữ, không bỏ nút.
- **⋯** (`Icon::More`, tooltip "Thêm"): mọi mục menu **không** có trên toolbar, theo thứ tự menu, vạch ngăn giữa hai menu, bỏ Đóng cửa sổ và Thoát (nút × của cửa sổ). App có bánh răng Cài đặt (thanh bên, toolbar) thì lệnh cài đặt ở đó, không lặp trong ⋯. Giới thiệu luôn tới được: trong ⋯, hoặc nút trong Cài đặt.
- Trình phát: ⋯ của việc phát (đồng bộ, chương, tỉ lệ, luôn nằm trên, cài đặt) ở **thanh điều khiển** dưới cùng như Media Player, vì toàn màn hình ẩn toolbar; lúc toàn màn hình ⋯ đó có thêm các lệnh của toolbar.

## Sidebar điều hướng — 240 px (160–400), `surface-window`

- Lề 8, trên 8. Vạch ngăn 1 px ở cạnh trong. Kéo được.
- Hàng **28** (`icons::side_row`), icon **18**, icon → chữ **8**. Nhóm thụt **16** mỗi cấp. Tiêu đề nhóm: hàng 28, chữ `text-secondary`, chevron 10.
- Hàng đang chọn: `fill-subtle-selected` + vạch accent **3 × 16** bo 1.5, sát mép trái hàng (x + 1).
- Ô tìm kiếm của sidebar (nếu có) ở trên cùng, cao 30, cách danh sách 8.

## Pane nội dung và pane chi tiết

- Pane chi tiết bên phải **300** (220–520), lề **12**. Pane trên/dưới chia đôi (request/response): lề 12, chia bằng vạch kéo được.
- Thẻ/khung bo tròn bên trong pane (URL bar, hộp lỗi, vùng kết quả): `radius-md`, lề trong 8–12. Không lồng thẻ trong thẻ.
- Tiêu đề phần: `body-strong`, cách nội dung 8, cách phần trước 16.

### Nút mở / đóng pane bên phải — một luật cho mọi app

Theo fexplorer (nút Preview pane), wphotos (Thông tin), wmarkdown (Outline).

- **Chỗ:** nút **cuối cùng bên phải của toolbar**, cách viền 12, thẳng cột với nút cuối của pane bên dưới. Không đặt trong pane nội dung, hàng URL hay thanh trạng thái.
- **Kiểu:** `icons::button`, 32 × 30, chỉ icon. Lúc pane mở thì nút ở trạng thái đang bật (nền `fill-subtle-selected`), lúc đóng thì là nút nhẹ.
- **Icon:** `Icon::PreviewPane`. Dùng icon khác chỉ khi nội dung pane có icon riêng quen thuộc: `Info` cho thông tin, `ViewTree` cho Outline.
- **Gợi ý:** `Tên pane (phím)`, ví dụ `Lệnh curl (Alt+P)`. Phím mặc định **Alt+P**, như Explorer.
- **Menu:** có mục dạng check trong menu **Xem** cùng tên, cùng phím (app không tab: trong Global Menu và phím tắt, không lặp trong ⋯).
- **Pane:** `egui::Panel::right(...)`, trượt ra (`show_collapsible`), kéo được mép. Pane nhớ trạng thái mở. Cửa sổ quá hẹp thì pane tạm ẩn nhưng vẫn nhớ là đang bật. Chỉ người dùng đổi độ rộng: thân pane mở bằng `w11ui::chrome::contained(ui)`, nội dung không bao giờ đẩy pane rộng ra (xem checklist).
- **Trong pane:** hàng tiêu đề cao 30 (`body-strong` + các nút dồn phải, nút × đóng ở cuối), thẳng hàng với hàng tiêu đề của pane bên cạnh.

## Thanh trạng thái — 30 px, `surface-title`

- Lề 12 trái/phải; vạch 1 px ở trên. Chữ `small` (12).
- Trái: thông tin chính (đường dẫn, số mục, thông báo tạm 4 s). Phải: chỉ số (Dòng/Cột, mã hoá, thu phóng). Mục cách nhau **12**, nhóm ngăn bằng vạch.
- Mục bấm được (thu phóng, mã hoá) trông như chữ, rê chuột hiện `fill-subtle-hover`.

## Hộp thoại — cửa sổ thật của hệ thống

- Luôn qua `chrome::dialog_window`: viewport riêng, **khung hệ thống** (Breeze trên KDE), tiêu đề do hệ thống vẽ. Không dùng `egui::Window` trong cửa sổ chính.
- Rộng: câu hỏi/lỗi **460**, form **520**, lớn (thuộc tính, phím tắt) **640**; cao theo nội dung. Lề trong **16**.
- Bố cục câu hỏi: icon **32** (câu hỏi: vòng accent "?", lỗi: vòng `danger` "!") · 12 · câu hỏi `subtitle` + giải thích `body` · 16 · hàng nút.
- Hàng nút: dồn phải, nút **≥ 96 × 30**, cách 8; **nút chính bên trái nút Huỷ** (như Windows: [Lưu] [Không lưu] [Huỷ]). Chỉ nút chính là accent.
- Enter = nút chính, trừ khi phá huỷ (ghi đè, xoá): khi đó mặc định là Không. Esc và nút × của khung = Huỷ.
- Hộp Giới thiệu: logo **72**, tên `display`, phiên bản `text-secondary`, mô tả, link; căn giữa; 420 × 300.

## Trang bắt đầu và trang trống

Xem component **EmptyState**.
