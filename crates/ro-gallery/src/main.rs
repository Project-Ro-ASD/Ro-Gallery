//! Ro-Gallery. Arayüzsüz eşlik komutları `ro-gallery-core` içindedir; geri kalanı cxx-qt + QML arayüzüdür.

mod app;
mod fmt;
mod gallery;
mod i18n;
mod layout;
mod options;
mod pool;
mod settings;
mod state;
mod thumbs;

use std::process::ExitCode;

fn main() -> ExitCode {
    // Geçersiz UTF-8 içeren argümanlar Qt'nin yaptığı gibi değiştirme karakteriyle okunur.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    if let Some(code) = ro_gallery_core::cli::run(&args) {
        return ExitCode::from(u8::try_from(code).unwrap_or(1));
    }
    match options::parse(&args) {
        options::Parsed::Exit(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        options::Parsed::Run(opts) => {
            let code = app::run(opts);
            ExitCode::from(u8::try_from(code).unwrap_or(1))
        }
    }
}
