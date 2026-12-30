//! capture-probe: Phase 0 spike for Petit Tracker.
//!
//! Verifies that per-monitor Windows Graphics Capture works in each display mode
//! (SDR, HDR, borderless, exclusive fullscreen) and measures what it costs.
//! This is throwaway code: it favors clarity of measurements over structure.

mod bmp;
mod capture;
mod foreground;
mod monitors;
mod pixels;
mod sysinfo;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
capture-probe: Phase 0 capture spike

USAGE:
  capture-probe monitors
  capture-probe foreground [--seconds N]
  capture-probe capture [OPTIONS]

CAPTURE OPTIONS:
  --monitor N           Monitor index from `monitors` (default: primary)
  --adapter N           Create the D3D11 device on DXGI adapter N (default: system default)
  --seconds N           Run time in seconds (default: 20)
  --interval-ms N       Process at most one frame per N ms (default: 250)
  --format F            auto | sdr | hdr (default: auto, follows the monitor's HDR state)
  --no-min-update       Do not set MinUpdateInterval on the session
  --keep-border         Do not try to remove the yellow capture border
  --label TEXT          Scenario name stored with the results (e.g. borderless-sdr)
  --out DIR             Output directory (default: out)
";

fn main() -> ExitCode {
    sysinfo::enable_per_monitor_dpi();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("monitors") => monitors::print_monitors(),
        Some("foreground") => {
            let seconds = flag_value(&args, "--seconds").unwrap_or(30);
            foreground::watch(seconds)
        }
        Some("capture") => match parse_capture_options(&args) {
            Ok(options) => capture::run(&options),
            Err(message) => {
                eprintln!("{message}\n\n{USAGE}");
                return ExitCode::from(2);
            }
        },
        _ => {
            print!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatChoice {
    Auto,
    Sdr,
    Hdr,
}

#[derive(Debug)]
pub struct CaptureOptions {
    pub monitor: Option<usize>,
    pub adapter: Option<u32>,
    pub seconds: u64,
    pub interval_ms: u64,
    pub format: FormatChoice,
    pub min_update: bool,
    pub remove_border: bool,
    pub label: String,
    pub out_dir: PathBuf,
}

fn parse_capture_options(args: &[String]) -> Result<CaptureOptions, String> {
    let format = match string_value(args, "--format").as_deref() {
        None | Some("auto") => FormatChoice::Auto,
        Some("sdr") => FormatChoice::Sdr,
        Some("hdr") => FormatChoice::Hdr,
        Some(other) => return Err(format!("unknown --format value: {other}")),
    };
    Ok(CaptureOptions {
        monitor: flag_value(args, "--monitor"),
        adapter: flag_value(args, "--adapter"),
        seconds: flag_value(args, "--seconds").unwrap_or(20),
        interval_ms: flag_value(args, "--interval-ms").unwrap_or(250),
        format,
        min_update: !args.iter().any(|a| a == "--no-min-update"),
        remove_border: !args.iter().any(|a| a == "--keep-border"),
        label: string_value(args, "--label").unwrap_or_else(|| "unlabeled".to_owned()),
        out_dir: PathBuf::from(string_value(args, "--out").unwrap_or_else(|| "out".to_owned())),
    })
}

fn string_value(args: &[String], name: &str) -> Option<String> {
    let position = args.iter().position(|a| a == name)?;
    args.get(position + 1).cloned()
}

fn flag_value<T: std::str::FromStr>(args: &[String], name: &str) -> Option<T> {
    string_value(args, name)?.parse().ok()
}
