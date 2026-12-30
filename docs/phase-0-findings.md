# Kết quả Giai đoạn 0: khảo sát tính khả thi

Ngày: 2026-12-30. Công cụ: `spikes/capture-probe`. Máy thử: laptop Windows 11 (build 26300), màn hình 1920x1080 SDR (tối đa 270 nits, xuất hình qua Intel UHD Graphics), GPU rời NVIDIA RTX 4050 Laptop. Game: `PetitPlanet.exe`, giao diện tiếng Việt.

## 1. Bước 0.1: thu hình

### Chế độ hiển thị của game

Game chỉ có hai chế độ: **Toàn Màn Hình Không Viền** và **Cửa Sổ**. Không có toàn màn hình độc quyền, nên rủi ro R1 (WGC trả về khung đen ở exclusive fullscreen) không áp dụng cho game này.

### Số đo

Mọi lần chạy dùng `CreateForMonitor`, khoảng xử lý 250 ms, bật `MinUpdateInterval`, chỉ đọc ROI toast và một mẫu 128x128 ở giữa màn hình về CPU.

| Chỉ số | Không Viền (40 s) | Cửa Sổ (40 s) | Ghi chú |
| --- | --- | --- | --- |
| Khung nhận được | 159 (3.95 khung/s) | 159 (3.96 khung/s) | `MinUpdateInterval` giới hạn đúng tần số từ nguồn |
| Khung đen | 0 / 128 | 0 / 123 | |
| Đọc ROI về CPU, p50 / p95 | 2.7 / 5.5 ms | 6.3 / 13.1 ms | Gồm sao chép trên GPU, chờ đồng bộ và chuyển đổi điểm ảnh |
| Độ trễ từ lúc dựng khung đến lúc đọc xong, p50 / p95 | 2.8 / 6.8 ms | 10.2 / 18.1 ms | |
| CPU của tiến trình | 0.046% | 0.046% | Tính trên toàn bộ 12 lõi logic, sau thời gian khởi động |
| RAM (working set trung bình / private đỉnh) | 43.9 / 48.4 MB | 44.1 / 48.5 MB | Chưa có OCR |

Cài đặt phiên thu (chạy app không đóng gói, Windows 11):

| Cài đặt | Kết quả |
| --- | --- |
| `SetIsCursorCaptureEnabled(false)` | Hoạt động, ảnh không có con trỏ |
| `RequestAccessAsync(Borderless)` | `allowed`, không hiện hộp thoại hỏi người dùng |
| `SetIsBorderRequired(false)` | Hoạt động |
| `SetMinUpdateInterval` | Hoạt động |

Kiểm tra tiền cảnh (`GetForegroundWindow` + tra tên tiến trình): p50 khoảng 120 µs, p95 khoảng 240 µs mỗi lần. Đắt hơn dự kiến nếu gọi mỗi chu kỳ.

### Ảnh chụp

- Chữ tiếng Việt trên giao diện game rõ nét, không có con trỏ, không có viền vàng.
- ROI toast của MaaPetit (`(64, 326, 450, 128)` trên hệ 1280x720) quy ra `(96, 489, 675, 192)` trên 1920x1080, và chứa đúng dòng thông báo vật phẩm ở chế độ Không Viền.
- Ở chế độ Cửa Sổ, khung game lệch so với màn hình (thanh tiêu đề khoảng 37 px, viền trái khoảng 8 px), nên ROI tính theo cả màn hình cắt mất phần đầu chữ.
- UID hiện ở góc dưới bên phải màn hình. Ảnh chụp toàn màn hình chứa UID nên không được đưa vào git.
- Góc trên bên trái có chỉ số ping (khoảng 133 ms trong lúc thử).

### Toast vật phẩm

- Mỗi toast hiện khoảng **1 giây**, theo quan sát của người chơi. Nội dung chỉ có tên vật phẩm (không kèm số lượng), chữ trắng, có icon vật phẩm bên trái, dạng "Thảo Đường Hoàng Đế Tím".
- Ở khoảng 250 ms, mỗi toast được lấy mẫu 3 đến 4 lần.
- Khi nhặt dồn, toast xếp chồng **tối đa 2 dòng** (theo quan sát của người chơi). Dòng mới hiện **bên dưới** dòng cũ.
- Vị trí đo trên hệ 1280x720 (bản tiếng Việt, 1920x1080):

  | Thành phần | Vị trí |
  | --- | --- |
  | Dòng 1, cũng là vị trí của toast đơn | y 406–422 |
  | Dòng 2 | y 457–473 (cách dòng 1 là 51) |
  | Chữ bắt đầu | x 77, icon nằm bên trái |
  | Dòng chữ HUD cố định "Xem Tính Năng Có Thể Theo Dấu" | y 197–209 |

- **ROI của MaaPetit `(64, 326, 450, 128)` kết thúc ở y 454, nên cắt mất dòng 2.** ROI mới: `(16, 385, 400, 150)`, chứa đủ 2 dòng, icon, và chừa chỗ cho dòng 3. Nút tương tác màu kem có thể hiện ở phía phải (từ khoảng x 430), nên bộ lọc chữ chỉ quét 85% bên trái của ROI.

