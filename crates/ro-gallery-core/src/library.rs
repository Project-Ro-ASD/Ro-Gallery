//! Kitaplık: tarama, sıralama, tarihe göre gruplama, süzgeçler ve arama (`src/library.cpp`).

use crate::exif;
use crate::qstr::{clean_path, cmp_utf16, file_name, suffix, to_lower};
use crate::qt;
use chrono::{Datelike, Local, NaiveDateTime, TimeZone, Timelike};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::UNIX_EPOCH;

/// Bir fotoğrafın temel bilgileri.
#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    /// Kök olarak verilen metin + göreli yol.
    pub path: String,
    /// Kaynak klasör (kullanıcının verdiği kök, olduğu gibi).
    pub root: String,
    /// Dosyanın bulunduğu dizinin mutlak yolu.
    pub folder: String,
    pub name: String,
    pub size: u64,
    /// Yerel saatte tarih (EXIF tarihi, yoksa değişiklik zamanı); milisaniye duyarlığında.
    pub dt: NaiveDateTime,
    pub width: i32,
    pub height: i32,
}

impl Photo {
    pub fn aspect(&self) -> f64 {
        if self.height > 0 {
            f64::from(self.width) / f64::from(self.height)
        } else {
            1.0
        }
    }
}

/// Tarih grubu ("July 2026" gibi).
#[derive(Debug, Clone)]
pub struct Group<'a> {
    pub label: String,
    pub subtitle: String,
    pub photos: Vec<&'a Photo>,
}

const IMAGE_EXTENSIONS: [&str; 16] = [
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff", "heic", "heif", "avif", "jxl",
    "raw", "dng", "ico", "svg",
];

pub fn is_image_file(path: &str) -> bool {
    IMAGE_EXTENSIONS.contains(&to_lower(suffix(path)).as_str())
}

/// `QDir(path).path()`: sondaki tek `/` atılır (kök dizin hariç).
fn dir_path(root: &str) -> &str {
    if root.len() > 1 {
        root.strip_suffix('/').unwrap_or(root)
    } else {
        root
    }
}

/// `QDirIterator(Files | Readable | NoDotAndDotDot, Subdirectories)` karşılığı:
/// gizli girdiler atlanır, sembolik bağlı dizinlere girilmez, okunamayan dosyalar sayılmaz.
fn collect_files(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = if prefix == "/" {
            format!("{prefix}{name}")
        } else {
            format!("{prefix}/{name}")
        };
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect_files(&entry.path(), &path, out);
        } else if kind.is_file() || kind.is_symlink() {
            // Sembolik bağlar hedefe göre değerlendirilir; bozuk bağlar ve dizin bağları sayılmaz.
            let Ok(meta) = fs::metadata(entry.path()) else {
                continue;
            };
            if meta.is_file() && fs::File::open(entry.path()).is_ok() {
                out.push(path);
            }
        }
    }
}

/// `QFileInfo::absolutePath()`.
fn absolute_dir(path: &str) -> String {
    let full = if path.starts_with('/') {
        clean_path(path)
    } else {
        let cwd = std::env::current_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        clean_path(&format!("{cwd}/{path}"))
    };
    match full.rfind('/') {
        Some(0) => "/".to_owned(),
        Some(i) => full[..i].to_owned(),
        None => ".".to_owned(),
    }
}

/// Yerel saatte bir `NaiveDateTime`'ın (UTC) epoch milisaniyesi; sıralama anahtarı.
fn instant_ms(dt: &NaiveDateTime) -> i64 {
    Local
        .from_local_datetime(dt)
        .earliest()
        .map_or_else(|| dt.and_utc().timestamp_millis(), |t| t.timestamp_millis())
}

/// Dosyanın değişiklik zamanı, yerel saatte ve milisaniyeye kırpılmış.
fn modified_local(meta: &fs::Metadata) -> NaiveDateTime {
    let ms = meta
        .modified()
        .ok()
        .map(|t| match t.duration_since(UNIX_EPOCH) {
            Ok(d) => i64::try_from(d.as_millis()).unwrap_or(0),
            Err(e) => -i64::try_from(e.duration().as_millis()).unwrap_or(0),
        })
        .unwrap_or(0);
    chrono::DateTime::from_timestamp_millis(ms)
        .unwrap_or_default()
        .with_timezone(&Local)
        .naive_local()
}

/// Seçilen klasörleri (ve alt klasörlerini) tarar. Sonuç tarihe göre azalan, eşitlikte yola göre artandır.
pub fn scan_folders(folders: &[String]) -> Vec<Photo> {
    scan_folders_with(folders, &|_| {}, &|| false)
}

