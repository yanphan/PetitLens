# Kế hoạch kiến trúc và phát triển Petit Tracker (phiên bản 3: theo dõi toàn bộ vật phẩm, ưu tiên nhẹ và mượt)

## 1. Mục tiêu, phạm vi và tiêu chí đánh giá

Petit Tracker là ứng dụng desktop Windows giúp người chơi quản lý tài nguyên trong game bằng cách tự ghi nhận mọi vật phẩm họ nhặt được, đối chiếu với thông tin game và nhắc những việc hằng ngày chưa làm. Ứng dụng chỉ đọc hình ảnh màn hình, không gửi phím hay chuột, không can thiệp vào game.

So với phiên bản 2, phạm vi mở rộng theo ba hướng:

1. Theo dõi mọi vật phẩm nhặt được (bọ, hải sản, cá, nguyên liệu, vật phẩm khác), không giới hạn ở 317 loài sinh vật.
2. Gắn dữ liệu game (tên, độ hiếm, nhóm vật phẩm, đồ giám) vào từng bản ghi để người dùng lọc, tổng hợp và theo dõi tiến độ.
3. Có khung mở rộng cho các tín hiệu mới. Ví dụ đầu tiên là kiểm tra hôm nay người chơi đã mua vật phẩm cố định nào chưa, và nhắc vào cuối ngày nếu chưa.

Mục tiêu tối thượng là ứng dụng phải nhẹ và mượt: khi người chơi đang chơi game, app gần như không được cảm nhận thấy. Giao diện cần đẹp ở mức tối thiểu chấp nhận được (nhất quán, dễ đọc, không giật), không chạy theo hiệu ứng.

### Ngân sách tài nguyên

Các con số dưới đây là ngân sách thiết kế, chưa phải kết quả đo. Mọi con số phải được đo ở Bước 0.1 và tinh chỉnh lại trước khi khóa.

| Tiêu chí | Ngân sách | Ghi chú và cách đo |
| --- | --- | --- |
| CPU khi game không ở tiền cảnh | Xấp xỉ 0% | Vòng lặp ngủ theo sự kiện, không polling |
| CPU khi game ở tiền cảnh, trạng thái Watch | Dưới 1.5% | Chỉ lấy ROI nhỏ, chạy cổng lọc hình học |
| CPU trong cửa sổ Burst (5 giây sau tín hiệu) | Dưới 6% | OCR chạy theo yêu cầu, một luồng |
| RAM khi chỉ chạy nền (đã đóng cửa sổ giao diện) | Dưới 60 MB | Rust + Tesseract `vie` fast, không có WebView2. Đang rủi ro: riêng thu hình đã khoảng 44 MB (Bước 0.1) |
| RAM khi mở giao diện chính | Dưới 150 MB | Tính cả WebView2 |
| GPU | Chỉ dùng cho thu hình và cắt ROI | OCR chạy trên CPU, không dùng DirectML |
| Độ trễ từ lúc toast hiện đến lúc sự kiện vào cơ sở dữ liệu | Dưới 400 ms ở Watch, dưới 150 ms ở Burst | Phải đo thêm thời gian hiển thị thực tế của toast trong game |
| Thời gian khởi động tới khi sẵn sàng ở khay hệ thống | Dưới 2 giây | Nạp mô hình OCR (khoảng 100–150 ms với Tesseract fast) là bước tốn nhất |
| Thời gian mở cửa sổ giao diện từ khay | Dưới 600 ms | Cửa sổ được tạo khi mở, hủy khi đóng |
| Kích thước bộ cài | Khoảng 15 đến 25 MB | Gồm thư viện Tesseract, mô hình `vie` fast (0.5 MB), danh mục vật phẩm và giao diện |
| Độ chính xác ghi nhận | Từ 99% trở lên tính theo sự kiện nhặt | Bộ kiểm thử có ít nhất 300 sự kiện đã gán nhãn, không tính theo số ảnh |
| Nhắc việc | Tối đa 1 thông báo cho mỗi việc mỗi ngày, không báo sai khi việc đã xong | Kiểm thử bằng chuỗi sự kiện giả lập nhiều ngày |
| Chất lượng mã nguồn | Không cảnh báo clippy, có unit test cho lõi domain | Kiểm tra trên CI từ commit đầu tiên |

## 2. Những gì kế thừa và lược bỏ từ MaaPetit

MaaPetit là hệ thống lớn (737 tệp `.ts`, 316 tệp `.tsx`, 615 tệp `.py`, 312 tệp `.rs`, 12 mô hình ONNX hơn 55 MB). Chỉ hai mô hình phục vụ OCR là `det.onnx` (4883.4 KB) và `rec.onnx` (10378.3 KB) kèm từ điển `keys.txt` (91.5 KB). Petit Tracker giữ lại các quyết định kiến trúc sau.

