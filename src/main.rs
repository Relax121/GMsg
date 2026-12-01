#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod core;
#[cfg(windows)]
mod native;

#[cfg(windows)]
fn main() {
    std::process::exit(native::run());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Glance Notify requires Windows 11.");
}