/// Aday görsel dosyaları bulunuş sırasıyla (kök sırası, sonra dizin sırası) listeler.
fn candidate_files(folders: &[String]) -> Vec<(String, &str)> {
    let mut out = Vec::new();
    for root in folders {
        let base = dir_path(root);
        if !Path::new(base).is_dir() {
            continue;
        }
        let mut files = Vec::new();
        collect_files(Path::new(base), base, &mut files);
        for path in files {
            // Gizli dizinleri (.cache vb.) atla
            if path.contains("/.") || !is_image_file(&path) {
                continue;
            }
            out.push((path, root.as_str()));
        }
    }
    out
}

/// Tek dosyanın bilgisi (EXIF tarihi, boyut, Qt'den görsel boyutu). Okunamayan dosya `None`.
fn read_photo(path: String, root: &str) -> Option<Photo> {
    let meta = fs::metadata(&path).ok()?;
    let dt = exif::date_only(Path::new(&path)).unwrap_or_else(|| modified_local(&meta));
    let (w, h) = qt::read_image_size(&path);
    Some(Photo {
        folder: absolute_dir(&path),
        name: file_name(&path).to_owned(),
        size: meta.len(),
        root: root.to_owned(),
        path,
        dt,
        width: if w > 0 { w } else { 4 },
        height: if h > 0 { h } else { 3 },
    })
}

/// [`scan_folders`] ile aynı sonucu verir; dosyalar birkaç iş parçacığında okunur.
///
/// * `progress`: o ana kadar okunan dosya sayısı (herhangi bir iş parçacığından, sık çağrılır).
/// * `cancelled`: `true` dönerse tarama bırakılır ve boş liste gelir.
///
/// Dosya başına iş bağımsız olduğundan sonuç, sıralamadan önce bulunuş sırasına geri alınır; böylece
/// eşit tarihli ve aynı yollu girdilerin (iç içe kökler) sırası tek iş parçacıklı taramayla aynı kalır.
pub fn scan_folders_with(
    folders: &[String],
    progress: &(dyn Fn(usize) + Sync),
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Vec<Photo> {
    let files = candidate_files(folders);
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(8)
        .min(files.len().max(1));
    let work = || {
        let mut local: Vec<(usize, Photo)> = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= files.len() || cancelled() {
                break;
            }
            let (path, root) = &files[i];
            if let Some(p) = read_photo(path.clone(), root) {
                local.push((i, p));
            }
            progress(done.fetch_add(1, Ordering::Relaxed) + 1);
        }
        local
    };
    let mut indexed: Vec<(usize, Photo)> = if workers <= 1 {
        work()
    } else {
        std::thread::scope(|s| {
            let handles: Vec<_> = (0..workers).map(|_| s.spawn(work)).collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        })
    };
    if cancelled() {
        return Vec::new();
    }
    indexed.sort_by_key(|(i, _)| *i);
    let mut out: Vec<Photo> = indexed.into_iter().map(|(_, p)| p).collect();
    out.sort_by(|a, b| {
        instant_ms(&b.dt)
            .cmp(&instant_ms(&a.dt))
            .then_with(|| cmp_utf16(&a.path, &b.path))
    });
    out
}

const MONTHS: [&str; 12] = [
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

/// mode: "years" | "months" | "days" (başka her değer "months" gibi davranır).
pub fn group_photos<'a, I>(photos: I, mode: &str) -> Vec<Group<'a>>
where
    I: IntoIterator<Item = &'a Photo>,
{
    let label_of = |d: &NaiveDateTime| -> String {
        let month = MONTHS[d.month0() as usize];
        match mode {
            "years" => d.year().to_string(),
            "days" => format!("{month} {}, {}", d.day(), d.year()),
            _ => format!("{month} {}", d.year()),
        }
    };
    let mut groups: Vec<Group<'a>> = Vec::new();
    for p in photos {
        let label = label_of(&p.dt);
        match groups.last_mut() {
            Some(g) if g.label == label => g.photos.push(p),
            _ => groups.push(Group {
                label,
                subtitle: String::new(),
                photos: vec![p],
            }),
        }
    }
    for g in &mut groups {
        let n = g.photos.len();
        g.subtitle = format!("{n} photo{}", if n == 1 { "" } else { "s" });
    }
    groups
}

/// kind: library | photos | videos | favorites | deleted | source | album
///       | util:live | util:panoramas | util:screenshots | util:360
pub fn apply_filter<'a>(
    photos: &'a [Photo],
    kind: &str,
    value: &str,
    favorites: &HashSet<String>,
    deleted: &HashSet<String>,
) -> Vec<&'a Photo> {
    let mut out = Vec::with_capacity(photos.len());
    for p in photos {
        let is_del = deleted.contains(&p.path);
        if kind == "deleted" {
            if is_del {
                out.push(p);
            }
            continue;
        }
        if is_del {
            continue;
        }
        let keep = match kind {
            "favorites" => favorites.contains(&p.path),
            // 2. adım: videolar ve bu araçlar şimdilik boş
            "videos" | "util:live" | "util:360" => false,
            "source" | "album" => p.root == value,
            "util:panoramas" => p.aspect() >= 2.0,
            "util:screenshots" => {
                let n = to_lower(&p.name);
                n.contains("screenshot") || n.contains("ekran")
            }
            _ => true, // library / photos
        };
        if keep {
            out.push(p);
        }
    }
    out
}

