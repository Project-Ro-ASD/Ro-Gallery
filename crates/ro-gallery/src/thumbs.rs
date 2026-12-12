//! freedesktop küçük resim önbelleği (Thumbnail Managing Standard).
//!
//! * Dizin: `$XDG_CACHE_HOME/thumbnails` (yoksa `~/.cache/thumbnails`), `large` (256 px) ve
//!   `x-large` (512 px) kovaları; Dolphin'in ürettikleri aynen yeniden kullanılır.
//! * Dosya adı: dosya adresinin (`file://...`, yüzde kodlu) MD5'i + `.png`.
//! * PNG'nin `Thumb::URI` ve `Thumb::MTime` tEXt parçaları; MTime dosyanınkinden farklıysa yeniden üretilir.
//! * Çözülemeyen dosyalar `fail/ro-gallery-<sürüm>/` altına işaretlenir ve tekrar denenmez.
//!
//! Fotoğraflar Qt ile (çekirdekteki kabuk: `QImageReader::setScaledSize`, otomatik döndürme),
//! videolar FFmpeg ile (başa yakın bir kare, döndürmesi uygulanmış) çözülür. PNG yazımı/okuması
//! saf Rust'tadır. Video küçük resimleri de aynı freedesktop önbelleğindedir (Dolphin'inkiler geçerlidir).

use crate::fmt::file_uri;
use md5::{Digest, Md5};
use ro_gallery_core::{library, qt, video};
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, BufWriter};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bucket {
    Large,
    XLarge,
}

impl Bucket {
    pub const fn side(self) -> i32 {
        match self {
            Bucket::Large => 256,
            Bucket::XLarge => 512,
        }
    }

    pub const fn dir(self) -> &'static str {
        match self {
            Bucket::Large => "large",
            Bucket::XLarge => "x-large",
        }
    }
}

/// Bir hücre için gereken kova: en uzun kenar (cihaz pikseli) `large`ın (256 px) 1,5 katına kadar
/// çıkıyorsa `large` yeter (küçük bir bulanıklık, 512 px üretmekten ucuzdur).
pub fn bucket_for(longest_side_px: f64) -> Bucket {
    if longest_side_px <= 384.0 {
        Bucket::Large
    } else {
        Bucket::XLarge
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ready(Bucket),
    Failed,
}

pub struct Thumbnailer {
    root: PathBuf,
    version: &'static str,
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

impl Thumbnailer {
    pub fn new(version: &'static str) -> Self {
        Self::with_root(cache_root(), version)
    }

    pub fn with_root(root: PathBuf, version: &'static str) -> Self {
        Self { root, version }
    }

    fn name(path: &str) -> String {
        name_for_uri(&file_uri(path))
    }

    /// Verilen kovadaki küçük resim dosyası (var olup olmadığına bakılmaz).
    pub fn file_for(&self, bucket: Bucket, path: &str) -> PathBuf {
        self.root.join(bucket.dir()).join(Self::name(path))
    }

    fn fail_file(&self, path: &str) -> PathBuf {
        self.root
            .join("fail")
            .join(format!("ro-gallery-{}", self.version))
            .join(Self::name(path))
    }

    /// Kovadaki geçerli bir küçük resim varsa kullanılır, yoksa üretilir. Çalışan iş parçacığında çağrılır.
    pub fn ensure(&self, path: &str, need: Bucket) -> Outcome {
        let Some(mtime) = mtime_secs(path) else {
            return Outcome::Failed;
        };
        let candidates: &[Bucket] = match need {
            Bucket::Large => &[Bucket::Large, Bucket::XLarge],
            Bucket::XLarge => &[Bucket::XLarge],
        };
        for &b in candidates {
            if is_valid(&self.file_for(b, path), mtime) {
                return Outcome::Ready(b);
            }
        }
        let fail = self.fail_file(path);
        if is_valid(&fail, mtime) {
            return Outcome::Failed;
        }
        let uri = file_uri(path);
        let decoded = if library::is_video_file(path) {
            video::frame(path, need.side())
        } else {
            qt::load_scaled(path, need.side())
        };
        let Some(img) = decoded else {
            let _ = write_png(&fail, 1, 1, &[0, 0, 0, 0], &self.texts(&uri, mtime));
            return Outcome::Failed;
        };
        let (w, h) = (img.width(), img.height());
        let (Ok(w), Ok(h)) = (u32::try_from(w), u32::try_from(h)) else {
            return Outcome::Failed;
        };
        match write_png(
            &self.file_for(need, path),
            w,
            h,
            img.rgba(),
            &self.texts(&uri, mtime),
        ) {
            Ok(()) => Outcome::Ready(need),
            Err(_) => Outcome::Failed,
        }
    }

    fn texts(&self, uri: &str, mtime: i64) -> Vec<(&'static str, String)> {
        vec![
            ("Thumb::URI", uri.to_owned()),
            ("Thumb::MTime", mtime.to_string()),
            ("Software", format!("Ro-Gallery {}", self.version)),
        ]
    }
}

/// `$XDG_CACHE_HOME` (yoksa `~/.cache`).
pub fn cache_base() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn cache_root() -> PathBuf {
    cache_base().join("thumbnails")
}

pub fn name_for_uri(uri: &str) -> String {
    let digest = Md5::digest(uri.as_bytes());
    let mut s = String::with_capacity(36);
    for b in digest {
        s.push_str(&format!("{b:02x}"));
    }
    s.push_str(".png");
    s
}

fn mtime_secs(path: &str) -> Option<i64> {
    let m = fs::metadata(path).ok()?.modified().ok()?;
    match m.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).ok(),
        Err(e) => i64::try_from(e.duration().as_secs()).ok().map(|v| -v),
    }
}

