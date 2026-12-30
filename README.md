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

## Conventions

- Code, comments, logs, commit messages, branch and tag names are in English.
- User-facing UI text lives in locale files, never hard-coded in components.