/// Dosya adında veya klasör yolunda (büyük/küçük harf duyarsız) arar; boş metin hepsini döndürür.
pub fn apply_search<'a>(photos: &[&'a Photo], text: &str) -> Vec<&'a Photo> {
    if text.is_empty() {
        return photos.to_vec();
    }
    let s = to_lower(text);
    photos
        .iter()
        .copied()
        .filter(|p| to_lower(&p.name).contains(&s) || to_lower(&p.folder).contains(&s))
        .collect()
}

/// `QDateTime::toString("yyyy-MM-ddTHH:mm:ss")`.
pub fn format_dt(dt: &NaiveDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        dt.year(),
        dt.month(),
        dt.day(),
        dt.hour(),
        dt.minute(),
        dt.second()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn photo(path: &str, root: &str, name: &str, ymd: (i32, u32, u32), size: (i32, i32)) -> Photo {
        Photo {
            path: path.into(),
            root: root.into(),
            folder: "/x/Dizin".into(),
            name: name.into(),
            size: 1,
            dt: NaiveDate::from_ymd_opt(ymd.0, ymd.1, ymd.2)
                .unwrap()
                .and_hms_opt(1, 2, 3)
                .unwrap(),
            width: size.0,
            height: size.1,
        }
    }

    #[test]
    fn image_extensions() {
        assert!(is_image_file(".jpg"));
        assert!(is_image_file("a/B.JPEG"));
        assert!(!is_image_file("t."));
        assert!(!is_image_file("s.jpg.txt"));
        assert!(!is_image_file("ğ.jpg.İ"));
    }

    #[test]
    fn grouping_labels_and_subtitles() {
        let ps = vec![
            photo("a", "r", "a", (2024, 7, 2), (4, 3)),
            photo("b", "r", "b", (2024, 7, 1), (4, 3)),
            photo("c", "r", "c", (2023, 1, 1), (4, 3)),
        ];
        let g = group_photos(&ps, "months");
        assert_eq!(g[0].label, "July 2024");
        assert_eq!(g[0].subtitle, "2 photos");
        assert_eq!(g[1].subtitle, "1 photo");
        assert_eq!(group_photos(&ps, "days")[1].label, "July 1, 2024");
        assert_eq!(group_photos(&ps, "years").len(), 2);
    }

    #[test]
    fn filters_and_search() {
        let ps = vec![
            photo("a", "r1", "Ekran 1.png", (2024, 1, 1), (400, 100)),
            photo("b", "r2", "SCREENSHOT.png", (2024, 1, 1), (4, 3)),
            photo("c", "r1", "x.jpg", (2024, 1, 1), (4, 3)),
        ];
        let fav: HashSet<String> = ["c".to_owned()].into();
        let del: HashSet<String> = ["b".to_owned()].into();
        let paths = |v: Vec<&Photo>| v.iter().map(|p| p.path.clone()).collect::<Vec<_>>();
        assert_eq!(
            paths(apply_filter(&ps, "library", "", &fav, &del)),
            ["a", "c"]
        );
        assert_eq!(paths(apply_filter(&ps, "deleted", "", &fav, &del)), ["b"]);
        assert_eq!(paths(apply_filter(&ps, "favorites", "", &fav, &del)), ["c"]);
        assert_eq!(
            paths(apply_filter(&ps, "util:panoramas", "", &fav, &del)),
            ["a"]
        );
        assert_eq!(
            paths(apply_filter(&ps, "util:screenshots", "", &fav, &del)),
            ["a"]
        );
        assert_eq!(
            paths(apply_filter(&ps, "source", "r1", &fav, &del)),
            ["a", "c"]
        );
        assert!(apply_filter(&ps, "videos", "", &fav, &del).is_empty());
        let all: Vec<&Photo> = ps.iter().collect();
        assert_eq!(apply_search(&all, "").len(), 3);
        assert_eq!(apply_search(&all, "DIZİN").len(), 0);
        assert_eq!(apply_search(&all, "dizin").len(), 3);
    }

    #[test]
    fn dir_path_and_absolute() {
        assert_eq!(dir_path("a/"), "a");
        assert_eq!(dir_path("/"), "/");
        assert_eq!(absolute_dir("/a//b/c.jpg"), "/a/b");
        assert_eq!(absolute_dir("/c.jpg"), "/");
    }
}
