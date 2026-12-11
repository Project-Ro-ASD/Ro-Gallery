// Qt ince kabuğunu (shim/qt_shim.cpp) cxx köprüsüyle derler ve Qt'ye bağlar.
// Qt'nin yeri pkg-config ile bulunur; ek bağımlılık gerekmez.

use std::process::Command;

const QT_MODULES: [&str; 2] = ["Qt6Core", "Qt6Gui"];

fn pkg_config(flag: &str) -> Vec<String> {
    let out = Command::new("pkg-config")
        .arg(flag)
        .args(QT_MODULES)
        .output()
        .unwrap_or_else(|e| panic!("pkg-config çalıştırılamadı: {e}"));
    assert!(
        out.status.success(),
        "pkg-config {flag} {QT_MODULES:?} başarısız: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

fn main() {
    let mut build = cxx_build::bridge("src/qt.rs");
    build.file("shim/qt_shim.cpp").std("c++17").cpp(true);
    for flag in pkg_config("--cflags") {
        if let Some(dir) = flag.strip_prefix("-I") {
            build.include(dir);
        } else {
            build.flag(&flag);
        }
    }
    build.compile("ro_gallery_qt_shim");

    for flag in pkg_config("--libs") {
        if let Some(dir) = flag.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={dir}");
        } else if let Some(lib) = flag.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={lib}");
        }
    }

    println!("cargo:rerun-if-changed=src/qt.rs");
    println!("cargo:rerun-if-changed=shim/qt_shim.h");
    println!("cargo:rerun-if-changed=shim/qt_shim.cpp");
}
