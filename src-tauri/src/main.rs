#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod notch;

#[cfg(windows)]
mod desktop;

#[cfg(windows)]
mod tasks;

#[cfg(windows)]
mod media;

#[cfg(windows)]
mod volume;

#[cfg(windows)]
mod weather;

#[cfg(windows)]
fn main() {
    notch::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("To-Do Notch requires Windows.");
}
