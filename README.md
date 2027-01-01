# PetitLens

*Windows app that keeps fishing statistics for the Vietnamese client of Petit Planet by reading the game screen.*

Ứng dụng Windows thống kê câu cá cho Petit Planet bản tiếng Việt. App đọc thông báo câu được cá trên màn hình game, nhận ra loài cá rồi ghi lại: số cá theo ngày và theo lượt câu, loài, phẩm chất, số cá mỗi giờ và số Xu bán được.

## App làm gì và không làm gì

- Chỉ đọc hình của cửa sổ `PetitPlanet.exe` qua Windows Graphics Capture. Các cửa sổ khác và phần còn lại của màn hình không bị chụp.
- Không gửi phím hay thao tác chuột vào game, không đọc hay sửa bộ nhớ và file của game.
- Dữ liệu chỉ nằm trên máy, trong `%LOCALAPPDATA%\com.petitlens.app\` (SQLite).
- Chỉ kết nối mạng cho hai việc:
  - tải gói hình cá một lần sau khi cài (xem [Dữ liệu vật phẩm](#dữ-liệu-vật-phẩm));
  - hỏi GitHub có bản mới không, lúc mở app và 6 giờ một lần. Tắt được trong Cài đặt.

PetitLens là công cụ do người chơi tự làm, không liên quan và không được nhà phát hành Petit Planet bảo trợ. Tên, dữ liệu và hình ảnh trong game thuộc về chủ sở hữu của chúng.

## Tính năng

- **Hôm nay**: số cá, tiền (thấp nhất / trung bình / cao nhất), số cá mỗi giờ, thời gian câu, những con vừa câu được và biểu đồ theo giờ. Ngày chơi bắt đầu lúc 06:00.
- **Thống kê**: lượt tự động hiện tại, hôm nay, 7 ngày, 30 ngày, tháng này hoặc toàn bộ; xếp hạng loài, tỷ lệ phẩm chất, chu kỳ 24 giờ, từng con đã câu. Nghỉ hơn 5 phút thì app tính sang lượt tự động mới.
- **Lượt câu**: lượt bạn tự mở và tự kết thúc (ví dụ khi câu thuê cho người khác), có bản tóm tắt để sao chép gửi đi. Lượt chưa kết thúc sẽ tự đóng lúc 06:00.
- **Cách tính tiền**: bán cá sống, hoặc nấu Súp Cá Theo Mùa ở mức ×1,1, ×1,15 hay ×1,2.
- **Mini Overlay**: khung nhỏ luôn nổi trên game.
- Vẫn đếm khi đóng cửa sổ (app chạy dưới khay hệ thống) và khi game bị cửa sổ khác che.
- Tùy chọn chạy ngầm khi mở máy: app chỉ hiện biểu tượng ở khay và tự đếm khi mở game. Đóng cửa sổ thì giao diện được giải phóng khỏi bộ nhớ, app chạy ngầm chỉ tốn khoảng 20 MB RAM.

## Cài đặt

1. Tải bộ cài `PetitLens_<phiên bản>_x64-setup.exe` ở mục [Releases](../../releases) rồi chạy. Bộ cài cài cho riêng tài khoản Windows đang dùng, không cần quyền quản trị.
2. Bộ cài chưa có chữ ký số nên Windows có thể hiện "Windows đã bảo vệ máy tính của bạn". Bấm **Thông tin thêm** rồi **Vẫn chạy**.
3. Mở Petit Planet và câu cá như bình thường. App tự đếm mỗi khi có thông báo câu được cá.

Yêu cầu: Windows 10 bản 2004 trở lên hoặc Windows 11, 64-bit. Máy chưa có WebView2 thì bộ cài tự tải về.

App chạy tốt nhất khi game để chế độ Toàn màn hình (không viền) ở 1920×1080. Các độ phân giải khác được co giãn theo nhưng ít được thử hơn. UID chỉ đọc được ở chế độ Toàn màn hình.

Đóng cửa sổ thì app vẫn chạy dưới khay; muốn thoát hẳn thì chuột phải vào biểu tượng ở khay và chọn Thoát. Muốn app tự chạy ngầm mỗi lần mở máy thì bật **Chạy ngầm** trong Cài đặt.

## Cập nhật

Khi có bản mới, app hiện thông báo "Có bản mới" kèm danh sách thay đổi. Bấm **Cập nhật** thì app tải bộ cài mới, kiểm tra chữ ký, cài đè lên bản hiện tại rồi tự mở lại; bấm **Để sau** thì không có gì thay đổi. Dữ liệu câu cá vẫn giữ nguyên. Trong Cài đặt có nút **Kiểm tra cập nhật** và tùy chọn tắt tự kiểm tra.

App chỉ nhận bản cập nhật được ký bằng khóa của dự án và không nhận bản cũ hơn bản đang dùng.

Phát hành bản mới (dành cho người duy trì dự án):

1. Tăng `version` trong `src-tauri/tauri.conf.json` và `package.json`.
2. Trên GitHub, vào **Actions > Release > Run workflow**, ghi các thay đổi vào ô ghi chú rồi chạy. Workflow build và ký bộ cài, tạo chứng thực nguồn gốc build và đăng một bản nháp Release kèm `latest.json`.
3. Xem lại bản nháp rồi bấm **Publish**. Từ lúc đó các máy đã cài mới thấy bản cập nhật.

Workflow cần hai secret: `TAURI_SIGNING_PRIVATE_KEY` (nội dung file khóa tạo bằng `pnpm tauri signer generate`) và `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

## Build từ mã nguồn

Cần có:

- Windows 10 bản 2004 trở lên (nên dùng Windows 11)
- Rust (toolchain MSVC), Visual Studio Build Tools với workload C++ (có kèm CMake), Node.js, pnpm, git

