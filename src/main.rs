//! Fenestra's program: opens the main window, or connects at once with `--connect <name>`.

#![cfg_attr(windows, windows_subsystem = "windows")]

use fenestra::{platform, ui};

fn main() {
    let options = ui::Options::parse(std::env::args().skip(1));
    if let Err(error) = ui::run(options) {
        platform::error_box("Fenestra", &format!("Fenestra konnte nicht starten:\n\n{error}"));
        std::process::exit(1);
    }
}
