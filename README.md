# Petit Tracker

Windows desktop app that keeps fishing statistics for the Vietnamese client of Petit Planet. It reads the "caught a fish" toast from the game window, recognises the fish, and keeps count: fish per day and per lượt câu (fishing run), species, quality, fish per hour and the coins the catch is worth.

Ứng dụng Windows thống kê câu cá cho Petit Planet bản tiếng Việt. App đọc thông báo câu được cá trên màn hình game, nhận ra loài cá rồi đếm: số cá theo ngày và theo lượt câu, loài, phẩm chất, số cá mỗi giờ và số Xu bán được.

## What it does and does not do

- Reads pixels of the `PetitPlanet.exe` window only, through Windows Graphics Capture. Other windows and the rest of the screen are not captured.
- Never sends keyboard or mouse input to the game and never reads or changes game memory or files.
- Keeps all data on the computer, in `%LOCALAPPDATA%\com.pettracker.app\` (SQLite).
- Goes online once, to download the fish icon pack after install (see [Item data](#item-data)).

Petit Tracker is a fan-made tool. It is not affiliated with or endorsed by the makers of Petit Planet. Game names, item data and images belong to their owners.

## Features

- **Hôm nay**: today's fish, coins (min / average / max), fish per hour, fishing time, the latest catches and an hourly chart. The play day starts at 06:00.
- **Thống kê**: the current automatic lượt, today, 7 / 30 days, this month or everything; species ranking, quality split, 24-hour cycle, every catch. An automatic lượt ends after a 5-minute break.
- **Lượt câu**: fishing runs you open and end yourself (for example when fishing for someone else), with a summary to copy and send.
- **Tiền**: sell raw, or cook Súp Cá Theo Mùa at ×1.1, ×1.15 or ×1.2.
- **Mini Overlay**: a small always-on-top panel over the game.
- Keeps counting from the tray when the window is closed, and while the game is behind other windows.

Best results with the game in borderless full screen at 1920×1080; other sizes are scaled but less tested. The UID is read in full screen only.

## Build from source

Requirements:

- Windows 10 2004 or later (Windows 11 recommended)
- Rust (MSVC toolchain), Visual Studio Build Tools with the C++ workload (includes CMake), Node.js, pnpm, git

`sys-ocr` links a minimal static build of Tesseract 5.5.1 and Leptonica 1.85.0 (no image codecs, training tools, libarchive, libcurl or OpenMP). Build it once, about 4 minutes:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-tesseract.ps1   # -> src-tauri/vendor/tesseract (git-ignored)
```

Set `TESSERACT_DIR` to use a build elsewhere. The Vietnamese model is `src-tauri/resources/tessdata/vie.traineddata` (tessdata_fast, Apache 2.0).

```powershell
pnpm install
pnpm tauri dev      # run the app
pnpm tauri build    # installer in src-tauri/target/release/bundle/nsis/
```

Development checks (CI runs the first four):

```powershell
node scripts/check-boundaries.mjs                # dependency boundaries between crates
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --workspace
pwsh scripts/measure.ps1 -Name petit-tracker -Seconds 30   # CPU and RAM of a running app
cargo run --release --manifest-path src-tauri/Cargo.toml -p tracker-app --example capture_cli -- --seconds 60   # read toasts and the UID from the running game
cargo run --release --manifest-path src-tauri/Cargo.toml -p tracker-app --example ocr_eval -- DIR [TRUTH]       # score toast OCR on saved crops
cargo run --release --manifest-path src-tauri/Cargo.toml -p tracker-app --example fishing_eval -- DIR [TRUTH]   # score the catch counter on recorded toast sequences
```

The crops and sequences the two `_eval` tools score are screen captures and stay outside the repository.

## Layout

- `src/`: UI (React 19, TypeScript, Tailwind v4, Zustand)
- `src-tauri/src`: thin Tauri shell (windows, tray, IPC, image protocol)
- `src-tauri/crates/sys-capture`: Windows Graphics Capture of the game window
- `src-tauri/crates/sys-ocr`: Tesseract bindings
- `src-tauri/crates/tracker-domain`: pure Rust core (toast layout, catalog matching, catch counting, pricing, play day)
- `src-tauri/crates/tracker-storage`: SQLite (WAL)
- `src-tauri/crates/tracker-app`: live loop, views, image pack installer
- `scripts/`: catalog and image pack builders, Tesseract build, crate boundary check

## Item data

`src-tauri/resources/catalog.json` is committed and bundled: item ids, Vietnamese names, categories, quality, 1-star sell price and whether a fish goes into Súp Cá Theo Mùa. On startup the app loads it into SQLite, and reloads it only when its version changes. It is built from a Vietnamese dataset that is not in this repository:

```powershell
node scripts/build-catalog.mjs      # data-raw/ -> src-tauri/resources/catalog.json
node scripts/build-asset-pack.mjs   # data-raw/ -> dist-assets/images-v1.zip + src-tauri/resources/assets-pack.json
```

Item icons are not in Git or in the installer. `build-asset-pack.mjs` packs the fish icons (about 1.1 MB) and pins the pack's version, size, SHA-256 and URL in `src-tauri/resources/assets-pack.json`. On first start the app downloads it (sending an `X-Petit-Client` header), checks the SHA-256, extracts it to `%LOCALAPPDATA%\com.pettracker.app\images-v<N>\` and shows it as `http://petimg.localhost/images/...`. Without the pack the app still counts and shows a plain fish glyph.

- Set the host: `node scripts/build-asset-pack.mjs --url https://.../images-v1.zip`, then upload the zip there.
- Debug builds install from `dist-assets/images-v<N>.zip` when it exists; any build installs from the zip named by `PETIT_ASSETS_ZIP`.
- `scripts/assets-worker.js` is a Cloudflare Worker that serves the pack from a private R2 bucket only to requests carrying the app's header.

## Conventions

- Code, comments, logs, commit messages, branch and tag names are in English; UI text is Vietnamese.
- Only `src/services/ipc.ts` talks to Tauri; the rest of the UI imports from it.

## License

The source code is licensed under the [GNU General Public License v3.0 or later](LICENSE). You may use, change and share it; if you distribute a changed version, you must publish its source under the same license.

The license covers the code in this repository only. Game names, item facts and item images belong to the makers of Petit Planet and are not licensed here. The bundled Vietnamese Tesseract model keeps its own Apache 2.0 license (see `src-tauri/resources/tessdata/`).
