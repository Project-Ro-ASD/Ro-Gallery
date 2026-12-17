//! Arayüz metinleri (Türkçe ve İngilizce). Dil açılışta sistemden seçilir
//! ([`ro_gallery_core::i18n::Lang::from_env`]). QML metinleri `gallery.tr("anahtar")` ile alır;
//! değişken içeren metinlerde `%1`, `%2` yer tutucuları QML'in `arg()` işleviyle doldurulur.
//!
//! Bilinmeyen anahtar anahtarın kendisini döndürür (eksik çeviri ekranda hemen görünür); testler
//! QML dosyalarındaki her anahtarın tabloda olduğunu denetler.

use ro_gallery_core::i18n::Lang;

/// (anahtar, Türkçe, İngilizce)
const TEXTS: &[(&str, &str, &str)] = &[
    // Kullanıcıya görünen uygulama adı (pencere başlığı, görev çubuğu, medya denetimleri)
    ("app.name", "Galeri", "Gallery"),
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
    // Oynatıcı
    ("player.play", "Oynat (Boşluk)", "Play (Space)"),
    ("player.pause", "Duraklat (Boşluk)", "Pause (Space)"),
    ("player.back", "10 sn geri", "Back 10 s"),
    ("player.forward", "10 sn ileri", "Forward 10 s"),
    ("player.mute", "Sesi kapat (M)", "Mute (M)"),
    ("player.unmute", "Sesi aç (M)", "Unmute (M)"),
    ("player.subtitles", "Altyazılar", "Subtitles"),
    ("player.subtitlesOff", "Kapalı", "Off"),
    ("player.addSubtitle", "Altyazı dosyası ekle…", "Add subtitle file…"),
    ("player.audio", "Ses parçası", "Audio track"),
    ("player.track", "Parça %1", "Track %1"),
    ("player.speed", "Oynatma hızı", "Playback speed"),
    ("player.fullscreen", "Tam ekran (F11)", "Full screen (F11)"),
    ("player.exitFullscreen", "Tam ekrandan çık (F11)", "Exit full screen (F11)"),
    ("player.cannotPlay", "Bu video oynatılamıyor", "This video cannot be played"),
    (
        "player.codecHint",
        "Videonun biçimi bu sistemdeki çözücülerle açılamıyor ya da dosya bozuk. H.265/HEVC gibi bazı biçimler için ek bir çözücü paketi gerekebilir.",
        "The video format cannot be opened with the decoders on this system, or the file is damaged. Some formats such as H.265/HEVC may need an extra decoder package.",
    ),
    (
        "player.missingCodec",
        "Bu video %1 biçiminde ve bu sistemde çözücüsü yok",
        "This video is %1 and this system has no decoder for it",
    ),
    (
        "player.missingCodecHint",
        "Sistemle gelen FFmpeg lisans nedeniyle bu biçimi içermiyor. Ek çözücü paketi (ör. RPM Fusion'daki FFmpeg) kurulursa Galeri onu kendiliğinden kullanır; uygulamada başka bir ayar gerekmez.",
        "The FFmpeg that ships with the system leaves this format out for licensing reasons. If an extra decoder package (for example FFmpeg from RPM Fusion) is installed, Gallery uses it automatically; no other setting is needed.",
    ),
    ("viewer.live", "Canlı", "Live"),
    ("viewer.liveTip", "Hareketli fotoğrafı oynat (L)", "Play the live photo (L)"),
    (
        "player.sphereHint",
        "Etrafa bakmak için sürükleyin, yakınlaştırmak için tekerleği kullanın",
        "Drag to look around, use the wheel to zoom",
    ),
    ("dialog.subtitle", "Altyazı Dosyası Seç", "Choose a Subtitle File"),
    ("dialog.subtitles", "Altyazılar", "Subtitles"),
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
        // Görünen ad sistem diline göre işlevsel addır; "Ro" takısı yalnız kimliklerde kalır.
        assert_eq!(text(Lang::Tr, "app.name"), "Galeri");
        assert_eq!(text(Lang::En, "app.name"), "Gallery");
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
