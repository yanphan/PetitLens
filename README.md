# Petit Tracker

Ứng dụng desktop Windows thống kê vật phẩm nhặt được trong game bằng cách đọc màn hình thụ động. Không gửi phím hay chuột. Kế hoạch chi tiết: [docs/petit_tracker_architecture_plan_ver3.md](docs/petit_tracker_architecture_plan_ver3.md).

## Yêu cầu

- Windows 10 2004 trở lên (khuyến nghị Windows 11)
- Rust (toolchain MSVC), Visual Studio Build Tools với workload C++, Node.js, pnpm

## Lệnh thường dùng

```powershell
pnpm install
pnpm tauri dev                                   # chạy ứng dụng
node scripts/check-boundaries.mjs                # kiểm tra ranh giới phụ thuộc giữa các crate
cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --workspace
pwsh scripts/measure.ps1 -Name petit-tracker -Seconds 30   # đo CPU và RAM
```

## Cấu trúc

- `src/`: giao diện React 19 + TypeScript + Tailwind v4 + Zustand
- `src-tauri/crates/sys-capture`, `sys-ocr`: lớp hệ thống
- `src-tauri/crates/tracker-domain`: lõi nghiệp vụ thuần Rust
- `src-tauri/crates/tracker-storage`: SQLite WAL
- `src-tauri/crates/tracker-app`: điều phối vòng lặp
- `src-tauri/src`: vỏ Tauri mỏng
