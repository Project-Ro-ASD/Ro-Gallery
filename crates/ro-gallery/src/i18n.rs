//! Arayüz metinleri (Türkçe ve İngilizce). Dil açılışta sistemden seçilir
//! ([`ro_gallery_core::i18n::Lang::from_env`]). QML metinleri `gallery.tr("anahtar")` ile alır;
//! değişken içeren metinlerde `%1`, `%2` yer tutucuları QML'in `arg()` işleviyle doldurulur.
//!
//! Bilinmeyen anahtar anahtarın kendisini döndürür (eksik çeviri ekranda hemen görünür); testler
//! QML dosyalarındaki her anahtarın tabloda olduğunu denetler.

use ro_gallery_core::i18n::Lang;

/// (anahtar, Türkçe, İngilizce)
const TEXTS: &[(&str, &str, &str)] = &[
    // Kenar çubuğu
    ("side.title", "Fotoğraflar", "Photos"),
    ("nav.library", "Kitaplık", "Library"),
    ("nav.favorites", "Favoriler", "Favorites"),
    ("nav.photos", "Fotoğraflar", "Photos"),
    ("nav.videos", "Videolar", "Videos"),
    ("nav.deleted", "Silinenler", "Deleted"),
    ("side.sources", "Kaynaklar", "Sources"),
    ("side.addFolder", "Klasör ekle", "Add folder"),
    ("side.noFolders", "Henüz klasör eklenmedi", "No folders added yet"),
    ("side.utilities", "Araçlar", "Utilities"),
    ("util.live", "Canlı Fotoğraflar", "Live Photos"),
    ("util.panoramas", "Panoramalar", "Panoramas"),
    ("util.screenshots", "Ekran Görüntüleri", "Screenshots"),
    ("util.360", "360°", "360°"),
    ("side.albums", "Albümler", "Albums"),
    ("side.toggleAlbums", "Albümleri göster/gizle", "Show or hide albums"),
    ("side.openFolder", "Klasörü Aç", "Open Folder"),
    ("side.removeFolder", "Kitaplıktan Kaldır", "Remove from Library"),
    ("side.settings", "Ayarlar", "Settings"),
    // Üst çubuk
    ("top.years", "Yıllar", "Years"),
    ("top.months", "Aylar", "Months"),
    ("top.days", "Günler", "Days"),
    ("top.import", "İçe Aktar", "Import"),
    ("top.search", "Ara", "Search"),
    ("top.clearSearch", "Aramayı temizle", "Clear search"),
    ("top.zoomOut", "Küçült", "Zoom out"),
    ("top.zoomIn", "Büyüt", "Zoom in"),
    // Diyaloglar
    ("dialog.chooseFolder", "Taranacak Klasörü Seç", "Choose a Folder to Scan"),
    ("dialog.import", "Fotoğrafları İçe Aktar", "Import Photos"),
    ("dialog.images", "Görseller", "Images"),
    ("empty.addFolder", "Klasör Ekle", "Add Folder"),
    // Izgara menüsü
    ("menu.open", "Aç", "Open"),
    ("menu.addFavorite", "Favorilere Ekle", "Add to Favorites"),
    ("menu.removeFavorite", "Favorilerden Çıkar", "Remove from Favorites"),
    ("menu.showFile", "Dosyayı Göster", "Show File"),
    ("menu.delete", "Sil", "Delete"),
    ("menu.restore", "Geri Yükle", "Restore"),
    // Görüntüleyici
    ("viewer.close", "Kapat (Esc)", "Close (Esc)"),
    ("viewer.fit", "Sığdır", "Fit"),
    ("viewer.addFavorite", "Favorilere ekle (F)", "Add to favorites (F)"),
    ("viewer.removeFavorite", "Favorilerden çıkar (F)", "Remove from favorites (F)"),
    ("viewer.deleteTip", "Sil (Del)", "Delete (Del)"),
    ("viewer.restoreTip", "Geri yükle (Del)", "Restore (Del)"),
    ("viewer.unreadable", "Bu görsel açılamadı", "This image could not be opened"),
    // Durum hapı ve ayarlar
    ("scan.stop", "Taramayı durdur", "Stop scanning"),
    ("settings.title", "Ayarlar", "Settings"),
    ("settings.showUnreadable", "Tanımlanamayan görselleri göster", "Show unrecognized images"),
    (
        "settings.showUnreadableHint",
        "Bozuk ya da desteklenmeyen dosyalar, üzerinde uyarı simgesi olan boş bir kutu olarak gösterilir.",
        "Damaged or unsupported files are shown as an empty tile with a warning icon.",
    ),
    ("settings.close", "Kapat", "Close"),
];

/// Anahtarın verilen dildeki metni; bilinmiyorsa anahtarın kendisi.
pub fn text(lang: Lang, key: &str) -> &str {
    TEXTS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map_or(key, |(_, tr, en)| match lang {
            Lang::Tr => tr,
            Lang::En => en,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn keys_are_unique_and_complete() {
        let mut seen = HashSet::new();
        for (k, tr, en) in TEXTS {
            assert!(seen.insert(*k), "yinelenen anahtar: {k}");
            assert!(!tr.is_empty() && !en.is_empty(), "eksik çeviri: {k}");
        }
        assert_eq!(text(Lang::Tr, "nav.library"), "Kitaplık");
        assert_eq!(text(Lang::En, "nav.library"), "Library");
        assert_eq!(text(Lang::En, "yok.boyle"), "yok.boyle");
    }

    /// QML dosyalarında `tr("…")` ile istenen her anahtar tabloda olmalı.
    #[test]
    fn every_qml_key_is_translated() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
        let mut used = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let src = std::fs::read_to_string(&path).unwrap();
            for part in src.split("tr(\"").skip(1) {
                let key = &part[..part.find('"').unwrap()];
                used += 1;
                assert!(
                    TEXTS.iter().any(|(k, _, _)| *k == key),
                    "{}: çevirisi olmayan anahtar {key}",
                    path.display()
                );
            }
        }
        assert!(
            used > 30,
            "QML'de beklenenden az çeviri anahtarı bulundu: {used}"
        );
    }
}
