# Đóng góp cho PetitLens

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

`src-tauri/resources/catalog.json` (tên, loại, phẩm chất, giá bán 1 sao, có nấu súp được không) nằm trong repo và đóng kèm app. File này được tạo từ một bộ dữ liệu tiếng Việt không nằm trong repo:

```powershell
node scripts/build-catalog.mjs      # data-raw/ -> src-tauri/resources/catalog.json
```

Hình cá không nằm trong repo hay bộ cài. App tải gói hình về một lần, kiểm tra mã SHA-256 rồi giải nén vào thư mục dữ liệu. Thông tin gói (phiên bản, kích thước, mã băm, link tải) nằm trong `src-tauri/resources/assets-pack.json`. Cách tạo gói mới, upload và deploy Worker phát gói ghi ở đầu file `scripts/assets-worker.js`. Khi phát triển, đặt biến `PETIT_ASSETS_ZIP` trỏ tới một file zip có sẵn để khỏi phải tải.

## Phát hành bản mới

1. Tăng `version` trong `src-tauri/tauri.conf.json` và `package.json`.
2. Thêm mục `## <phiên bản>` vào đầu `CHANGELOG.md`, liệt kê các thay đổi. Mục này thành phần "Có gì mới" trên trang Release và trong hộp thoại cập nhật của app.
3. Trên GitHub, vào **Actions > Release > Run workflow** rồi chạy. Workflow build và ký bộ cài, tạo chứng thực nguồn gốc build và đăng một bản nháp Release kèm `latest.json`.
4. Xem lại bản nháp rồi bấm **Publish**. Từ lúc đó các máy đã cài mới thấy bản cập nhật.

Workflow cần hai secret: `TAURI_SIGNING_PRIVATE_KEY` (nội dung file khóa tạo bằng `pnpm tauri signer generate`) và `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

## Quy ước

- Code, comment, log, commit message, tên nhánh và tag viết bằng tiếng Anh. Giao diện, README và tài liệu này viết bằng tiếng Việt.
- Chỉ `src/services/ipc.ts` gọi Tauri; phần còn lại của giao diện dùng qua file này.
