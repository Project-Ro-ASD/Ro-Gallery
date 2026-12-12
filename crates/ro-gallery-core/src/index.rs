//! Kalıcı kitaplık indeksi: bir önceki taramanın sonucu.
//!
//! Açılışta kitaplık bu dosyadan anında gösterilir; arka plandaki tarama boyutu ve değişiklik
//! zamanı aynı kalan dosyaların EXIF ve görsel boyutunu yeniden okumaz. Böylece on binlerce
//! fotoğraflık kitaplıkta açılış, dosyaları tek tek açmayı beklemez.
//!
//! Biçim: `ro-gallery-index 3\n` başlığı, ardından her kayıt için 11 alan, her alan `\0` ile biter:
//! kök, yol, boyut, değişiklik zamanı (ns), tarih (yerel saat, ms), genişlik, yükseklik,
//! tür (0 fotoğraf, 1 video), süre (ms), gömülü hareketli video başlangıcı (yoksa -1), 360° (0/1).
//! İndeks taramanın ham sonucudur (Live Photo çiftleri birleştirilmeden önce). Eski sürümlerin
//! dosyası yok sayılır ve yeniden yazılır.
//! Yollar `\0` içeremez, sayılar da içermez; bu yüzden kaçış gerekmez. Bozuk ya da başka sürüme
//! ait dosya yok sayılır (indeks yalnızca bir önbellektir). Yazım geçici dosya + `rename` ile
//! atomiktir; dosya 0600, dizin 0700 izinlidir.

use crate::library::{Kind, Live, Photo};
use chrono::DateTime;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const HEADER: &[u8] = b"ro-gallery-index 3\n";
const FIELDS: usize = 11;
/// Bundan büyük dosya bozuk sayılır (milyonlarca fotoğraf bile bunun çok altında kalır).
const MAX_BYTES: u64 = 256 * 1024 * 1024;
/// Aynı süreçteki kayıtlar sırayla yazılır (iki tarama üst üste bitebilir).
static SAVE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
static SAVE_SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// İndeksteki bir dosyanın, yeniden okumadan kullanılabilecek bilgisi.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub root: String,
    pub size: u64,
    pub modified_ns: i64,
    pub dt_ms: i64,
    pub width: i32,
    pub height: i32,
    pub kind: Kind,
    pub duration_ms: i64,
    /// Android hareketli fotoğrafta gömülü videonun başlangıcı.
    pub motion_start: Option<u64>,
    pub spherical: bool,
}

/// Yola göre indeks.
#[derive(Debug, Default)]
pub struct Index {
    entries: HashMap<String, Entry>,
}

impl Index {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Dosya değişmemişse (aynı boyut ve değişiklik zamanı) kayıtlı bilgisi.
    pub fn fresh(&self, path: &str, size: u64, modified_ns: i64) -> Option<&Entry> {
        self.entries
            .get(path)
            .filter(|e| e.size == size && e.modified_ns == modified_ns)
    }

    /// Taranmış fotoğraflardan indeks.
    pub fn from_photos(photos: &[Photo]) -> Self {
        let entries = photos
            .iter()
            .map(|p| {
                (
                    p.path.clone(),
                    Entry {
                        root: p.root.clone(),
                        size: p.size,
                        modified_ns: p.modified_ns,
                        dt_ms: p.dt.and_utc().timestamp_millis(),
                        width: p.width,
                        height: p.height,
                        kind: p.kind,
                        duration_ms: p.duration_ms,
                        motion_start: match p.live {
                            Live::Embedded(start) => Some(start),
                            _ => None,
                        },
                        spherical: p.spherical,
                    },
                )
            })
            .collect();
        Self { entries }
    }

    /// Kökü `roots` içinde olan kayıtlardan fotoğraf listesi (tarama sırasıyla sıralı).
    pub fn photos(&self, roots: &[String]) -> Vec<Photo> {
        let mut out: Vec<Photo> = self
            .entries
            .iter()
            .filter(|(_, e)| roots.contains(&e.root))
            .filter_map(|(path, e)| crate::library::photo_from_entry(path.clone(), e))
            .collect();
        crate::library::sort_photos(&mut out);
        out
    }

    /// Dosyadan okur; yoksa, bozuksa ya da başka biçimdeyse boş indeks.
    pub fn load(path: &Path) -> Self {
        let small = fs::metadata(path).is_ok_and(|m| m.len() <= MAX_BYTES);
        small
            .then(|| fs::read(path).ok())
            .flatten()
            .and_then(|bytes| Self::parse(&bytes))
            .unwrap_or_default()
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let body = bytes.strip_prefix(HEADER)?;
        if body.is_empty() {
            return Some(Self::default());
        }
        // Her alan \0 ile biter: son alanı kesik (yarım yazılmış) dosya reddedilir.
        let body = body.strip_suffix(b"\0")?;
        let fields: Vec<&[u8]> = body.split(|&b| b == 0).collect();
        let (records, rest) = fields.as_chunks::<FIELDS>();
        if !rest.is_empty() {
            return None;
        }
        let text = |f: &[u8]| std::str::from_utf8(f).ok().map(str::to_owned);
        let num = |f: &[u8]| std::str::from_utf8(f).ok()?.parse::<i64>().ok();
        let mut entries = HashMap::with_capacity(records.len());
        for [root, path, size, modified, dt, width, height, kind, duration, motion, spherical] in
            records
        {
            let path = text(path)?;
            let entry = Entry {
                root: text(root)?,
                size: u64::try_from(num(size)?).ok()?,
                modified_ns: num(modified)?,
                dt_ms: num(dt)?,
                width: i32::try_from(num(width)?).ok()?,
                height: i32::try_from(num(height)?).ok()?,
                kind: match num(kind)? {
                    0 => Kind::Photo,
                    1 => Kind::Video,
                    _ => return None,
                },
                duration_ms: num(duration)?.max(0),
                motion_start: match num(motion)? {
                    -1 => None,
                    n => Some(u64::try_from(n).ok()?),
                },
                spherical: match num(spherical)? {
                    0 => false,
                    1 => true,
                    _ => return None,
                },
            };
            DateTime::from_timestamp_millis(entry.dt_ms)?;
            entries.insert(path, entry);
        }
        Some(Self { entries })
    }

