//! Kitaplık: tarama, sıralama, tarihe göre gruplama, süzgeçler ve arama
//! (C++ sürümündeki `src/library.cpp`).

use crate::exif;
use crate::i18n::Lang;
use crate::index::{Entry, Index};
use crate::qstr::{clean_path, cmp_utf16, file_name, search_fold, suffix, to_lower};
use crate::qt;
use crate::video;
use crate::xmp;
use chrono::{Datelike, Local, NaiveDateTime, TimeZone, Timelike};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::UNIX_EPOCH;

/// Kitaplıktaki öğenin türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Photo,
    Video,
}

/// Hareketli (canlı) fotoğrafın videosu.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Live {
    #[default]
    None,
    /// Aynı klasörde aynı adlı kısa video (Apple Live Photo: `IMG_1234.HEIC` + `IMG_1234.MOV`).
    /// Video ızgarada ayrıca gösterilmez.
    Paired(String),
    /// JPEG'in sonuna gömülü MP4 (Android Motion Photo); değer videonun dosyadaki başlangıcıdır.
    Embedded(u64),
}

/// Apple Live Photo videosunun en uzun süresi (ms); daha uzun aynı adlı video ayrı bir videodur.
pub const LIVE_MAX_MS: i64 = 6_000;

/// Bir fotoğrafın ya da videonun temel bilgileri.
#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    pub kind: Kind,
    pub live: Live,
    /// Eşdörtgen 360° fotoğraf ya da video.
    pub spherical: bool,
    /// Videonun süresi (ms); fotoğrafta 0.
    pub duration_ms: i64,
    /// Kök olarak verilen metin + göreli yol.
    pub path: String,
    /// Kaynak klasör (kullanıcının verdiği kök, olduğu gibi).
    pub root: String,
    /// Dosyanın bulunduğu dizinin mutlak yolu.
    pub folder: String,
    pub name: String,
    pub size: u64,
    /// Dosyanın değişiklik zamanı (Unix epoch, ns); indeksin tazelik denetimi için.
    pub modified_ns: i64,
    /// Yerel saatte tarih (EXIF tarihi, yoksa değişiklik zamanı); milisaniye duyarlığında.
    pub dt: NaiveDateTime,
    /// EXIF (videoda kapsayıcı) yönlendirmesi uygulanmış boyut (dikey çekilmiş fotoğraf dikeydir).
    /// Boyutu okunamayan dosyada ikisi de 0'dır (bkz. [`Photo::is_unreadable`]).
    pub width: i32,
    pub height: i32,
}

impl Photo {
    pub fn is_video(&self) -> bool {
        self.kind == Kind::Video
    }

    pub fn is_live(&self) -> bool {
        self.live != Live::None
    }