`sys-ocr` liên kết tĩnh một bản build tối giản của Tesseract 5.5.1 và Leptonica 1.85.0 (không có thư viện đọc ảnh, công cụ huấn luyện, libarchive, libcurl hay OpenMP). Chỉ cần build một lần, mất khoảng 4 phút:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-tesseract.ps1   # -> src-tauri/vendor/tesseract (git bỏ qua)
```

Đặt biến `TESSERACT_DIR` nếu muốn dùng bản build ở chỗ khác. Mô hình tiếng Việt nằm ở `src-tauri/resources/tessdata/vie.traineddata` (tessdata_fast, giấy phép Apache 2.0).

```powershell
pnpm install
pnpm tauri dev      # chạy app
pnpm tauri build    # bộ cài nằm ở src-tauri/target/release/bundle/nsis/
```

Các lệnh kiểm tra khi phát triển (CI chạy bốn lệnh đầu):

```powershell
node scripts/check-boundaries.mjs                # kiểm tra phụ thuộc giữa các crate
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --workspace
pwsh scripts/measure.ps1 -Name petitlens -Seconds 30   # đo CPU và RAM của app đang chạy
cargo run --release --manifest-path src-tauri/Cargo.toml -p petitlens-app --example capture_cli -- --seconds 60   # đọc thông báo và UID từ game đang chạy
cargo run --release --manifest-path src-tauri/Cargo.toml -p petitlens-app --example ocr_eval -- DIR [TRUTH]       # chấm OCR trên ảnh thông báo đã lưu
cargo run --release --manifest-path src-tauri/Cargo.toml -p petitlens-app --example fishing_eval -- DIR [TRUTH]   # chấm bộ đếm cá trên chuỗi khung đã ghi
```

Ảnh và chuỗi khung mà hai công cụ `_eval` chấm là ảnh chụp màn hình, nên không đưa vào repo.

## Cấu trúc thư mục

- `src/`: giao diện (React 19, TypeScript, Tailwind v4, Zustand)
- `src-tauri/src`: lớp vỏ Tauri mỏng (cửa sổ, khay, IPC, giao thức hiển thị hình)
- `src-tauri/crates/sys-capture`: thu hình cửa sổ game bằng Windows Graphics Capture
- `src-tauri/crates/sys-ocr`: gọi Tesseract
- `src-tauri/crates/petitlens-domain`: lõi Rust thuần (vị trí thông báo, so khớp danh mục, đếm cá, tính tiền, ngày chơi)
- `src-tauri/crates/petitlens-storage`: SQLite (WAL)
- `src-tauri/crates/petitlens-app`: vòng lặp đếm cá, dữ liệu cho giao diện, cài gói hình
- `scripts/`: dựng danh mục và gói hình, build Tesseract, kiểm tra phụ thuộc giữa các crate, Worker phát gói hình

## Dữ liệu vật phẩm

`src-tauri/resources/catalog.json` được đưa vào repo và đóng kèm app. File gồm id, tên tiếng Việt, loại, phẩm chất, giá bán 1 sao và việc cá có nấu được Súp Cá Theo Mùa hay không. Khi khởi động, app nạp file này vào SQLite và chỉ nạp lại khi phiên bản danh mục thay đổi. Danh mục được tạo từ một bộ dữ liệu tiếng Việt không nằm trong repo:

```powershell
node scripts/build-catalog.mjs      # data-raw/ -> src-tauri/resources/catalog.json
node scripts/build-asset-pack.mjs   # data-raw/ -> dist-assets/images-v1.zip + src-tauri/resources/assets-pack.json
```

Hình vật phẩm không có trong Git và trong bộ cài. `build-asset-pack.mjs` đóng gói hình cá (khoảng 1,1 MB) và ghi phiên bản, kích thước, mã SHA-256 cùng link tải vào `src-tauri/resources/assets-pack.json`. Lần đầu mở, app tải gói này về (kèm header `X-Petit-Client`), kiểm tra SHA-256, giải nén vào `%LOCALAPPDATA%\com.petitlens.app\images-v<N>\` và hiển thị qua `http://petimg.localhost/images/...`. Không có gói hình thì app vẫn đếm bình thường và hiện biểu tượng cá đơn giản.

- Gói hình được phát từ một bucket R2 riêng tư qua Worker `scripts/assets-worker.js`. Worker chỉ trả file cho request có header của app. Cách deploy và đổi gói ghi ở đầu file đó và trong `scripts/wrangler.toml`.
- Đổi link tải: `node scripts/build-asset-pack.mjs --url https://.../images-v<N>.zip`, upload file zip lên đó rồi build lại app.
- Bản debug cài từ `dist-assets/images-v<N>.zip` nếu file có sẵn. Mọi bản build đều cài từ file zip chỉ định bằng biến `PETIT_ASSETS_ZIP`.

## Quy ước

- Code, comment, log, commit message, tên nhánh và tag viết bằng tiếng Anh. Giao diện và README viết bằng tiếng Việt.
- Chỉ `src/services/ipc.ts` gọi Tauri; phần còn lại của giao diện dùng qua file này.

## Giấy phép

Mã nguồn được phát hành theo [GNU General Public License v3.0 trở lên](LICENSE). Bạn được dùng, sửa và chia sẻ; nếu phát hành bản đã sửa thì phải công khai mã nguồn theo cùng giấy phép.

Giấy phép chỉ áp dụng cho mã nguồn trong repo này. Tên, dữ liệu và hình vật phẩm trong game thuộc về nhà phát hành Petit Planet và không nằm trong giấy phép. Mô hình Tesseract tiếng Việt đi kèm giữ giấy phép Apache 2.0 riêng (xem `src-tauri/resources/tessdata/`).