    fn serialize(&self) -> Vec<u8> {
        let mut out = HEADER.to_vec();
        let mut keys: Vec<&String> = self.entries.keys().collect();
        keys.sort();
        for path in keys {
            let e = &self.entries[path];
            for field in [
                e.root.clone(),
                path.clone(),
                e.size.to_string(),
                e.modified_ns.to_string(),
                e.dt_ms.to_string(),
                e.width.to_string(),
                e.height.to_string(),
                u8::from(e.kind == Kind::Video).to_string(),
                e.duration_ms.to_string(),
                e.motion_start
                    .map_or_else(|| "-1".to_owned(), |s| s.to_string()),
                u8::from(e.spherical).to_string(),
            ] {
                out.extend_from_slice(field.as_bytes());
                out.push(0);
            }
        }
        out
    }

    /// Atomik olarak yazar. Yolu `\0` içeren (olamaz) kayıtlar atlanır.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let dir = path.parent().unwrap_or(Path::new("."));
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        let _guard = SAVE_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let tmp: PathBuf = dir.join(format!(
            ".{}.{}.{}.tmp",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("index"),
            std::process::id(),
            SAVE_SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| {
            f.write_all(&self.serialize())?;
            f.sync_all()?;
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn photo(path: &str, root: &str, w: i32) -> Photo {
        Photo {
            kind: Kind::Photo,
            live: Live::None,
            spherical: false,
            duration_ms: 0,
            path: path.into(),
            root: root.into(),
            folder: "/r".into(),
            name: "a.jpg".into(),
            size: 42,
            modified_ns: 1_700_000_000_123_456_789,
            dt: NaiveDate::from_ymd_opt(2024, 7, 15)
                .unwrap()
                .and_hms_milli_opt(10, 0, 0, 250)
                .unwrap(),
            width: w,
            height: 3,
        }
    }

    #[test]
    fn roundtrip_and_freshness() {
        let dir =
            std::env::temp_dir().join(format!("ro-gallery-index-test-{}", std::process::id()));
        let file = dir.join("library-index");
        let photos = vec![
            photo("/r/a\nb.jpg", "/r", 4),
            photo("/r/ç ğ.jpg", "/r", 0),
            photo("/s/x.jpg", "/s", 5),
        ];
        let mut photos = photos;
        photos[2].kind = Kind::Video;
        photos[2].duration_ms = 83_500;
        photos[2].spherical = true;
        photos[0].live = Live::Embedded(777);
        Index::from_photos(&photos).save(&file).unwrap();
        let mode = fs::metadata(&file).unwrap().permissions();
        assert_eq!(
            std::os::unix::fs::PermissionsExt::mode(&mode) & 0o777,
            0o600
        );
        let idx = Index::load(&file);
        assert_eq!(idx.len(), 3);
        assert!(idx
            .fresh("/r/a\nb.jpg", 42, 1_700_000_000_123_456_789)
            .is_some());
        assert!(idx
            .fresh("/r/a\nb.jpg", 43, 1_700_000_000_123_456_789)
            .is_none());
        assert!(idx.fresh("/r/a\nb.jpg", 42, 1).is_none());
        let back = idx.photos(&["/r".to_owned()]);
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].dt, photos[0].dt);
        assert!(back.iter().any(|p| p.is_unreadable()));
        let video = idx.photos(&["/s".to_owned()]);
        assert_eq!((video[0].kind, video[0].duration_ms), (Kind::Video, 83_500));
        assert!(video[0].spherical);
        assert!(back.iter().any(|p| p.live == Live::Embedded(777)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_files_are_ignored() {
        for bytes in [
            &b""[..],
            b"baska\n",
            b"ro-gallery-index 3\nkok\0yol\0",
            b"ro-gallery-index 3\nk\x00y\x00x\x001\x001\x001\x001\x00",
            b"ro-gallery-index 3\nk\x00y\x00-1\x001\x001\x001\x001\x00",
            // Son alan kesik: sondaki \0 yok.
            b"ro-gallery-index 3\nk\x00y\x001\x001\x001\x00400\x0040",
        ] {
            let parsed = Index::parse(bytes);
            assert!(parsed.is_none() || parsed.unwrap().is_empty());
        }
        assert!(Index::parse(b"ro-gallery-index 3\n").unwrap().is_empty());
        // Eski sürümün dosyası yok sayılır.
        assert!(Index::parse(b"ro-gallery-index 1\n").is_none());
    }
}
