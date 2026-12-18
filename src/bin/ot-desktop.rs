#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
#[path = "../native.rs"]
mod native;
#[cfg(windows)]
fn main() {
    native::launch()
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Desktop requires Windows. Run ot --help for the CLI.")
}
