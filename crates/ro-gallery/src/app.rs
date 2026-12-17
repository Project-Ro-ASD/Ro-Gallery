//! Uygulama başlatma: QApplication (C++ kabuğu), QML motoru ve olay döngüsü.

use crate::options::{self, Options, VERSION};
use cxx_qt_lib::{QQmlApplicationEngine, QString, QUrl};
use ro_gallery_core::i18n::Lang;

#[cxx::bridge(namespace = "ro_gui")]
mod ffi {
    unsafe extern "C++" {
        include!("ro-gallery/shim/app.h");

        type AppHost;
        fn create_app(
            args: &Vec<String>,
            version: &str,
            display_name: &str,
            unique: bool,
        ) -> UniquePtr<AppHost>;
        fn exec(self: Pin<&mut AppHost>) -> i32;
        fn is_secondary(self: &AppHost) -> bool;
        fn trim_memory();
    }
}

const QML_MAIN: &str = "qrc:/qt/qml/org/roasd/RoGallery/qml/Main.qml";
const RO_THEME_QML: &str = "/usr/share/ro-theme/qml";

/// Boştaki yığın belleğini işletim sistemine geri verir.
pub fn trim_memory() {
    ffi::trim_memory();
}

/// Arayüzü açar ve olay döngüsü bitince çıkış kodunu verir.
pub fn run(opts: Options) -> i32 {
    let mut args: Vec<String> = vec!["ro-gallery".to_owned()];
    args.extend(
        std::env::args_os()
            .skip(1)
            .map(|a| a.to_string_lossy().into_owned()),
    );
    options::set_global(opts.clone());

    // Tek örnek: ikinci başlatma çalışan pencereyi öne getirip çıkar. Sınama ve ölçüm kipleri
    // (ekran görüntüsü, kaydırma ölçümü) her zaman kendi örneğini açar.
    let unique = opts.screenshot.is_none() && opts.viewer_shot.is_none() && !opts.bench_scroll;
    // Sıra önemli: motor uygulamadan önce yok edilmelidir (Rust'ta tersi sırayla bırakılır).
    // Görünen ad (Galeri / Gallery) sistem diline göre; uygulama kimliği "ro-gallery" kalır.
    let display_name = crate::i18n::text(Lang::from_env(), "app.name");
    let mut app = ffi::create_app(&args, VERSION, display_name, unique);
    if app.as_ref().is_some_and(|a| a.is_secondary()) {
        return 0;
    }
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut e) = engine.as_mut() {
        // Ro tema modülü (org.ro.theme): QML_IMPORT_PATH yerine motora doğrudan eklenir.
        e.as_mut().add_import_path(&QString::from(RO_THEME_QML));
        e.as_mut().load(&QUrl::from(QML_MAIN));
    }
    app.as_mut().map_or(1, |a| a.exec())
}
