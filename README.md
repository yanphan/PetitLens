# PetitLens

*Windows app that keeps fishing statistics for the Vietnamese client of Petit Planet by reading the game screen.*

Ứng dụng Windows thống kê câu cá cho Petit Planet bản tiếng Việt. App đọc thông báo câu được cá trên màn hình game, nhận ra loài cá rồi ghi lại: số cá theo ngày và theo lượt câu, loài, phẩm chất, số cá mỗi giờ và số Xu bán được.

## App làm gì và không làm gì

- Chỉ đọc hình của cửa sổ game. Các cửa sổ khác và phần còn lại của màn hình không bị chụp.
- Không bấm phím hay chuột thay bạn, không đọc hay sửa bộ nhớ và file của game.
- Dữ liệu chỉ nằm trên máy bạn, trong `%LOCALAPPDATA%\com.petitlens.app\`.
- Chỉ dùng mạng để tải hình cá một lần sau khi cài (khoảng 1 MB) và để kiểm tra bản mới. Tắt được kiểm tra bản mới trong Cài đặt.

PetitLens là công cụ do người chơi tự làm, không liên quan và không được nhà phát hành Petit Planet bảo trợ. Tên, dữ liệu và hình ảnh trong game thuộc về chủ sở hữu của chúng.

## Tính năng

- **Hôm nay**: số cá, tiền (thấp nhất / trung bình / cao nhất), số cá mỗi giờ, thời gian câu, những con vừa câu được và biểu đồ theo giờ. Ngày chơi bắt đầu lúc 06:00.
- **Thống kê**: lượt hiện tại, hôm nay, 7 ngày, 30 ngày, tháng này hoặc toàn bộ; xếp hạng loài, tỷ lệ phẩm chất, chu kỳ 24 giờ, từng con đã câu. Nghỉ hơn 5 phút thì app tính sang lượt mới.
- **Lượt câu**: lượt bạn tự mở và tự kết thúc (ví dụ khi câu thuê cho người khác), có bản tóm tắt để sao chép gửi đi. Lượt chưa kết thúc sẽ tự đóng lúc 06:00.
- **Cách tính tiền**: bán cá sống, hoặc nấu Súp Cá Theo Mùa ở cấp ×1,1, ×1,15 hay ×1,2.
- **Mini Overlay**: khung nhỏ luôn nổi trên game.
- **Chạy ngầm**: tùy chọn tự chạy khi mở máy, chỉ hiện biểu tượng ở khay và tự đếm khi mở game.
- Xóa được từng con cá, từng lượt hoặc toàn bộ dữ liệu.

## Cài đặt

1. Tải bộ cài `PetitLens_<phiên bản>_x64-setup.exe` ở mục [Releases](../../releases) rồi chạy. Không cần quyền quản trị.
2. Bộ cài chưa có chữ ký số nên Windows có thể hiện "Windows đã bảo vệ máy tính của bạn". Bấm **Thông tin thêm** rồi **Vẫn chạy**.
3. Mở Petit Planet và câu cá như bình thường. App tự đếm mỗi khi có thông báo câu được cá.

Yêu cầu: Windows 10 bản 2004 trở lên hoặc Windows 11, 64-bit.

App chạy tốt nhất khi game để chế độ Toàn màn hình ở 1920×1080. Độ phân giải khác vẫn dùng được nhưng ít được thử hơn. UID chỉ đọc được ở chế độ Toàn màn hình.

Đóng cửa sổ thì app vẫn chạy ở khay hệ thống (góc phải thanh tác vụ). Muốn thoát hẳn, chuột phải vào biểu tượng ở khay và chọn **Thoát**.

## Cập nhật

Khi có bản mới, app hiện thông báo kèm danh sách thay đổi. Bấm **Cập nhật** thì app tự tải, cài và mở lại; bấm **Để sau** thì không có gì thay đổi. Dữ liệu câu cá vẫn giữ nguyên. App chỉ nhận bản cập nhật được ký bằng khóa của dự án.

## Kiểm tra bộ cài

Mỗi bộ cài trong Releases được GitHub Actions build từ mã nguồn của repo này và có chứng thực nguồn gốc. Muốn kiểm tra, cài [GitHub CLI](https://cli.github.com) rồi chạy:

```powershell
gh attestation verify PetitLens_<phiên bản>_x64-setup.exe --repo yanphan/PetitLens
```

## Đóng góp

Cách build từ mã nguồn, cấu trúc thư mục và cách phát hành bản mới nằm trong [CONTRIBUTING.md](CONTRIBUTING.md).

## Giấy phép

Mã nguồn được phát hành theo [GNU General Public License v3.0 trở lên](LICENSE). Bạn được dùng, sửa và chia sẻ; nếu phát hành bản đã sửa thì phải công khai mã nguồn theo cùng giấy phép.

Giấy phép chỉ áp dụng cho mã nguồn trong repo này. Tên, dữ liệu và hình vật phẩm trong game thuộc về nhà phát hành Petit Planet và không nằm trong giấy phép. Mô hình Tesseract tiếng Việt đi kèm giữ giấy phép Apache 2.0 riêng (xem `src-tauri/resources/tessdata/`).
