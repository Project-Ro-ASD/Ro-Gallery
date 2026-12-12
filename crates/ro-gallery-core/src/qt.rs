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

    /// `window/geometry` (QRect); geçersizse `valid == false`.
    struct WindowRect {
        valid: bool,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    }

    unsafe extern "C++" {
        include!("ro-gallery-core/shim/qt_shim.h");

        /// Küçültülmüş, yönlendirmesi uygulanmış görsel.
        type ThumbImage;
        fn width(self: &ThumbImage) -> i32;
        fn height(self: &ThumbImage) -> i32;
        fn rgba(self: &ThumbImage) -> &[u8];

        fn oriented_size(path: &str) -> ImageSize;
        fn load_scaled(path: &str, max_side: i32) -> UniquePtr<ThumbImage>;
        fn update_settings(path: &str, data: &SettingsData) -> bool;
        fn read_window_rect(path: &str) -> WindowRect;
        fn write_window_rect(path: &str, x: i32, y: i32, w: i32, h: i32) -> bool;
        fn default_settings_path() -> String;

        fn init_qt();
        fn image_size(path: &str) -> ImageSize;
        fn read_settings(path: &str) -> SettingsData;
        fn write_settings(path: &str, data: &SettingsData) -> bool;
    }
}

pub use ffi::{ImageSize, SettingsData, ThumbImage, WindowRect};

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

/// EXIF yönlendirmesi uygulanmış görsel boyutu (görüntüleyici için); okunamazsa sıfırlar.
pub fn read_oriented_size(path: &str) -> (i32, i32) {
    let s = ffi::oriented_size(path);
    (s.width, s.height)
}

/// Görseli en uzun kenarı en çok `max_side` olacak biçimde okur (QImageReader ölçekli çözümü).
pub fn load_scaled(path: &str, max_side: i32) -> Option<cxx::UniquePtr<ThumbImage>> {
    let img = ffi::load_scaled(path, max_side);
    if img.is_null() {
        None
    } else {
        Some(img)
    }
}

/// `write_settings` gibi ama diğer anahtarları (pencere geometrisi) silmez.
pub fn update_settings(path: &str, data: &SettingsData) -> bool {
    ffi::update_settings(path, data)
}

/// Kayıtlı pencere dikdörtgeni `(x, y, genişlik, yükseklik)`; yoksa ya da eski biçimdeyse `None`.
pub fn read_window_rect(path: &str) -> Option<(i32, i32, i32, i32)> {
    let r = ffi::read_window_rect(path);
    r.valid.then_some((r.x, r.y, r.w, r.h))
}

/// Pencere dikdörtgenini `window/geometry` altına yazar.
pub fn write_window_rect(path: &str, x: i32, y: i32, w: i32, h: i32) -> bool {
    ffi::write_window_rect(path, x, y, w, h)
}

/// Kullanıcı ayar dosyasının yolu.
pub fn default_settings_path() -> String {
    ffi::default_settings_path()
}
