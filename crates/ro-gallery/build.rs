use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("org.roasd.RoGallery").qml_files([
        "qml/Main.qml",
        "qml/Sidebar.qml",
        "qml/NavItem.qml",
        "qml/AlbumTile.qml",
        "qml/TopBar.qml",
        "qml/PhotoGrid.qml",
        "qml/PhotoCell.qml",
        "qml/CornerMask.qml",
        "qml/DimLabel.qml",
        "qml/Viewer.qml",
    ]))
    .qt_module("Gui")
    .qt_module("Widgets")
    .qt_module("Quick")
    .qt_module("QuickControls2")
    .files(["src/gallery.rs", "src/app.rs"])
    .cpp_file("shim/app.cpp")
    .build();

    // QApplication (shim/app.cpp) Qt6Widgets ister. cxx-qt'nin eklediği -lQt6Widgets, onu kullanan
    // statik arşivden önce geldiği için --as-needed ile düşer; bağlantıyı sona yeniden ekle.
    println!("cargo:rustc-link-arg-bins=-Wl,--push-state,--no-as-needed,-lQt6Widgets,--pop-state");
}
