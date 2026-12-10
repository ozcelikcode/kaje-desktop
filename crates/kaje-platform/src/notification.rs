//! Windows sistem bildirimleri.

#[cfg(windows)]
pub fn show_bulletin(message: &str) -> Result<(), String> {
    use tauri_winrt_notification::Toast;

    // Dağıtım taşınabilir ZIP olduğu için kayıtlı bir AppUserModelID yok.
    Toast::new(Toast::POWERSHELL_APP_ID)
        .title("Kaje Desktop")
        .text1(message)
        .show()
        .map_err(|error| error.to_string())
}
