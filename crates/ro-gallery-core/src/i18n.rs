//! Arayüz dili: Türkçe ya da İngilizce (sistem diline göre). Eşlik komutları her zaman İngilizcedir.

/// Arayüz dili.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Tr,
}

const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const MONTHS_TR: [&str; 12] = [
    "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
    "Kasım", "Aralık",
];

impl Lang {
    /// gettext kurallarıyla sistem dili: yerel ayar `LC_ALL`, `LC_MESSAGES`, `LANG` sırasıyla
    /// bulunur; yerel ayar C/POSIX değilse `LANGUAGE` listesinin ilk öğesi önce gelir.
    pub fn from_env() -> Self {
        Self::from_vars(|k| std::env::var(k).ok())
    }

    pub fn from_vars(get: impl Fn(&str) -> Option<String>) -> Self {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(|k| get(k).filter(|v| !v.is_empty()))
            .unwrap_or_default();
        let is_c = locale.is_empty()
            || locale == "C"
            || locale == "POSIX"
            || locale.starts_with("C.")
            || locale.starts_with("C@");
        if is_c {
            return Self::En;
        }
        let preferred = get("LANGUAGE")
            .and_then(|l| l.split(':').find(|s| !s.is_empty()).map(str::to_owned))
            .unwrap_or(locale);
        if preferred.starts_with("tr") {
            Self::Tr
        } else {
            Self::En
        }
    }

    /// Ayın adı (`month0`: 0 = Ocak).
    pub fn month(self, month0: u32) -> &'static str {
        let names = match self {
            Self::En => &MONTHS_EN,
            Self::Tr => &MONTHS_TR,
        };
        names[month0 as usize % 12]
    }

    /// "1 photo" / "2 photos" / "2 fotoğraf".
    pub fn photo_count(self, n: usize) -> String {
        match self {
            Self::En if n == 1 => "1 photo".to_owned(),
            Self::En => format!("{n} photos"),
            Self::Tr => format!("{n} fotoğraf"),
        }
    }

    /// "1 video" / "2 videos" / "2 video".
    pub fn video_count(self, n: usize) -> String {
        match self {
            Self::En if n != 1 => format!("{n} videos"),
            _ => format!("{n} video"),
        }
    }

    /// "3 photos", "2 videos" ya da "3 photos · 2 videos" (yalnız fotoğraf varken eski biçim).
    pub fn media_count(self, photos: usize, videos: usize) -> String {
        match (photos, videos) {
            (_, 0) => self.photo_count(photos),
            (0, _) => self.video_count(videos),
            _ => format!(
                "{} · {}",
                self.photo_count(photos),
                self.video_count(videos)
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lang(vars: &[(&str, &str)]) -> Lang {
        Lang::from_vars(|k| {
            vars.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn detects_language_like_gettext() {
        assert_eq!(lang(&[("LANG", "tr_TR.UTF-8")]), Lang::Tr);
        assert_eq!(lang(&[("LANG", "en_US.UTF-8")]), Lang::En);
        assert_eq!(
            lang(&[("LC_ALL", "C.UTF-8"), ("LANG", "tr_TR.UTF-8")]),
            Lang::En
        );
        assert_eq!(
            lang(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "tr:en")]),
            Lang::Tr
        );
        assert_eq!(lang(&[("LANG", "C"), ("LANGUAGE", "tr")]), Lang::En);
        assert_eq!(
            lang(&[("LC_MESSAGES", "tr_TR"), ("LANG", "en_US")]),
            Lang::Tr
        );
        assert_eq!(lang(&[]), Lang::En);
    }

    #[test]
    fn months_and_counts() {
        assert_eq!(Lang::Tr.month(6), "Temmuz");
        assert_eq!(Lang::En.month(6), "July");
        assert_eq!(Lang::En.photo_count(1), "1 photo");
        assert_eq!(Lang::Tr.photo_count(3), "3 fotoğraf");
        assert_eq!(Lang::En.media_count(3, 0), "3 photos");
        assert_eq!(Lang::En.media_count(0, 1), "1 video");
        assert_eq!(Lang::Tr.media_count(2, 2), "2 fotoğraf · 2 video");
    }
}
