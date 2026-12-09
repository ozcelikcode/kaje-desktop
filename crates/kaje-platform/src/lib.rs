//! İşletim sistemine bağlı Kaje Desktop işlevleri.

mod settings;
pub use settings::{
    Settings, SettingsError, TagCaseSetting, config_dir, default_output_path, write_atomic,
};

/// Geçerli kullanıcının adını işletim sisteminin ortam değişkeninden okur.
pub fn current_user_display_name() -> Option<String> {
    let variable = if cfg!(windows) { "USERNAME" } else { "USER" };
    std::env::var(variable).ok()
}

#[cfg(test)]
mod user_tests {
    use super::current_user_display_name;

    #[test]
    fn reads_the_platform_user_environment_variable() {
        let name = if cfg!(windows) { "USERNAME" } else { "USER" };
        let expected = std::env::var_os(name).and_then(|value| value.into_string().ok());

        assert_eq!(current_user_display_name(), expected);
    }
}

#[cfg(test)]
mod tests;
