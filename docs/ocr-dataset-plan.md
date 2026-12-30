# Kế hoạch thu bộ ảnh toast cho OCR tiếng Việt

Mục đích: có một bộ ảnh toast thật, có nhãn, để so sánh các hướng OCR (Windows OCR, Tesseract `vie`, mô hình MaaPetit + so khớp bỏ dấu). Nếu phải tự huấn luyện, bộ này dùng tiếp làm tập kiểm thử.

Nguồn tên để đối chiếu: dữ liệu đã thu ở `D:\Code\Projects\Personal\collection_data\data\petit_planet_vi` (lấy từ gamesdb.gg). Dữ liệu này chỉ dùng trên máy để gán nhãn và tra cứu. Việc đóng gói danh mục vào app vẫn là quyết định riêng, chưa chốt.

## 1. Phân tích danh mục

- Toàn bộ danh mục có 4,097 tên. **Không có hai tên nào trùng nhau sau khi bỏ dấu.** Vì vậy so khớp bỏ dấu (hướng C) không bị mơ hồ khi OCR đọc đúng phần chữ cái.
- Rủi ro thật nằm ở các cặp tên chỉ lệch nhau 1–2 ký tự sau khi bỏ dấu. Với nhóm vật phẩm dễ lấy, các cặp đáng chú ý gồm:
  - `Thạch Anh` (quặng) và `Thanh Anh` (hoa): lệch 1 ký tự
  - `Cỏ Dại` và `Cúc Dại`
  - Các biến thể màu: `Bách Hợp Trắng / Vàng / Xanh`, `Cúc Dại Trắng / Vàng / Xanh`, `Hoa Chuông Trắng / Vàng / Xanh`, `Hoa Mười Giờ Trắng / Tím / Vàng`
  - `Nấm Hương` và `Cá Hương`
- Hai toast đã chụp ở Giai đoạn 0 đều thuộc nhóm "Nguyên Liệu": `Hoa Hướng Dương Vàng` (52004) và `Thảo Đường Hoàng Đế Tím` (52010).

## 2. Mục tiêu bộ ảnh

| Tiêu chí | Mục tiêu |
| --- | --- |
| Tổng số toast | 40 đến 60 (tối thiểu 30) |
| Số tên khác nhau | Từ 25 trở lên |
| Tên có chữ ngoài từ điển MaaPetit (`ả ế ớ ờ ữ ạ`...) | Ít nhất 10 tên |
| Cặp dễ nhầm ở mục 1 | Có cả hai vế cho ít nhất 3 cặp |
| Toast xếp chồng (3–4 dòng cùng lúc) | Ít nhất 5 lần |
| Cùng một món nhặt 2 lần liên tiếp | Ít nhất 3 lần |
| Nền khác nhau | Cỏ sáng, cát bãi biển, gần nước, tuyết, và trời tối nếu có |

## 3. Danh sách vật phẩm ưu tiên

Đây là danh sách mong muốn, không bắt buộc đủ. Gặp món nào thì nhặt món đó. Cột "Độ khó" là số ký tự nằm ngoài từ điển của mô hình MaaPetit: càng cao thì càng thử thách OCR.

### Phiên A: hoa dại và nấm (dễ nhất, ưu tiên cao nhất)

| Vật phẩm | ID | Độ khó | Ghi chú |
| --- | --- | --- | --- |
| Dạ Yến Thảo Trắng / Đỏ / Tím | 52073 / 52076 / 52079 | 4 / 4 / 3 | Nhiều dấu nhất trong nhóm hoa |
| Thảo Đường Hoàng Đế Tím / Trắng / Đỏ | 52010 / 52013 / 52016 | 3 / 4 / 4 | Tên dài |
| Thược Dược Nhỏ Vàng / Cam / Xanh | 50207 / 50209 / 52055 | 3 | Có dấu hỏi |
| Hoa Mười Giờ Trắng / Tím / Vàng | 52037 / 52040 / 52043 | 2–3 | Cặp dễ nhầm theo màu |
| Hoa Hướng Dương Đỏ / Vàng / Lục | 52001 / 52004 / 52007 | 1–2 | |
| Huệ Tây Cam / Đỏ / Trắng | 52019 / 52022 / 52025 | 1–2 | Tên ngắn |
| Chuối Hoa Cam / Vàng / Đỏ | 52028 / 52031 / 52034 | 1–2 | |
| Cúc Dại Trắng / Vàng / Xanh | 50199 / 50203 / 50306 | 1–2 | Cặp dễ nhầm với `Cỏ Dại` |
| Cỏ Dại | 50000 | 2 | Có dấu hỏi |
| Bách Hợp Trắng / Vàng / Xanh | 50195 / 50197 / 50304 | 1–2 | |
| Nguyệt Quý Hồng / Lam / Xanh | 50201 / 50205 / 50308 | 1 | |
| Thanh Anh Lam / Tím / Trắng | 52046 / 52049 / 52052 | 0–1 | Cặp dễ nhầm với `Thạch Anh` |
| Nấm Hương / Kim Châm / Bào Ngư / Đùi Gà | 50130 / 50131 / 50132 / 50138 | 1 | |
| Violet / Hoa Chuông các màu | 502xx, 520xx | 0–1 | Mẫu dễ, làm mốc so sánh |