/// PNG üst bilgisindeki `Thumb::MTime` dosyanınkiyle aynıysa geçerlidir (yalnızca başlık okunur).
fn is_valid(file: &Path, mtime: i64) -> bool {
    let Ok(f) = File::open(file) else {
        return false;
    };
    let Ok(reader) = png::Decoder::new(BufReader::with_capacity(8192, f)).read_info() else {
        return false;
    };
    reader
        .info()
        .uncompressed_latin1_text
        .iter()
        .any(|t| t.keyword == "Thumb::MTime" && t.text.trim().parse::<i64>() == Ok(mtime))
}

fn write_png(
    file: &Path,
    w: u32,
    h: u32,
    rgba: &[u8],
    texts: &[(&'static str, String)],
) -> Result<(), String> {
    let dir = file.parent().ok_or("dizin yok")?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(|e| e.to_string())?;
    let tmp = dir.join(format!(
        ".tmp-{}-{}",
        std::process::id(),
        TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| -> Result<(), String> {
        let f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        let mut enc = png::Encoder::new(BufWriter::new(f), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        for (k, v) in texts {
            enc.add_text_chunk((*k).to_owned(), v.clone())
                .map_err(|e| e.to_string())?;
        }
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(rgba).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        Ok(())
    })();
    let result = result.and_then(|()| fs::rename(&tmp, file).map_err(|e| e.to_string()));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_name_is_hex_of_the_uri() {
        // `echo -n file:///home/jens/photo/me.png | md5sum` ile doğrulanmış değer.
        assert_eq!(
            name_for_uri("file:///home/jens/photo/me.png"),
            "d40775e596682f2a16d1b834c221c0a2.png"
        );
    }

    #[test]
    fn buckets() {
        assert_eq!(bucket_for(190.0), Bucket::Large);
        assert_eq!(bucket_for(384.0), Bucket::Large);
        assert_eq!(bucket_for(400.0), Bucket::XLarge);
        assert_eq!(Bucket::Large.dir(), "large");
        assert_eq!(Bucket::XLarge.side(), 512);
    }

    #[test]
    fn png_roundtrip_validates_mtime() {
        let dir = std::env::temp_dir().join(format!("ro-gallery-test-{}", std::process::id()));
        let file = dir.join("large").join("x.png");
        write_png(
            &file,
            2,
            2,
            &[255; 16],
            &[
                ("Thumb::URI", "file:///x".into()),
                ("Thumb::MTime", "1234".into()),
            ],
        )
        .unwrap();
        assert!(is_valid(&file, 1234));
        assert!(!is_valid(&file, 1235));
        assert!(!is_valid(&dir.join("yok.png"), 1234));
        let _ = fs::remove_dir_all(&dir);
    }
}
