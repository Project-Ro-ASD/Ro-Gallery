//! Qt ince kabuğunun cxx köprüsü. Qt'nin yetkili kaldığı iki iş burada toplanır:
//! görsel boyutu (`QImageReader`) ve `ro-gallery.ini` okuma/yazma (`QSettings`).

#![allow(unsafe_code)] // cxx köprüsünün ürettiği kod; elle yazılmış unsafe yoktur.

#[cxx::bridge(namespace = "ro")]
mod ffi {
    /// Görsel boyutu; okunamazsa sıfırlar.
    struct ImageSize {
        width: i32,
        height: i32,
    }

    /// `ro-gallery.ini` içinden okunan değerler (src/settings.cpp ile aynı anahtarlar).
    struct SettingsData {
        folders: Vec<String>,
        favorites: Vec<String>,
        deleted: Vec<String>,
        row_height: i32,
        grouping: String,
    }

    unsafe extern "C++" {
        include!("ro-gallery-core/shim/qt_shim.h");

        fn init_qt();
        fn image_size(path: &str) -> ImageSize;
        fn read_settings(path: &str) -> SettingsData;
        fn write_settings(path: &str, data: &SettingsData) -> bool;
    }
}

pub use ffi::{ImageSize, SettingsData};

/// Qt çekirdek uygulamasını bir kez başlatır; eklentiler bundan sonra yüklenir.
pub fn init() {
    ffi::init_qt();
}

/// Görsel boyutu (otomatik döndürme açık). Okunamayan boyut sıfır (ya da eksi) gelir.
pub fn read_image_size(path: &str) -> (i32, i32) {
    let s = ffi::image_size(path);
    (s.width, s.height)
}

/// Ayar dosyasını Qt ile okur. Var olmayan dosya boş ayar demektir.
pub fn read_settings(path: &str) -> SettingsData {
    ffi::read_settings(path)
}

/// Ayarları Qt ile yazar. Yazılamadıysa `false`.
pub fn write_settings(path: &str, data: &SettingsData) -> bool {
    ffi::write_settings(path, data)
}