| Điều kế thừa | Vị trí trong MaaPetit | Giá trị cho dự án này |
| --- | --- | --- |
| Tách crate hệ thống độc lập | `client/src-tauri/crates/system/{hdr,platform,storage,credentials}` | Mã giao tiếp hệ điều hành tách khỏi nghiệp vụ, dễ kiểm thử |
| Phân tầng cứng và kiểm tra import bằng AST | `src/maapetit/agent/next/{l1..l4,wiring}`, `tests/test_next_layers.py` | Ngăn gọi chéo tầng khi mã nguồn lớn dần. Bản mới thay bằng kiểm tra phụ thuộc crate |
| Chụp HDR bằng GPU | `crates/system/hdr/src/{wgc_capture.rs,shader.rs,display.rs}` | WGC FP16 và compute shader (`TONEMAP_KNEE = 0.6`, trắng tham chiếu 203.0 nit) |
| Quét thụ động 2 kênh | `src/maapetit/agent/harvest_vision.py` | Kênh toast bên trái (`CATCH_TOAST_STACK_ROI = (64, 326, 450, 128)` trên hệ 1280x720) và kênh hộp thoại (`DIALOGUE_TEXT_ROI`) |
| Lọc ứng viên 2 tầng | `src/maapetit/agent/tongs_vision.py` | Giảm phân giải 1/2, lọc HSV `[18,110,160]` đến `[35,255,255]`, tách thành phần liên thông, rồi mới so khớp mẫu |
| Hệ thống thiết kế giao diện | `client/DESIGN.md` | Thang chiều cao điều khiển (26, 30, 34, 38 px), thang cỡ chữ (12 đến 32 px), thanh điều hướng 56 px tự thu gọn |

Lược bỏ hoàn toàn: tiến trình con Python, MaaFramework, `mouse_guard.py`, 10 mô hình ONNX phân đoạn và tìm đường 3D, bộ giải nông trại và lai hoa.

Lưu ý giấy phép: trước khi tái sử dụng mô hình OCR, từ điển, danh mục loài hoặc các hằng số ROI, cần xác nhận quyền dùng và ghi rõ nguồn trong kho mã (xem Bước 0.2).

## 3. Phạm vi nhận diện: app biết được gì, không biết được gì

Phần này quyết định thiết kế dữ liệu, nên cần nói rõ trước.

| Câu hỏi của người dùng | Có thể trả lời bằng đọc màn hình thụ động không | Cách làm |
| --- | --- | --- |
| Hôm nay tôi nhặt được bao nhiêu vật phẩm X | Có | Đọc cụm toast vật phẩm, tính phần tăng `delta` |
| Vật phẩm này là huyễn thải hoặc mở khóa đồ giám lần đầu | Có | Kênh hộp thoại, cửa sổ ghép 6 giây |
| Tôi đang có bao nhiêu vật phẩm X | Chỉ gần đúng | Số dư app = ảnh chụp kho gần nhất + các phần tăng sau đó. Vật phẩm bị tiêu hao (chế tạo, bán, tặng) app không thấy, nên số dư sẽ lệch dần |
| Hôm nay tôi đã mua vật phẩm Y chưa | Chưa chắc | Phụ thuộc game có hiện tín hiệu nhìn thấy được khi mua hay không. Cần khảo sát ở Bước 0.2 trước khi cam kết |

Hệ quả thiết kế:

1. Mô hình dữ liệu ghi sổ nhật ký sự kiện (nhật ký chỉ thêm, không sửa), số dư là giá trị suy ra.
2. Có cơ chế hiệu chỉnh số dư: người dùng nhập tay, hoặc (giai đoạn sau) OCR màn hình túi đồ khi họ tự mở nó. Mỗi lần hiệu chỉnh tạo một bản ghi `inventory_snapshots` và đặt lại mốc tính.
3. Giao diện luôn hiển thị nhãn "ước tính từ lần hiệu chỉnh lúc …" để người dùng không hiểu nhầm là số liệu chính xác tuyệt đối.
4. Mọi tính năng phụ thuộc tín hiệu chưa được xác nhận (mua hàng) nằm ở giai đoạn sau và không chặn bản phát hành đầu.

## 4. Kỹ thuật thu hình và quy trình xử lý

### 4.1. Thu hình toàn màn hình

Dùng `IGraphicsCaptureItemInterop::CreateForMonitor(HMONITOR)` để thu cả màn hình chứa game. Các cơ chế bắt buộc:

1. Ẩn con trỏ chuột khỏi khung hình: `SetIsCursorCaptureEnabled(false)`.
2. Tắt viền vàng: `SetIsBorderRequired(false)`. API này chỉ có trên Windows 11 và có thể cần khai báo quyền thu hình. Trên Windows 10 ứng dụng vẫn chạy nhưng viền vàng hiện ra. Phiên bản Windows tối thiểu được hỗ trợ là Windows 10 2004 (do `WDA_EXCLUDEFROMCAPTURE`).
3. Chống tự chụp Mini Overlay: `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)`.
4. Chỉ xử lý khi cửa sổ tiền cảnh thuộc tiến trình game (`GetForegroundWindow` đối chiếu danh sách tên tiến trình đã cấu hình). Khi không phải, vòng lặp chuyển sang trạng thái ngủ.
5. Giới hạn tần số giao khung hình ngay từ nguồn bằng `MinUpdateInterval` của phiên thu (Windows 11 22H2 trở lên). Với bản Windows cũ hơn, bỏ khung hình ở phía nhận trước khi sao chép.

Điểm quyết định hiệu năng: không đọc nguyên khung hình 4K về CPU. Trên GPU, chỉ sao chép các vùng ROI cần thiết sang texture trung gian nhỏ rồi mới đọc về CPU, nên mỗi lần đọc chỉ vài chục KB. Với HDR, compute shader tone-mapping chạy trên chính các vùng ROI đó thay vì cả khung hình.

Rủi ro đã biết: chế độ toàn màn hình độc quyền (exclusive fullscreen) có thể trả về khung đen tùy game. Kế hoạch trước coi đây là chắc chắn chạy được, nhưng cần kiểm chứng ở Bước 0.1. Nếu không đạt, tài liệu hướng dẫn người dùng dùng chế độ borderless.

### 4.2. Ba trạng thái của vòng lặp

| Trạng thái | Điều kiện vào | Hành vi | Tần số |
| --- | --- | --- | --- |
| Sleep | Game không ở tiền cảnh | Không thu hình, chờ sự kiện đổi cửa sổ tiền cảnh | 0 |
| Watch | Game ở tiền cảnh | Chỉ lấy ROI toast, chạy cổng lọc hình học và so sánh XOR | Khoảng 4 FPS (xác định lại sau khi đo thời gian hiển thị toast) |
| Burst | Cổng lọc báo có thay đổi, hoặc thấy biểu tượng bắt bọ | Cắt ROI chữ, chạy OCR, theo dõi hộp thoại | 10 đến 12 FPS, trong 5 giây rồi quay về Watch |

### 4.3. Quy trình xử lý 8 bước

| Bước | Tên | Mô-đun | Nội dung |
| --- | --- | --- | --- |
| 1 | Kiểm tra tiền cảnh và thu ROI | `sys-capture` | Kiểm tra tiến trình, thu màn hình, sao chép ROI trên GPU, tone-mapping nếu HDR |
| 2 | Chuẩn hóa hệ tọa độ | `tracker-domain` | Nhận diện vùng hiển thị thực (bỏ viền đen 21:9), quy đổi ROI về hệ 1280x720 |
| 3 | Cổng lọc hình học và chữ ký XOR | `tracker-domain` | Bỏ qua OCR nếu không có khung toast, hoặc mặt nạ chữ sáng gần như không đổi so với khung trước |
| 4 | OCR cục bộ | `sys-ocr` | Tesseract `vie` fast, một dòng mỗi lần (`--psm 7`, một luồng). Không dùng mô hình dò chữ: dòng toast nằm ở các ô cố định. Chỉ chạy trên ô dòng đã qua cổng lọc |
| 5 | Chạy các Detector | `tracker-domain` | Mỗi Detector (nhặt vật phẩm, hộp thoại, về sau là mua hàng) nhận kết quả OCR và đối chiếu danh mục, lọc dòng bạn bè co-op và động từ chung |
| 6 | Hợp nhất và khử trùng lặp | `tracker-domain` | Tính `delta` trên hàng đợi toast, ghép hộp thoại trong 6 giây, xác nhận UID 2 lần để chọn đúng tài khoản |
| 7 | Ghi sổ và cập nhật tác vụ | `tracker-storage` | Ghi sự kiện theo lô, cập nhật tiến độ nhiệm vụ hằng ngày |
| 8 | Phát hành sự kiện | `tracker-app` | Gửi qua IPC tới giao diện và Mini Overlay nếu đang mở. Gửi thông báo hệ thống khi cần nhắc việc |

Công thức dùng cho Bước 3 và Bước 6, với $M_t$ là mặt nạ nhị phân chữ sáng tại thời điểm $t$ và $C_t(s)$ là số lượng vật phẩm $s$ đang hiện trên hàng đợi toast:

$$R_{\text{xor}}(M_{t-1}, M_t) = \frac{\sum (M_{t-1} \oplus M_t)}{\max\left(1, \sum (M_{t-1} \lor M_t)\right)}, \qquad \Delta_t(s) = \max\left(0, C_t(s) - C_{t-1}(s)\right)$$

Hiệu suất nhặt theo giờ chỉ tính trên thời gian hoạt động thực $T_{\text{active}}$ (game ở tiền cảnh): $E = \dfrac{N}{\max(T_{\text{active}}, 60)} \times 3600$.

## 5. Kiến trúc tổng thể

Ứng dụng là một tiến trình duy nhất: lõi Rust (Tauri 2) dùng Tesseract cho OCR và `rusqlite` (WAL), giao diện React 19, TypeScript, Tailwind CSS v4, Zustand.

```text
petit-tracker/
├── package.json
├── src/                                # Giao diện React 19 + TypeScript
│   ├── components/{ui,charts}/
│   ├── features/{dashboard,feed,inventory,encyclopedia,tasks,sessions,settings,overlay}/
│   ├── stores/                         # Zustand, đồng bộ qua sự kiện Tauri
│   ├── themes/
│   └── services/ipc.ts                 # Lớp duy nhất gọi Tauri invoke/listen
└── src-tauri/
    ├── Cargo.toml
    ├── crates/
    │   ├── sys-capture/                # WGC Monitor, cắt ROI trên GPU, HDR shader, kiểm tra tiền cảnh
    │   ├── sys-ocr/                    # Tesseract vie fast, cắt ô dòng toast
    │   ├── tracker-domain/             # Lõi thuần Rust: ROI, cổng lọc, Detector, khử trùng lặp, luật nhiệm vụ
    │   ├── tracker-storage/            # SQLite WAL, migration, truy vấn, xuất CSV/JSON
    │   └── tracker-app/                # Vòng lặp 3 trạng thái, nối các lớp, bộ lập lịch nhắc việc
    ├── resources/                      # Mô hình OCR, danh mục vật phẩm (tệp tĩnh)
    └── src/                            # Vỏ Tauri mỏng: lệnh IPC, khay hệ thống, thông báo, cửa sổ
```

Quy tắc phụ thuộc một chiều: `tracker-domain` không được phụ thuộc `sys-capture`, `sys-ocr` hay `tracker-storage`. Kiểm tra bằng script trên CI.

### 5.1. Khung Detector để mở rộng

`tracker-domain` định nghĩa một trait `Detector`. Mỗi Detector khai báo: tên, danh sách ROI cần dùng, cổng lọc riêng, và hàm xử lý kết quả OCR để sinh ra `DomainEvent`. Vòng lặp trong `tracker-app` chỉ biết trait này, không biết từng loại cụ thể.

| Detector | Tín hiệu | Giai đoạn |
| --- | --- | --- |
| `PickupDetector` | Cụm toast vật phẩm bên trái màn hình | Bản đầu |
| `DialogueDetector` | Hộp thoại màu kem: huyễn thải, mở khóa đồ giám | Bản đầu |
| `BugAlertDetector` | Biểu tượng giọt nước vàng, chỉ để kích hoạt Burst | Bản đầu |
| `PurchaseDetector` | Tín hiệu mua hàng (chưa xác định) | Sau Bước 0.2 |
| `InventoryScanDetector` | Màn hình túi đồ khi người dùng tự mở | Sau bản đầu |

Thêm tính năng mới nghĩa là thêm một Detector và một bộ luật nhiệm vụ, không sửa vòng lặp.

### 5.2. Nhiệm vụ hằng ngày và nhắc việc

Nhiệm vụ là luật khai báo bằng JSON, ví dụ "mua vật phẩm Y mỗi ngày" hoặc "nhặt đủ N vật phẩm nhóm Z". Luật chỉ đọc nhật ký sự kiện, không tự thu hình.

- Ngày chơi tính từ 06:00. `day_key` suy ra từ mốc này.
- Bộ lập lịch nằm trong Rust nên vẫn chạy khi cửa sổ giao diện đã đóng.
- Thông báo là thông báo hệ thống của Windows, gửi vào giờ nhắc người dùng cấu hình (đề xuất mặc định 22:00).
- Chỉ nhắc nếu đã có phiên chơi trong ngày đó, và nhiệm vụ chưa hoàn thành. Mỗi nhiệm vụ nhắc tối đa một lần mỗi ngày.
- Người dùng có thể đánh dấu hoàn thành bằng tay, phòng khi tín hiệu tự động bị sót.