## 2. Bước 0.2: tín hiệu và dữ liệu

### OCR tiếng Việt: vấn đề chặn

Mô hình OCR của MaaPetit dùng từ điển `keys.txt` có 18,709 ký tự, chủ yếu là chữ Trung. Từ điển chỉ chứa **58 trên 146** chữ cái tiếng Việt có dấu, và không chứa dấu tổ hợp (combining marks). Riêng hai toast chụp được đã có bốn ký tự nằm ngoài từ điển: `ả ế ớ ờ`. Mô hình nhận dạng chỉ có thể trả về ký tự có trong từ điển, nên **không đọc đúng được tên vật phẩm tiếng Việt**.

Trên máy có hai bản MaaPetit. Bản tại `D:\Code\Projects\Personal\MaaPetit` có `rec.onnx` 20.2 MB và `det.onnx` 9.4 MB, lớn hơn số liệu ghi trong kế hoạch (10.1 MB và 4.8 MB, lấy từ bản phân tích cũ). Cả hai bản dùng cùng một `keys.txt`.

### Các mục chưa có kết luận

| Mục | Trạng thái |
| --- | --- |
| Phạm vi ngôn ngữ | Bản đầu chỉ hỗ trợ client tiếng Việt |
| Tín hiệu khi mua hàng | Người chơi thấy có vẻ có thông báo, đang chờ kiểm tra lại trong game |
| Nguồn danh mục vật phẩm có tên tiếng Việt | Có ứng viên, xem mục bên dưới |
| Giấy phép tái sử dụng tài nguyên MaaPetit | Chưa xác nhận |

### Nguồn danh mục: gamesdb.gg

`https://gamesdb.gg/petit-planet/vi` có tên tiếng Việt của dữ liệu game. Số mục theo trang chủ: Cá 140, Côn Trùng 98, Bờ biển 87 (tổng 325, nhiều hơn 317 loài của MaaPetit, nhiều khả năng do game đã cập nhật), Vật phẩm 1,634, Cây Trồng 170, Món ăn 172. Trang có cả 4 cửa hàng, với phân biệt hàng "Chọn hằng ngày" (xoay vòng theo ngày) và "Luôn có".

Ràng buộc: `robots.txt` khai báo `Content-Signal: search=yes,ai-train=no,use=reference`, chặn nhiều bot tự động, và không có trang điều khoản. Kết luận tạm thời:

- Không cào hàng loạt và không đóng gói dữ liệu của trang vào app khi chưa có sự đồng ý của chủ trang.
- Có thể dùng trang để tra cứu thủ công khi kiểm thử.
- Nếu muốn dùng làm danh mục, cần liên hệ chủ trang để xin phép. Phương án dự phòng là app tự xây danh mục từ toast chụp được (cơ chế vật phẩm "chưa biết" ở Bước 3.3).

## 3. Quyết định và điều chỉnh kế hoạch

1. **Bỏ rủi ro R1** cho game này. Hỗ trợ cả Không Viền và Cửa Sổ.
2. **Dùng ROI mới `(16, 385, 400, 150)` thay cho ROI của MaaPetit**, và đếm theo từng dòng toast (tối đa 2 dòng), không theo cả khối.
3. **ROI phải tính theo vùng client của cửa sổ game**, không theo cả màn hình (dùng `GetClientRect` + `ClientToScreen` của cửa sổ `PetitPlanet.exe`). Đưa vào Bước 3.1.
4. **Khoảng 250 ms ở trạng thái Watch là đủ** cho toast 1 giây. Giữ lại điểm ảnh ROI của khung đã chọn, rồi chạy OCR bất đồng bộ trên bản sao đó, để không phụ thuộc vào việc toast còn trên màn hình.
5. **Chỉ tra tên tiến trình khi `HWND` tiền cảnh thay đổi**, vì bản thân `GetForegroundWindow` rẻ, còn tra tên tiến trình tốn khoảng 120 µs.
6. **Đọc ROI không đồng bộ** trong bản sản phẩm: sao chép ở chu kỳ này, map ở chu kỳ sau, để bỏ khoảng chờ GPU 3 đến 6 ms.
7. **Ngân sách RAM chạy nền 60 MB đang rủi ro**: riêng thu hình đã chiếm khoảng 44 MB working set, chưa tính ONNX Runtime và mô hình. Cần đo lại sau khi có OCR ở Bước 2.3 rồi mới chốt.
8. **OCR là vấn đề phải giải quyết trước Bước 2.3.** Các hướng cần đánh giá:
   - Mô hình nhận dạng có hỗ trợ chữ Latin mở rộng và tiếng Việt (cần tìm và thử, chưa xác định mô hình cụ thể).
   - Giữ mô hình hiện tại, so khớp mờ với danh mục sau khi bỏ dấu ở cả hai phía. Danh mục là tập đóng nên khả thi, nhưng có rủi ro khi hai tên chỉ khác nhau ở dấu.
   - Kết hợp: mô hình tốt nhất tìm được, cộng thêm so khớp mờ với danh mục làm lớp an toàn.

   Tiêu chí chọn: độ chính xác trên ảnh toast thật, thời gian dưới 40 ms cho một ROI trên CPU, dung lượng mô hình và RAM.
