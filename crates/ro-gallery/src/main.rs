//! Ro-Gallery. Aşama 1: yalnızca arayüzsüz eşlik komutları; arayüz Aşama 2'de taşınacak.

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
    eprintln!("ro-gallery: arayüz henüz Rust'a taşınmadı (Aşama 2); eşlik komutları: --dump-library, --dump-settings, --exif-date, --is-image");
    ExitCode::from(2)
}
