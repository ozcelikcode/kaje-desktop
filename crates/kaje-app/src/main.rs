#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

use slint::ComponentHandle;

slint::include_modules!();

mod actions;
mod ranking_view;
mod repo;
mod search;
mod state;

#[cfg(test)]
mod tests;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .select()?;
    let window = AppWindow::new()?;
    let _clock = actions::bind(&window)?;
    let repository = repo::bind(&window)?;
    let _search = search::bind(&window, repository.revealer())?;
    window.run()?;
    Ok(())
}

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("Kaje Desktop penceresi çalıştırılamadı: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
