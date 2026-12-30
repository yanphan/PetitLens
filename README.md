# Petit Tracker

Windows desktop app that records in-game item pickups by passively reading the screen. It never sends keyboard or mouse input. The design plan (Vietnamese) is in [docs/petit_tracker_architecture_plan_ver3.md](docs/petit_tracker_architecture_plan_ver3.md).

## Requirements

- Windows 10 2004 or later (Windows 11 recommended)
- Rust (MSVC toolchain), Visual Studio Build Tools with the C++ workload, Node.js, pnpm

## Common commands

```powershell
pnpm install
pnpm tauri dev                                   # run the app
node scripts/check-boundaries.mjs                # check dependency boundaries between crates
cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --workspace
pwsh scripts/measure.ps1 -Name petit-tracker -Seconds 30   # measure CPU and RAM
```

## Layout

- `src/`: UI (React 19 + TypeScript + Tailwind v4 + Zustand)
- `src-tauri/crates/sys-capture`, `sys-ocr`: system layer
- `src-tauri/crates/tracker-domain`: pure Rust domain core
- `src-tauri/crates/tracker-storage`: SQLite WAL
- `src-tauri/crates/tracker-app`: orchestration loop
- `src-tauri/src`: thin Tauri shell

## Item data

The raw dataset (`petit_planet_vi_dataset_ver1.zip`: 29 JSON files and 4,777 WebP images) is not in Git. Unzip it into `data-raw/`, then:

```powershell
node scripts/build-catalog.mjs      # -> src-tauri/resources/catalog.json (committed, bundled with the app)
node scripts/build-asset-pack.mjs   # -> dist-assets/images-v1.zip + assets-manifest.json (uploaded as a release asset)
```

On startup the app loads `catalog.json` into the `items` table, and reloads it only when the catalog version stored in `app_settings` changes. Item icons are not bundled: the app will download the image pack after install.

## Conventions

- Code, comments, logs, commit messages, branch and tag names are in English.
- User-facing UI text lives in locale files, never hard-coded in components.