### 5.3. Quy tắc giữ ứng dụng nhẹ

1. Khi đóng cửa sổ chính, hủy cửa sổ và WebView2. Lõi Rust vẫn chạy ở khay hệ thống. Đây là khoản tiết kiệm RAM lớn nhất.
2. Mini Overlay chỉ tạo khi người dùng bật, và hủy khi tắt.
3. Mô hình OCR nạp một lần, chạy một luồng (`OMP_THREAD_LIMIT=1`; với ảnh nhỏ, nhiều luồng chậm hơn). Cân nhắc giải phóng phiên OCR sau một khoảng thời gian dài không ở trạng thái Burst nếu đo thấy RAM đáng kể (đánh đổi là thời gian nạp lại).
4. Không dùng polling. Mọi thay đổi trạng thái giao diện đi qua sự kiện, gom theo lô (tối đa vài lần mỗi giây).
5. Cơ sở dữ liệu: ghi theo lô trong một giao dịch, câu lệnh biên dịch sẵn, truy vấn tổng hợp dùng bảng `daily_rollup` thay vì quét toàn bộ `item_events`.
6. Giao diện: danh sách dài dùng ảo hóa (virtualization), biểu đồ vẽ bằng SVG tự viết, không kéo thư viện biểu đồ nặng, hoạt ảnh chỉ dùng `transform` và `opacity`, tách mã theo màn hình (code splitting), tạm dừng cập nhật khi cửa sổ bị ẩn.
7. Mọi PR thay đổi vòng lặp hoặc OCR phải kèm số đo CPU và RAM trước và sau (xem Bước 1.2).

## 6. Mô hình dữ liệu (SQLite WAL)

| Bảng | Cột chính | Ý nghĩa |
| --- | --- | --- |
| `accounts` | `account_key` (PK), `uid`, `display_name`, `created_at` | Định danh tài khoản (`CN:123456789` hoặc `default`) |
| `sessions` | `id` (PK), `account_key` (FK), `day_key`, `started_at`, `ended_at`, `active_secs` | Phiên chơi theo ngày 06:00. `active_secs` loại trừ thời gian game không ở tiền cảnh |
| `items` | `id` (PK), `name_zh`, `name_vi`, `category`, `rarity`, `tags_json`, `codex_group` | Danh mục vật phẩm nạp từ tài nguyên tĩnh. `category` gồm `insect`, `shore`, `fish`, `material`, `other`... Thay cho `species_catalog` của phiên bản 2 |
| `item_events` | `id` (PK), `session_id` (FK), `item_id` (FK), `qty`, `source`, `is_radiant`, `is_new`, `captured_at` | Nhật ký chỉ thêm. `source` thuộc `toast`, `dialogue`, `bag_scan`, `manual` |
| `inventory_snapshots` | `id` (PK), `account_key` (FK), `item_id` (FK), `qty`, `taken_at`, `source` | Mốc hiệu chỉnh số dư. Số dư ước tính = snapshot gần nhất + tổng `qty` các sự kiện sau mốc đó |
| `daily_tasks` | `id` (PK), `account_key` (FK), `name`, `rule_json`, `remind_at`, `enabled` | Định nghĩa nhiệm vụ hằng ngày |
| `task_progress` | `task_id` (FK), `day_key`, `status`, `completed_at`, `evidence_event_id`, `reminded_at` | Trạng thái theo ngày. Khóa chính là cặp (`task_id`, `day_key`) |
| `daily_rollup` | `account_key`, `day_key`, `item_id`, `qty` | Tổng số lượng nhặt theo ngày, cập nhật cùng giao dịch ghi sự kiện |
| `app_settings` | `key` (PK), `value_json` | Màn hình đã chọn, cấu hình HDR, giờ nhắc, vị trí Mini Overlay, giao diện |

Số lượng vật phẩm trong `items` chưa xác định. Danh mục 317 loài là phần đã có. Danh mục các vật phẩm khác phải được xây dựng, xem rủi ro R3.

## 7. Thiết kế giao diện

Giữ hệ thống thiết kế từ MaaPetit: thang chiều cao điều khiển 26, 30, 34, 38 px, thang cỡ chữ 12 đến 32 px, thanh điều hướng 56 px tự thu gọn dưới 1080 px qua `data-nav-collapsed`. Dùng token màu thay vì màu cứng, có hai chủ đề sáng và tối, màu độ hiếm tách riêng khỏi màu thương hiệu và đạt độ tương phản đọc được.

