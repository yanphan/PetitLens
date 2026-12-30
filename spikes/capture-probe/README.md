# capture-probe (Phase 0 spike)

Throwaway tool that checks per-monitor Windows Graphics Capture (WGC) against the
display modes the game can run in, and measures what capture costs. It only reads
the screen and never sends input. Not part of the product workspace.

## Build

```powershell
cd spikes/capture-probe
cargo build --release
$probe = ".\target\release\capture-probe.exe"
```

## Commands

```powershell
& $probe monitors                      # monitors, adapter driving each one, HDR state
& $probe foreground --seconds 30       # executable behind the foreground window
& $probe capture --label NAME [--seconds 20] [--interval-ms 250] [--adapter N] [--format auto|sdr|hdr]
& $probe record --session NAME [--out DIR] [--seconds 600] [--interval-ms 150] [--game PetitPlanet.exe]
```

`record` follows the game window: it pauses while another window is in the foreground
and maps the toast ROI onto the game's client area, so windowed mode works too. Each time
a new, stable block of bright text appears in the ROI, it saves `NAME-NNN.png` (ROI only,
never the full screen) and appends a line to `labels.jsonl` with `"label": null`.
Re-running the same session continues the numbering.

`capture` prints a report and appends one JSON line to `out/results.jsonl`. It saves
`NAME-full-first.png`, `NAME-roi-first.png` and `NAME-roi-last.png` in `out/`.
`out/` is git-ignored because captures can contain personal information (UID, names).

## Scenario matrix

Run each scenario with the game in the foreground and the character moving, so
that the screen keeps changing. Start the command, then switch to the game within
the warm-up (about 3 s).

| Label | Game display mode | Windows HDR | Extra flags |
| --- | --- | --- | --- |
| `borderless-sdr` | Borderless / windowed fullscreen | Off | |
| `exclusive-sdr` | Exclusive fullscreen | Off | |
| `borderless-hdr` | Borderless | On | |
| `exclusive-hdr` | Exclusive fullscreen | On | |
| `borderless-sdr-nvidia` | Borderless | Off | `--adapter 1` |
| `borderless-sdr-no-limit` | Borderless | Off | `--no-min-update` |
| `borderless-sdr-burst` | Borderless | Off | `--interval-ms 90` |

What to check after each run:

- `black` close to `processed` means the mode cannot be captured (expected risk for exclusive fullscreen).
- `arrival_fps` close to `1000 / interval-ms` means MinUpdateInterval works.
- `NAME-roi-*.bmp` should show the item toast area without the mouse cursor and without
  the yellow border. In HDR, white text must not look washed out or clipped.
