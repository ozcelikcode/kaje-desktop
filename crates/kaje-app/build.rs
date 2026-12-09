fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS")? == "windows" {
        const ICON: &str = "../../packaging/windows/kaje.ico";
        println!("cargo:rerun-if-changed={ICON}");
        winresource::WindowsResource::new()
            .set("ProductName", "Kaje Desktop")
            .set("CompanyName", "")
            .set("FileDescription", "KJ sıralama ve arama")
            .set("OriginalFilename", "kaje-desktop.exe")
            .set_icon(ICON)
            .compile_for("kaje-desktop")
            .map_err(|error| {
                std::io::Error::other(format!("Windows kaynakları gömülemedi: {error}"))
            })?;
    }
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config)?;
    Ok(())
}