| Màn hình | Nội dung | Ưu tiên |
| --- | --- | --- |
| Tổng quan | Số vật phẩm nhặt hôm nay, hiệu suất theo giờ, nhiệm vụ còn dang dở | Bản đầu |
| Nhật ký | Dòng sự kiện trực tiếp, lọc theo nhóm và độ hiếm, ảo hóa | Bản đầu |
| Kho | Số dư ước tính theo vật phẩm, nút hiệu chỉnh, lịch sử biến động | Bản đầu |
| Đồ giám | Tiến độ mở khóa theo nhóm, vật phẩm còn thiếu | Bản đầu |
| Nhiệm vụ | Danh sách việc hằng ngày, trạng thái, giờ nhắc | Bản đầu (khung), tín hiệu tự động ở bản sau |
| Phiên chơi | Lịch sử phiên, so sánh giữa các ngày, xuất CSV/JSON | Bản đầu |
| Cài đặt | Chọn màn hình, HDR, tiến trình game, giờ nhắc, giao diện | Bản đầu |
| Mini Overlay | Bảng nhỏ nổi trên game, tùy chọn bật | Bản đầu, tùy chọn |

Tiêu chí "đẹp tối thiểu": bố cục lưới nhất quán, khoảng cách theo thang cố định, chữ dễ đọc ở cả hai chủ đề, trạng thái rỗng và trạng thái lỗi có thiết kế, hoạt ảnh ngắn và không gây giật.

## 8. Lộ trình triển khai: 7 giai đoạn, 18 bước

### Giai đoạn 0: Khảo sát tính khả thi (làm trước khi viết mã sản phẩm)

| Bước | Đầu vào | Việc cần làm | Đầu ra | Điều kiện đạt |
| --- | --- | --- | --- | --- |
| 0.1 Thử nghiệm thu hình | Máy có game, Rust, `windows-rs` | Viết chương trình thử thu `CreateForMonitor` ở SDR, HDR, borderless và exclusive fullscreen. Đo CPU, RAM khi cắt ROI trên GPU và khi `MinUpdateInterval` bật | Bảng kết quả theo chế độ hiển thị, số đo ban đầu cho ngân sách ở mục 1 | Biết chắc chế độ nào dùng được. Có số đo thật để khóa ngân sách |
| 0.2 Khảo sát tín hiệu và dữ liệu | Game, mô hình OCR, danh mục hiện có | Chụp ảnh tình huống thực tế (xem Bước 2.1 về bộ ảnh). Ghi lại thời gian hiển thị của toast. Tìm xem game có hiện tín hiệu nào khi mua hàng. Xác định nguồn danh mục vật phẩm ngoài 317 loài. Xác nhận giấy phép tái sử dụng tài nguyên MaaPetit | Ghi chú khảo sát, quyết định giữ hoặc hoãn `PurchaseDetector` | Có kết luận bằng văn bản cho từng điểm |

### Giai đoạn 1: Nền móng và kỷ luật mã nguồn

| Bước | Đầu vào | Việc cần làm | Đầu ra | Điều kiện đạt |
| --- | --- | --- | --- | --- |
| 1.1 Khởi tạo Workspace | Rust, Node.js, pnpm, Tauri CLI | Tạo Tauri 2 + React 19 + Tailwind v4, tách 5 crate, khai báo phụ thuộc một chiều | Khung dự án hoàn chỉnh | `pnpm tauri dev` mở cửa sổ trống, không lỗi |
| 1.2 CI, luật mã và bộ đo hiệu năng | Kho Git | CI chạy `cargo clippy -- -D warnings`, `cargo test`, `pnpm build`. Script kiểm tra `tracker-domain` không phụ thuộc crate hệ thống. Script đo CPU và RAM của tiến trình khi chạy kịch bản chuẩn | Tệp CI, script kiểm tra, script đo | Mọi commit chạy kiểm tra tự động. Có số đo làm mốc so sánh |

### Giai đoạn 2: Thu hình và OCR độc lập

