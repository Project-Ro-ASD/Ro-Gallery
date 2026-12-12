//! `QString` davranışının Rust karşılıkları (karşılaştırma, küçük harf, dosya adı ve yol işleri).

use std::cmp::Ordering;

/// `QString::operator<` gibi UTF-16 kod birimlerine göre karşılaştırır.
/// (Rust'ın `str` sırası kod noktasınadır; ek düzlem karakterleri BMP'nin üst aralığından farklı sıralanır.)
pub fn cmp_utf16(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `QString::toLower()`: karakter karakter, bağlamsız eşleme (son sigma kuralı yoktur).
pub fn to_lower(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).collect()
}

/// Arama için katlama: küçük harf, ve Türkçe I/İ/ı/i ayrımı yok sayılır ("istanbul" "İSTANBUL"u,
/// "ılık" "ILIK"ı bulur; İngilizce "IMG" de "img" ile eşleşir).
pub fn search_fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter(|&c| c != '\u{307}') // İ'nin küçüğündeki birleşik nokta
        .map(|c| if c == 'ı' { 'i' } else { c })
        .collect()
}

/// `QFileInfo::fileName()`: son `/` işaretinden sonrası.
pub fn file_name(path: &str) -> &str {
    path.rfind('/').map_or(path, |i| &path[i + 1..])
}

/// `QFileInfo::suffix()`: dosya adında son noktadan sonrası (`.jpg` adının uzantısı `jpg`'dir).
pub fn suffix(path: &str) -> &str {
    let name = file_name(path);
    name.rfind('.').map_or("", |i| &name[i + 1..])
}

/// `QDir::cleanPath()`: yinelenen ayırıcıları, `.` ve `..` parçalarını sadeleştirir.
pub fn clean_path(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|p| *p != "..") {
                    parts.pop();
                } else if !absolute {
                    parts.push("..");
                }
            }
            p => parts.push(p),
        }
    }
    let joined = parts.join("/");
    match (absolute, joined.is_empty()) {
        (true, _) => format!("/{joined}"),
        (false, true) => ".".to_owned(),
        (false, false) => joined,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_ordering_differs_from_code_point_ordering() {
        // U+FF5E (BMP) < U+1F600 (ek düzlem) kod noktasında; UTF-16'da vekil D83D < FF5E.
        assert_eq!(cmp_utf16("\u{1F600}", "\u{FF5E}"), Ordering::Less);
        assert_eq!("\u{1F600}".cmp("\u{FF5E}"), Ordering::Greater);
    }

    #[test]
    fn lower_matches_qt_rules() {
        assert_eq!(to_lower("İ"), "i\u{307}");
        assert_eq!(to_lower("I"), "i");
        assert_eq!(to_lower("ΑΣ"), "ασ");
        assert_eq!(to_lower("ß"), "ß");
    }

    #[test]
    fn search_folding_ignores_turkish_dots() {
        for (a, b) in [
            ("İstanbul", "istanbul"),
            ("ILIK", "ılık"),
            ("IMG_1", "img_1"),
            ("ŞEHİR", "şehir"),
        ] {
            assert_eq!(search_fold(a), search_fold(b), "{a} / {b}");
        }
        assert_ne!(search_fold("Ç"), search_fold("c"));
    }

    #[test]
    fn suffix_semantics() {
        assert_eq!(suffix(".jpg"), "jpg");
        assert_eq!(suffix("a/b.c/d"), "");
        assert_eq!(suffix("t."), "");
        assert_eq!(suffix("s.jpg.txt"), "txt");
        assert_eq!(suffix("noktasiz"), "");
    }

    #[test]
    fn clean_path_cases() {
        assert_eq!(clean_path("/a//b/./c/../d"), "/a/b/d");
        assert_eq!(clean_path("/.."), "/");
        assert_eq!(clean_path("a/../.."), "..");
        assert_eq!(clean_path("."), ".");
    }
}
