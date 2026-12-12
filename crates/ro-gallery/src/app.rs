//! Uygulama başlatma: QApplication (C++ kabuğu), QML motoru ve olay döngüsü.

use crate::options::{self, Options, VERSION};
use cxx_qt_lib::{QQmlApplicationEngine, QString, QUrl};

#[cxx::bridge(namespace = "ro_gui")]
mod ffi {
    unsafe extern "C++" {
        include!("ro-gallery/shim/app.h");

        type AppHost;
        fn create_app(args: &Vec<String>, version: &str) -> UniquePtr<AppHost>;
        fn exec(self: Pin<&mut AppHost>) -> i32;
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

    // Sıra önemli: motor uygulamadan önce yok edilmelidir (Rust'ta tersi sırayla bırakılır).
    let mut app = ffi::create_app(&args, VERSION);
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut e) = engine.as_mut() {
        // Ro tema modülü (org.ro.theme): QML_IMPORT_PATH yerine motora doğrudan eklenir.
        e.as_mut().add_import_path(&QString::from(RO_THEME_QML));
        e.as_mut().load(&QUrl::from(QML_MAIN));
    }
    app.as_mut().map_or(1, |a| a.exec())
}