| Bước | Đầu vào | Việc cần làm | Đầu ra | Điều kiện đạt |
| --- | --- | --- | --- | --- |
| 2.1 Bộ ảnh kiểm thử | Ảnh thật khi chơi | Thu thập ảnh gồm SDR, HDR, bắt bọ, hải sản, câu cá, nhặt các loại vật phẩm khác, nhặt liên tiếp 2 vật phẩm giống nhau, co-op, huyễn thải, mở khóa đồ giám, Alt-Tab. Gán nhãn từng sự kiện nhặt bằng JSON. Mục tiêu tối thiểu 300 sự kiện có nhãn | `tests/baseline/` kèm đáp án | Mỗi ảnh có đáp án kỳ vọng, đủ số sự kiện để đo độ chính xác theo sự kiện |
| 2.2 Crate `sys-capture` | Kết quả Bước 0.1 | Liệt kê màn hình bằng `EnumDisplayMonitors`, WGC theo màn hình, tắt chuột và viền vàng, cắt ROI trên GPU, tone-mapping HDR, kiểm tra tiến trình tiền cảnh | Crate hoàn chỉnh | Thu được ROI sạch ở SDR và HDR, không dính chuột, không cháy sáng vùng chữ |
| 2.3 Crate `sys-ocr` và `capture-cli` | Tesseract 5 và `vie.traineddata` bản fast, kết quả so sánh OCR ở `docs/phase-0-findings.md` | Chọn cách tích hợp: liên kết `libtesseract` hoặc chạy CLI đi kèm (so thời gian, RAM, độ phức tạp build và CI). Nạp mô hình một lần, hàm nhận ô dòng trả về chuỗi và độ tin cậy, so khớp danh mục làm lớp an toàn. Viết `capture-cli` chụp một khung, cắt ô dòng toast và vùng UID, in kết quả | Crate và công cụ CLI | OCR một dòng dưới 40 ms trên CPU. Đúng 63/63 dòng của bộ ảnh Giai đoạn 0. `capture-cli` đọc đúng tên tiếng Việt và UID 9 số khi đang mở game |

### Giai đoạn 3: Lõi nhận diện ngoại tuyến

| Bước | Đầu vào | Việc cần làm | Đầu ra | Điều kiện đạt |
| --- | --- | --- | --- | --- |
| 3.1 Chuẩn hóa ROI và cổng lọc | Bộ ảnh baseline | Quy đổi tọa độ theo một hệ số `client.w / 1280` cho cả hai trục (game phóng giao diện theo chiều rộng). Kiểm thử chính trên 1920x1080; độ phân giải khác chỉ kiểm tra nhanh vài ảnh. Cổng lọc hình học, mặt nạ chữ sáng và XOR, lọc ứng viên HSV 2 tầng cho biểu tượng bắt bọ | Mô-đun trong `tracker-domain` | Cổng lọc loại 100% ảnh Alt-Tab và ảnh rảnh, dưới 0.2 ms mỗi ảnh |
| 3.2 Khung Detector và máy trạng thái | Danh mục vật phẩm, kết quả OCR mẫu | Định nghĩa trait `Detector`. Cài `PickupDetector` (delta toast, lọc bạn bè co-op theo khoảng cách dòng với sai số 10 px, loại động từ chung) và `DialogueDetector` (ghép trong 6 giây) | Lõi domain và unit test | `cargo test -p tracker-domain` đạt độ chính xác từ 99% trên bộ sự kiện có nhãn, không đếm trùng khi toast đứng yên |
| 3.3 Danh mục vật phẩm và UID | Kết quả Bước 0.2 | Nạp danh mục `items`, ghép tên OCR với danh mục (chuẩn hóa văn bản, khoảng cách sửa lỗi nhỏ). Cài xác nhận UID 2 lần để chọn tài khoản | Bộ ghép danh mục, logic UID | Vật phẩm ngoài danh mục được ghi dưới nhãn "chưa biết" kèm ảnh cắt để người dùng bổ sung, không bị bỏ sót âm thầm |

### Giai đoạn 4: Lưu trữ, vòng lặp điều phối và nhắc việc

| Bước | Đầu vào | Việc cần làm | Đầu ra | Điều kiện đạt |
| --- | --- | --- | --- | --- |
| 4.1 Lưu trữ | `rusqlite` | Tạo lược đồ ở mục 6, migration, hàm quy đổi `day_key` 06:00, cập nhật `daily_rollup` trong cùng giao dịch, xuất CSV/JSON | Crate `tracker-storage` | Ghi 1,000 sự kiện và truy vấn tổng hợp theo ngày dưới 20 ms |
| 4.2 Vòng lặp 3 trạng thái | `sys-*`, domain, storage | Cài Sleep, Watch, Burst trong `tracker-app`. Phát sự kiện qua IPC theo lô. Khay hệ thống và vòng đời cửa sổ (hủy WebView khi đóng) | Crate `tracker-app` và vỏ Tauri | Chuyển giữa game và trình duyệt thì CPU về xấp xỉ 0%. Đóng cửa sổ thì RAM giảm về ngân sách chạy nền |
| 4.3 Nhiệm vụ và thông báo | Luật JSON, `task_progress` | Bộ đánh giá luật trên nhật ký sự kiện, bộ lập lịch nhắc, thông báo hệ thống Windows | Mô-đun nhiệm vụ | Kiểm thử chuỗi nhiều ngày giả lập: nhắc đúng một lần, không nhắc khi đã xong hoặc khi không chơi |

### Giai đoạn 5: Giao diện