    /// Boyutu okunamayan (bozuk ya da desteklenmeyen) dosya.
    pub fn is_unreadable(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// En/boy oranı; okunamayan dosya ızgarada 4:3 yer kaplar.
    pub fn aspect(&self) -> f64 {
        if self.is_unreadable() {
            4.0 / 3.0
        } else {
            f64::from(self.width) / f64::from(self.height)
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

/// Video kapsayıcı uzantıları (FFmpeg'in açtığı yaygın biçimler).
const VIDEO_EXTENSIONS: [&str; 27] = [
    "mp4", "m4v", "mov", "qt", "mkv", "webm", "avi", "wmv", "asf", "flv", "f4v", "3gp", "3g2",
    "mts", "m2ts", "ts", "mpg", "mpeg", "mpe", "vob", "ogv", "ogm", "mxf", "dv", "divx", "rm",
    "rmvb",
];

fn has_extension(path: &str, list: &[&str]) -> bool {
    let ext = suffix(path);
    file_name(path).len() > ext.len() + 1 && list.contains(&to_lower(ext).as_str())
}

/// Uzantısı bilinen bir görsel biçimi olan dosya. Adı yalnız uzantıdan oluşan dosya (`.jpg`) sayılmaz.
pub fn is_image_file(path: &str) -> bool {
    has_extension(path, &IMAGE_EXTENSIONS)
}

/// Uzantısı bilinen bir video biçimi olan dosya.
pub fn is_video_file(path: &str) -> bool {
    has_extension(path, &VIDEO_EXTENSIONS)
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

/// Dosyanın değişiklik zamanı (Unix epoch, ns).
fn modified_ns(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .map(|t| match t.duration_since(UNIX_EPOCH) {
            Ok(d) => i64::try_from(d.as_nanos()).unwrap_or(i64::MAX),
            Err(e) => -i64::try_from(e.duration().as_nanos()).unwrap_or(i64::MAX),
        })
        .unwrap_or(0)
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

/// Seçilen klasörleri (ve alt klasörlerini) tarar ve Live Photo çiftlerini birleştirir. Sonuç
/// tarihe göre azalan, eşitlikte yola göre artandır.
pub fn scan_folders(folders: &[String]) -> Vec<Photo> {
    pair_live_photos(scan_folders_with(folders, None, &|_, _| {}, &|| false))
}

/// Tarama sırası: tarihe göre azalan, eşitlikte yola göre (UTF-16) artan.
pub fn sort_photos(photos: &mut [Photo]) {
    photos.sort_by(|a, b| {
        instant_ms(&b.dt)
            .cmp(&instant_ms(&a.dt))
            .then_with(|| cmp_utf16(&a.path, &b.path))
    });
}

/// Yol, kök, dosya bilgisi ve tarihten öğe; boyut, tür ve süre çağıran tarafından doldurulur.
fn base_photo(path: String, root: &str, size: u64, modified_ns: i64, dt: NaiveDateTime) -> Photo {
    Photo {
        kind: Kind::Photo,
        live: Live::None,
        spherical: false,
        duration_ms: 0,
        folder: absolute_dir(&path),
        name: file_name(&path).to_owned(),
        size,
        modified_ns,
        root: root.to_owned(),
        path,
        dt,
        width: 0,
        height: 0,
    }
}

/// İndeks kaydından öğe (dosyaya dokunmadan).
pub(crate) fn photo_from_entry(path: String, e: &Entry) -> Option<Photo> {
    let dt = chrono::DateTime::from_timestamp_millis(e.dt_ms)?.naive_utc();
    let mut p = base_photo(path, &e.root, e.size, e.modified_ns, dt);
    p.kind = e.kind;
    p.duration_ms = e.duration_ms;
    p.spherical = e.spherical;
    p.live = match e.motion_start {
        Some(start) => Live::Embedded(start),
        None => Live::None,
    };
    p.width = e.width.max(0);
    p.height = e.height.max(0);
    Some(p)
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
            if path.contains("/.") || !(is_image_file(&path) || is_video_file(&path)) {
                continue;
            }
            out.push((path, root.as_str()));
        }
    }
    out
}

/// Tek dosyanın bilgisi. Fotoğrafta EXIF tarihi ve Qt'den yönlendirilmiş boyut; videoda FFmpeg'den
/// boyut, süre ve kapsayıcının çekim tarihi. Tarih yoksa değişiklik zamanı kullanılır.
/// Erişilemeyen dosya `None`; boyutu okunamayan dosya 0×0 boyutla gelir. Dosya indekstekiyle
/// aynıysa (boyut ve değişiklik zamanı) içi okunmaz.
fn read_photo(path: String, root: &str, cache: Option<&Index>) -> Option<Photo> {
    let meta = fs::metadata(&path).ok()?;
    let (size, mtime) = (meta.len(), modified_ns(&meta));
    if let Some(e) = cache.and_then(|c| c.fresh(&path, size, mtime)) {
        let mut p = photo_from_entry(path, e)?;
        root.clone_into(&mut p.root);
        return Some(p);
    }
    if is_video_file(&path) {
        let probed = video::probe(&path);
        let dt = probed
            .as_ref()
            .and_then(|v| v.created)
            .unwrap_or_else(|| modified_local(&meta));
        let mut p = base_photo(path, root, size, mtime, dt);
        p.kind = Kind::Video;
        if let Some(v) = probed {
            p.width = v.width.max(0);
            p.height = v.height.max(0);
            p.duration_ms = v.duration_ms;
            p.spherical = v.spherical;
        }
        return Some(p);
    }
    let head = exif::read_head(Path::new(&path)).unwrap_or_default();
    let dt = exif::date_from_bytes(&head).unwrap_or_else(|| modified_local(&meta));
    let flags = xmp::scan(&head);
    let (w, h) = qt::read_oriented_size(&path);
    let motion = flags
        .motion
        .then(|| motion_video_start(&path, size, flags.motion_tail))
        .flatten();
    let mut p = base_photo(path, root, size, mtime, dt);
    p.width = w.max(0);
    p.height = h.max(0);
    p.spherical = flags.spherical;
    if let Some(start) = motion {
        p.live = Live::Embedded(start);
    }
    Some(p)
}

/// Hareketli fotoğrafta gömülü MP4'ün başlangıcı. XMP'deki uzunluk doğrulanır (orada bir `ftyp`
/// kutusu olmalı); yoksa ya da tutmazsa dosyanın son 16 MiB'ında ilk `ftyp` kutusu aranır.
fn motion_video_start(path: &str, size: u64, tail: Option<u64>) -> Option<u64> {
    let mut f = fs::File::open(path).ok()?;
    let is_ftyp_at = |f: &mut fs::File, at: u64| -> bool {
        let mut b = [0u8; 8];
        f.seek(SeekFrom::Start(at)).is_ok() && f.read_exact(&mut b).is_ok() && &b[4..8] == b"ftyp"
    };
    if let Some(start) = tail.and_then(|t| size.checked_sub(t)) {
        if start > 0 && is_ftyp_at(&mut f, start) {
            return Some(start);
        }
    }
    const WINDOW: u64 = 16 * 1024 * 1024;
    let from = size.saturating_sub(WINDOW);
    let mut buf = Vec::new();
    f.seek(SeekFrom::Start(from)).ok()?;
    f.take(WINDOW).read_to_end(&mut buf).ok()?;
    // JPEG'in kendisi içinde (küçük resimde) geçen bir "ftyp" sayılmasın: kutu boyutu makul olmalı.
    buf.windows(8).enumerate().find_map(|(i, w)| {
        let start = from + i as u64;
        let box_size = u32::from_be_bytes([w[0], w[1], w[2], w[3]]);
        (&w[4..8] == b"ftyp" && start > 0 && (8..=64).contains(&box_size)).then_some(start)
    })
}

/// Apple Live Photo çiftleri: aynı klasörde aynı adlı (büyük/küçük harf duyarsız) HEIC/HEIF/JPEG
/// fotoğraf ile en çok [`LIVE_MAX_MS`] süren MOV/MP4 videosu. Fotoğraf canlı olur, video listeden
/// çıkar (ızgarada ayrıca görünmez). Sıra korunur.
pub fn pair_live_photos(photos: Vec<Photo>) -> Vec<Photo> {
    let stem_key = |p: &Photo| -> Option<(String, String)> {
        let dot = p.name.rfind('.')?;
        Some((p.folder.clone(), to_lower(&p.name[..dot])))
    };
    let mut videos: HashMap<(String, String), usize> = HashMap::new();
    for (i, p) in photos.iter().enumerate() {
        let ext = to_lower(suffix(&p.name));
        if p.is_video()
            && matches!(ext.as_str(), "mov" | "mp4")
            && p.duration_ms > 0
            && p.duration_ms <= LIVE_MAX_MS
        {
            if let Some(k) = stem_key(p) {
                videos.insert(k, i);
            }
        }
    }
    if videos.is_empty() {
        return photos;
    }
    let mut hidden = vec![false; photos.len()];
    let mut pairs: Vec<(usize, String)> = Vec::new();
    for (i, p) in photos.iter().enumerate() {
        let ext = to_lower(suffix(&p.name));
        if p.is_video() || p.is_live() || !matches!(ext.as_str(), "heic" | "heif" | "jpg" | "jpeg")
        {
            continue;
        }
        if let Some(&v) = stem_key(p).as_ref().and_then(|k| videos.get(k)) {
            if !hidden[v] {
                hidden[v] = true;
                pairs.push((i, photos[v].path.clone()));
            }
        }
    }
    let mut photos = photos;
    for (i, video) in pairs {
        photos[i].live = Live::Paired(video);
    }
    photos
        .into_iter()
        .zip(hidden)
        .filter_map(|(p, h)| (!h).then_some(p))
        .collect()
}

/// [`scan_folders`] gibi, ama Live Photo çiftleri birleştirilmemiş ham liste (indeks bunu saklar;
/// birleştirme [`pair_live_photos`] ile yapılır). Dosyalar birkaç iş parçacığında okunur.
///
/// * `cache`: önceki taramanın indeksi; değişmemiş dosyalar ondan alınır.
/// * `progress`: `(okunan, toplam)` dosya sayısı (herhangi bir iş parçacığından, sık çağrılır).
/// * `cancelled`: `true` dönerse tarama bırakılır ve boş liste gelir.
///
/// Dosya başına iş bağımsız olduğundan sonuç, sıralamadan önce bulunuş sırasına geri alınır; böylece
/// eşit tarihli ve aynı yollu girdilerin (iç içe kökler) sırası tek iş parçacıklı taramayla aynı kalır.
pub fn scan_folders_with(
    folders: &[String],
    cache: Option<&Index>,
    progress: &(dyn Fn(usize, usize) + Sync),
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Vec<Photo> {
    let files = candidate_files(folders);
    let total = files.len();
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
            if let Some(p) = read_photo(path.clone(), root, cache) {
                local.push((i, p));
            }
            progress(done.fetch_add(1, Ordering::Relaxed) + 1, total);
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
    sort_photos(&mut out);
    out
}

/// mode: "years" | "months" | "days" (başka her değer "months" gibi davranır). Etiketler İngilizce.
pub fn group_photos<'a, I>(photos: I, mode: &str) -> Vec<Group<'a>>
where
    I: IntoIterator<Item = &'a Photo>,
{
    group_photos_in(photos, mode, Lang::En)
}

/// [`group_photos`], etiketler verilen dilde ("July 2, 2024" / "2 Temmuz 2024").
pub fn group_photos_in<'a, I>(photos: I, mode: &str, lang: Lang) -> Vec<Group<'a>>
where
    I: IntoIterator<Item = &'a Photo>,
{
    let label_of = |d: &NaiveDateTime| -> String {
        let month = lang.month(d.month0());
        match (mode, lang) {
            ("years", _) => d.year().to_string(),
            ("days", Lang::En) => format!("{month} {}, {}", d.day(), d.year()),
            ("days", Lang::Tr) => format!("{} {month} {}", d.day(), d.year()),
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
        let videos = g.photos.iter().filter(|p| p.is_video()).count();
        g.subtitle = lang.media_count(g.photos.len() - videos, videos);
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
            "photos" => !p.is_video(),
            "videos" => p.is_video(),
            "util:live" => p.is_live(),
            "util:360" => p.spherical,
            "source" | "album" => p.root == value,
            "util:panoramas" => !p.is_video() && p.aspect() >= 2.0,
            "util:screenshots" => {
                let n = to_lower(&p.name);
                !p.is_video() && (n.contains("screenshot") || n.contains("ekran"))
            }
            _ => true, // library
        };
        if keep {
            out.push(p);
        }
    }
    out
}

/// Dosya adında ve dosyanın bulunduğu klasörün adında arar (tam yolda değil: "home" ya da kullanıcı
/// adı her şeyi bulmasın). Büyük/küçük harf ve Türkçe I/İ/ı/i ayrımı yok sayılır; baştaki ve
/// sondaki boşluklar atılır. Boş metin hepsini döndürür.
pub fn apply_search<'a>(photos: &[&'a Photo], text: &str) -> Vec<&'a Photo> {
    let s = search_fold(text.trim());
    if s.is_empty() {
        return photos.to_vec();
    }
    photos
        .iter()
        .copied()
        .filter(|p| {
            search_fold(&p.name).contains(&s) || search_fold(file_name(&p.folder)).contains(&s)
        })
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
            kind: Kind::Photo,
            live: Live::None,
            spherical: false,
            duration_ms: 0,
            path: path.into(),
            root: root.into(),
            folder: "/x/Dizin".into(),
            name: name.into(),
            size: 1,
            modified_ns: 0,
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
        assert!(!is_image_file(".jpg"));
        assert!(!is_image_file("a/.JPG"));
        assert!(is_image_file("a.jpg"));
        assert!(is_image_file(".gizli.jpg"));
        assert!(is_image_file("a/B.JPEG"));
        assert!(!is_image_file("t."));
        assert!(!is_image_file("s.jpg.txt"));
        assert!(!is_image_file("ğ.jpg.İ"));
        assert!(is_video_file("a/Klip.MP4"));
        assert!(is_video_file("b.mkv"));
        assert!(!is_video_file(".mov"));
        assert!(!is_image_file("b.mkv"));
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
        let tr = group_photos_in(&ps, "days", Lang::Tr);
        assert_eq!(tr[0].label, "2 Temmuz 2024");
        assert_eq!(tr[0].subtitle, "1 fotoğraf");
        assert_eq!(
            group_photos_in(&ps, "months", Lang::Tr)[0].label,
            "Temmuz 2024"
        );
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
        let mut with_video = ps.clone();
        with_video[2].kind = Kind::Video;
        assert_eq!(
            paths(apply_filter(&with_video, "videos", "", &fav, &del)),
            ["c"]
        );
        assert_eq!(
            paths(apply_filter(&with_video, "photos", "", &fav, &del)),
            ["a"]
        );
        assert_eq!(
            paths(apply_filter(&with_video, "library", "", &fav, &del)),
            ["a", "c"]
        );
        let mut special = ps.clone();
        special[0].live = Live::Embedded(10);
        special[2].spherical = true;
        assert_eq!(
            paths(apply_filter(&special, "util:live", "", &fav, &del)),
            ["a"]
        );
        assert_eq!(
            paths(apply_filter(&special, "util:360", "", &fav, &del)),
            ["c"]
        );
        let all: Vec<&Photo> = ps.iter().collect();
        assert_eq!(apply_search(&all, "").len(), 3);
        assert_eq!(apply_search(&all, "  ").len(), 3);
        assert_eq!(apply_search(&all, "DIZİN").len(), 3); // klasör adı "Dizin"
        assert_eq!(apply_search(&all, " dizin ").len(), 3);
        assert_eq!(apply_search(&all, "/x").len(), 0); // tam yolda aranmaz
        assert_eq!(paths(apply_search(&all, "EKRAN")), ["a"]);
    }

    #[test]
    fn live_photo_pairs() {
        let mk = |name: &str, kind: Kind, ms: i64| {
            let mut p = photo(&format!("/r/{name}"), "/r", name, (2024, 1, 1), (4, 3));
            p.folder = "/r".into();
            p.kind = kind;
            p.duration_ms = ms;
            p
        };
        let list = vec![
            mk("IMG_1.HEIC", Kind::Photo, 0),
            mk("img_1.mov", Kind::Video, 2_900),
            mk("IMG_2.jpg", Kind::Photo, 0),
            mk("IMG_2.MOV", Kind::Video, 45_000), // uzun: ayrı video
            mk("IMG_3.png", Kind::Photo, 0),
            mk("IMG_3.mov", Kind::Video, 2_000), // PNG canlı değil
        ];
        let out = pair_live_photos(list);
        let names: Vec<&str> = out.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "IMG_1.HEIC",
                "IMG_2.jpg",
                "IMG_2.MOV",
                "IMG_3.png",
                "IMG_3.mov"
            ]
        );
        assert_eq!(out[0].live, Live::Paired("/r/img_1.mov".into()));
        assert!(!out[1].is_live());
    }

    #[test]
    fn dir_path_and_absolute() {
        assert_eq!(dir_path("a/"), "a");
        assert_eq!(dir_path("/"), "/");
        assert_eq!(absolute_dir("/a//b/c.jpg"), "/a/b");
        assert_eq!(absolute_dir("/c.jpg"), "/");
    }
}
