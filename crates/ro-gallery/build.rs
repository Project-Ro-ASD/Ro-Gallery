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
        "qml/VideoPlayer.qml",
    ]))
    .qt_module("Gui")
    .qt_module("Widgets")
    .qt_module("Quick")
    .qt_module("QuickControls2")
    .qt_module("OpenGL")
    .qt_module("DBus")
    .files(["src/gallery.rs", "src/app.rs"])
    .cpp_file("shim/app.cpp")
    .cpp_file("shim/mpv_item.h")
    .cpp_file("shim/mpv_item.cpp")
    .cpp_file("shim/mpris.h")
    .cpp_file("shim/mpris.cpp")
    .cpp_file("shim/single_instance.h")
    .cpp_file("shim/single_instance.cpp")
    .build();

    // Elle yazılmış C++ kabukları (shim/app.cpp: QApplication, QQuickWindow; shim/mpv_item.cpp:
    // QQuickFramebufferObject, QOpenGLFramebufferObject, libmpv) bu kitaplıkları ister. cxx-qt'nin
    // eklediği -l bayrakları onları kullanan statik arşivden önce geldiği için --as-needed ile
    // düşer; bağlantıları sona yeniden ekle.
    println!(
        "cargo:rustc-link-arg-bins=-Wl,--push-state,--no-as-needed,-lQt6Widgets,-lQt6Quick,-lQt6OpenGL,-lQt6DBus,-lmpv,--pop-state"
    );
}