| Bước | Đầu vào | Việc cần làm | Đầu ra | Điều kiện đạt |
| --- | --- | --- | --- | --- |
| 5.1 Nền tảng và các màn hình chính | React 19, Tailwind v4, Zustand | Token thiết kế, thanh điều hướng 56 px, chủ đề sáng và tối. Cài Tổng quan, Nhật ký, Kho, Đồ giám | Giao diện lõi | Danh sách 10,000 dòng cuộn mượt. Không có cập nhật khi cửa sổ bị ẩn |
| 5.2 Nhiệm vụ, Phiên chơi, Cài đặt và Mini Overlay | `WDA_EXCLUDEFROMCAPTURE` | Cài ba màn hình còn lại và Mini Overlay (tạo theo yêu cầu) | Giao diện hoàn chỉnh | Overlay nổi trên game nhưng ảnh từ `sys-capture` không chứa overlay |

### Giai đoạn 6: Mở rộng tín hiệu, kiểm thử thực chiến và phát hành

| Bước | Đầu vào | Việc cần làm | Đầu ra | Điều kiện đạt |
| --- | --- | --- | --- | --- |
| 6.1 Detector mua hàng (có điều kiện) | Kết luận Bước 0.2 | Nếu có tín hiệu nhìn thấy được thì cài `PurchaseDetector` và nối vào nhiệm vụ. Nếu không, giữ nhiệm vụ đánh dấu tay và ghi vào tài liệu | Detector hoặc tài liệu giới hạn | Nhiệm vụ "mua vật phẩm hằng ngày" tự hoàn thành đúng, hoặc có quyết định rõ ràng để hoãn |
| 6.2 Kiểm thử thực chiến | Bản dựng đầy đủ | Chơi thật 30 đến 60 phút, gồm nhặt nhiều loại vật phẩm, bật tắt HDR, Alt-Tab nhiều lần, co-op. Đối chiếu với túi đồ. Chạy ít nhất một phiên dài để quan sát rò rỉ bộ nhớ | Báo cáo sai số | Số đếm khớp túi đồ, không đếm trùng khi đứng yên hoặc co-op, RAM không tăng dần |
| 6.3 Tối ưu và đóng gói | Số đo từ 1.2 và 6.2 | Tinh chỉnh ngưỡng và bộ đệm, đối chiếu với ngân sách mục 1, đóng gói NSIS/MSI và bản portable `.zip` | Bộ cài phát hành | Đạt ngân sách ở mục 1, chạy sạch trên máy Windows chưa cài Rust và Node |

## 9. Rủi ro và câu hỏi còn mở

| Mã | Vấn đề | Tác động | Xử lý |
| --- | --- | --- | --- |
| R1 | Exclusive fullscreen có thể thu ra khung đen | Mất tính năng ở chế độ này | Kiểm chứng ở Bước 0.1, nếu không đạt thì hướng dẫn dùng borderless |
| R2 | Game có thể không hiện tín hiệu khi mua hàng | Không tự động hóa được nhiệm vụ mua hàng | Khảo sát ở Bước 0.2, có phương án đánh dấu tay |
| R3 | Chưa có danh mục vật phẩm ngoài 317 loài | Vật phẩm lạ bị ghi là "chưa biết" | Cơ chế "chưa biết" kèm ảnh cắt ở Bước 3.3 cho phép bổ sung dần |
| R4 | Số dư kho lệch do vật phẩm bị tiêu hao mà app không thấy | Người dùng hiểu nhầm số liệu | Nhãn "ước tính", nút hiệu chỉnh, quét túi đồ ở bản sau |
| R5 | WebView2 chiếm RAM đáng kể khi mở giao diện | Vượt ngân sách RAM | Hủy cửa sổ khi đóng, giữ lõi chạy nền, đo ở Bước 0.1 |
| R6 | Cập nhật game làm đổi giao diện toast hoặc hộp thoại | Nhận diện sai | ROI và ngưỡng đặt trong tệp cấu hình, bộ ảnh baseline để hồi quy nhanh |
| R7 | Giấy phép tái sử dụng tài nguyên của MaaPetit | Hạn chế khi phát hành | Đã giảm: OCR dùng Tesseract (Apache 2.0), không dùng mô hình MaaPetit. Chỉ còn tham khảo ý tưởng kiến trúc và vị trí ROI, ROI đã đo lại trên bản tiếng Việt |
| R8 | Chính sách của game đối với công cụ đọc màn hình bên thứ ba | Ảnh hưởng tài khoản người dùng | Đọc điều khoản của game, ghi rõ trong tài liệu là ứng dụng chỉ đọc hình ảnh và không can thiệp |