### Phiên B: cây cối, đá, quặng

| Vật phẩm | ID | Độ khó | Ghi chú |
| --- | --- | --- | --- |
| Mảnh Gỗ Vỡ | 30104 | 3 | Có 3 dấu hỏi/ngã |
| Gỗ Thô / Gỗ Ngân Hạnh / Gỗ Tuyết Tùng | 30108 / 30106 / 30107 | 1–2 | Đốn cây |
| Cành Cây / Nhựa Cây | 30103 / 30031 | 0–1 | |
| Tre / Măng Tre | 30109 / 30268 | 0 | Tên rất ngắn: kiểm tra cắt dòng |
| Đá Vụn / Đất Sét | 30128 / 30133 | 1 | |
| Thạch Anh / Quặng Sắt | 30129 / 30130 | 1–2 | `Thạch Anh` là vế còn lại của cặp với `Thanh Anh` |

Cần quan sát thêm: khi đốn cây hoặc đập đá rơi ra nhiều món cùng lúc, toast có hiện số lượng (ví dụ `x3`) hay hiện nhiều dòng riêng. Đây là thông tin cần cho logic đếm.

### Phiên C: bờ biển (tùy chọn)

| Vật phẩm | ID | Độ khó | Ghi chú |
| --- | --- | --- | --- |
| Vỏ Sò Vỡ | 30050 | 2 | Có dấu ngã |
| Nhánh San Hô | 30051 | 0 | |
| Sinh vật ven biển bất kỳ | 430xx | | Nền cát sáng là ca khó cho chữ trắng |

Cá và côn trùng: không cần săn riêng. Bắt được con nào thì cứ giữ lại.

## 4. Cách thu

Lệnh cho từng phiên (chạy trong PowerShell, từ thư mục dự án):

```powershell
cd spikes\capture-probe
$probe = ".\target\release\capture-probe.exe"
$out = "D:\Code\Projects\Personal\collection_data\toasts"

& $probe record --session a-flowers --out $out      # Phiên A
& $probe record --session b-wood-stone --out $out   # Phiên B
& $probe record --session c-beach --out $out        # Phiên C
& $probe record --session w-windowed --out $out     # Phiên Cửa Sổ
```

Mỗi lệnh chạy tối đa 10 phút, dừng sớm bằng Ctrl+C. Công cụ tự tạm dừng khi game không ở tiền cảnh, nên có thể chạy lệnh rồi mới chuyển sang game. Mỗi lần lưu ảnh, PowerShell in một dòng `saved #NNN`. Chạy lại cùng tên phiên thì ảnh được đánh số tiếp, không ghi đè.


- Mỗi phiên là một lần chạy công cụ, khoảng 5 phút. Game để ở **Toàn Màn Hình Không Viền**.
- Công cụ tự lưu ảnh vùng toast mỗi khi có dòng chữ sáng mới xuất hiện. Người chơi không phải bấm gì.
- Trong mỗi phiên:
  1. Nhặt từng món một, cách nhau vài giây, để có toast đơn.
  2. Vài lần nhặt dồn 3–4 món thật nhanh, để có toast xếp chồng.
  3. Vài lần nhặt cùng một món hai lần liên tiếp.
  4. Đổi chỗ đứng để nền phía sau toast thay đổi.
- Thêm 1 phiên ngắn ở chế độ **Cửa Sổ** (khoảng 10 toast), để có dữ liệu kiểm tra việc quy đổi ROI theo cửa sổ.

## 5. Lưu trữ và gán nhãn

- Ảnh lưu ở `D:\Code\Projects\Personal\collection_data\toasts\<phiên>\`, nằm ngoài repo. Không đưa vào git.
- Mỗi ảnh có một dòng tương ứng trong `labels.jsonl` (tên file, chế độ hiển thị, nhãn). Nhãn được đề xuất tự động bằng cách so khớp với danh mục, sau đó người chơi duyệt lại.
- Ảnh toàn màn hình (có UID) không được lưu trong bộ này. Chỉ lưu vùng toast.
