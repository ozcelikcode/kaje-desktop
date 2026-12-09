#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

slint::include_modules!();

fn main() -> ExitCode {
    if let Err(error) = AppWindow::new().and_then(|window| window.run()) {
        eprintln!("Kaje Desktop penceresi çalıştırılamadı: {error}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}
