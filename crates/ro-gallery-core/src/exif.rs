//! EXIF tarihi okuma (C++ sürümündeki `src/exifdate.cpp` ile aynı ayrıştırma, ama bellek güvenli).
//!
//! Öncelik çekim anıdır: Exif alt IFD `DateTimeOriginal` (0x9003), sonra `DateTimeDigitized`
//! (0x9004), en son IFD0 `DateTime` (0x0132, dosyanın düzenlendiği an). Geçersiz bir değer
//! (ör. `0000:00:00 00:00:00`) atlanır ve sıradakine bakılır.
//! Ayrıntılı tür/sayı denetimi yoktur: değer her zaman 19 baytlık Latin-1 metindir.
//!
//! C++ sürümündeki sınır dışı okumalar burada `None` döner. Hiçbir girdi panik yaratmaz.

use chrono::{Duration, Local, NaiveDate, NaiveDateTime, TimeZone};
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Dosyadan en çok bu kadar bayt okunur.
const READ_LIMIT: u64 = 512 * 1024;
/// EXIF tarih değeri her zaman bu uzunlukta okunur ("yyyy:MM:dd hh:mm:ss").
const DATE_LEN: usize = 19;

fn rd16(b: &[u8], off: u64, be: bool) -> Option<u16> {
    let off = usize::try_from(off).ok()?;
    let end = off.checked_add(2)?;
    let s: [u8; 2] = b.get(off..end)?.try_into().ok()?;
    Some(if be {
        u16::from_be_bytes(s)
    } else {
        u16::from_le_bytes(s)
    })
}

fn rd32(b: &[u8], off: u64, be: bool) -> Option<u32> {
    let off = usize::try_from(off).ok()?;
    let end = off.checked_add(4)?;
    let s: [u8; 4] = b.get(off..end)?.try_into().ok()?;
    Some(if be {
        u32::from_be_bytes(s)
    } else {
        u32::from_le_bytes(s)
    })
}

/// TIFF IFD içindeki `tag` etiketinin 19 baytlık tarih metni.
fn find_date_tag(base: &[u8], ifd_off: u32, be: bool, tag: u16) -> Option<[u8; DATE_LEN]> {
    let len = base.len() as u64;
    let ifd = u64::from(ifd_off);
    if ifd + 2 > len {
        return None;
    }
    let count = rd16(base, ifd, be)?;
    for i in 0..u64::from(count) {
        let e = ifd + 2 + i * 12;
        if e + 12 > len {
            break;
        }
        if rd16(base, e, be)? != tag {
            continue;
        }
        let val_off = u64::from(rd32(base, e + 8, be)?);
        if val_off + DATE_LEN as u64 >= len {
            return None;
        }
        let start = usize::try_from(val_off).ok()?;
        let end = start.checked_add(DATE_LEN)?;
        return base.get(start..end)?.try_into().ok();
    }
    None
}

/// IFD0 içindeki Exif alt IFD (0x8769) ofseti.
fn exif_sub_ifd(t: &[u8], ifd0: u32, be: bool) -> Option<u32> {
    let tiff_len = t.len() as u64;
    let ifd = u64::from(ifd0);
    let count = rd16(t, ifd, be)?;
    for i in 0..u64::from(count) {
        let e = ifd + 2 + i * 12;
        if e + 12 > tiff_len {
            break;
        }
        if rd16(t, e, be)? == 0x8769 {
            return rd32(t, e + 8, be);
        }
    }
    None
}

/// "Exif\0\0" başlığıyla başlayan bloktan, öncelik sırasıyla ilk geçerli tarihi çıkarır.
fn parse_exif(base: &[u8]) -> Option<NaiveDateTime> {
    if base.len() < 14 || &base[..6] != b"Exif\0\0" {
        return None;
    }
    let t = &base[6..];
    let be = &t[..2] == b"MM";
    if !be && &t[..2] != b"II" {
        return None;
    }
    let ifd0 = rd32(t, 4, be)?;
    let sub = exif_sub_ifd(t, ifd0, be);
    let candidates = [(sub, 0x9003), (sub, 0x9004), (Some(ifd0), 0x0132)];
    candidates.into_iter().find_map(|(ifd, tag)| {
        find_date_tag(t, ifd?, be, tag)
            .as_ref()
            .and_then(parse_date)
    })
}

/// "yyyy:MM:dd hh:mm:ss" (Latin-1) metnini `QDateTime::fromString` gibi çözer.
/// Geçersiz takvim değerleri reddedilir. Yaz saati atlamasında kalan yerel saatler (ör. 02:30)
/// Qt'deki gibi ileri alınır (03:30).
pub fn parse_date(raw: &[u8; DATE_LEN]) -> Option<NaiveDateTime> {
    const SEPARATORS: [(usize, u8); 5] = [(4, b':'), (7, b':'), (10, b' '), (13, b':'), (16, b':')];
    if SEPARATORS.iter().any(|&(i, c)| raw[i] != c) {
        return None;
    }
    let num = |a: usize, b: usize| -> Option<u32> {
        let digits = &raw[a..b];
        if !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        digits
            .iter()
            .try_fold(0u32, |acc, d| Some(acc * 10 + u32::from(d - b'0')))
    };
    let year = i32::try_from(num(0, 4)?).ok()?;
    if year == 0 {
        return None; // Qt takviminde 0. yıl yoktur.
    }
    let dt = NaiveDate::from_ymd_opt(year, num(5, 7)?, num(8, 10)?)?.and_hms_opt(
        num(11, 13)?,
        num(14, 16)?,
        num(17, 19)?,
    )?;
    Some(resolve_local(dt))
}

/// Yerel saatte bulunmayan bir anı, atlamadan önceki ofsetle yorumlayıp ileri alır.
fn resolve_local(dt: NaiveDateTime) -> NaiveDateTime {
    if Local.from_local_datetime(&dt).earliest().is_some() {
        return dt;
    }
    let before = dt - Duration::hours(3);
    let Some(offset) = Local
        .from_local_datetime(&before)
        .earliest()
        .map(|t| *t.offset())
    else {
        return dt;
    };
    (dt - Duration::seconds(i64::from(offset.local_minus_utc())))
        .and_utc()
        .with_timezone(&Local)
        .naive_local()
}

/// Bellekteki dosya başından (en çok 512 KiB) EXIF tarihini bulur.
pub fn date_from_bytes(head: &[u8]) -> Option<NaiveDateTime> {
    let len = head.len();

    // JPEG: APP1 segmentini bul
    if len > 4 && head[0] == 0xFF && head[1] == 0xD8 {
        let mut pos = 2usize;
        while pos + 4 < len {
            if head[pos] != 0xFF {
                break;
            }
            let marker = head[pos + 1];
            let seg_len = usize::from(u16::from_be_bytes([head[pos + 2], head[pos + 3]]));
            if marker == 0xE1 && pos + 4 + 6 <= len {
                let end = pos + 4 + seg_len.min(len - pos - 4);
                if let Some(dt) = parse_exif(&head[pos + 4..end]) {
                    return Some(dt);
                }
            }
            if marker == 0xDA {
                break; // SOS: veri akışı başlar
            }
            pos += 2 + seg_len;
            if seg_len < 2 {
                break;
            }
        }
    }
    // HEIC/AVIF/PNG gibi diğerleri için tarih etiketi genelde bulunmaz
    if len > 8 && &head[..6] == b"Exif\0\0" {
        return parse_exif(head);
    }
    None
}

/// Dosyanın başı (en çok 512 KiB): EXIF ve XMP buradadır.
pub fn read_head(path: &Path) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let mut head = Vec::new();
    file.take(READ_LIMIT).read_to_end(&mut head).ok()?;
    Some(head)
}

/// Dosyanın EXIF tarihi; yoksa ya da geçersizse `None` (değişiklik zamanına düşmez).
pub fn date_only(path: &Path) -> Option<NaiveDateTime> {
    date_from_bytes(&read_head(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// IFD0'da tek girdili küçük bir little-endian TIFF bloğu kurar.
    fn tiff(tag: u16, val_off: u32, ifd0: u32, total: usize) -> Vec<u8> {
        let mut v = b"Exif\0\0II*\0".to_vec();
        v.extend_from_slice(&ifd0.to_le_bytes());
        v.resize(6 + ifd0 as usize, 0);
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&tag.to_le_bytes());
        v.extend_from_slice(&2u16.to_le_bytes());
        v.extend_from_slice(&20u32.to_le_bytes());
        v.extend_from_slice(&val_off.to_le_bytes());
        v.resize(total.max(v.len()), 0);
        v
    }

    fn with_date(date: &[u8; 19]) -> Vec<u8> {
        let mut v = tiff(0x0132, 30, 8, 0);
        v.resize(6 + 30, 0);
        v.extend_from_slice(date);
        v.push(0);
        v
    }

    fn jpeg(exif: &[u8]) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8, 0xFF, 0xE1];
        v.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        v.extend_from_slice(exif);
        v.extend_from_slice(&[0xFF, 0xDA, 0, 2]);
        v
    }

    #[test]
    fn reads_valid_date() {
        let blob = with_date(b"2024:07:15 10:00:00");
        let dt = date_from_bytes(&jpeg(&blob)).unwrap();
        assert_eq!(dt.to_string(), "2024-07-15 10:00:00");
        assert_eq!(date_from_bytes(&blob), Some(dt)); // yalın "Exif" başlığı
    }

    #[test]
    fn rejects_invalid_dates() {
        for s in [
            b"0000:00:00 00:00:00",
            b"2024:13:01 00:00:00",
            b"2024:02:30 00:00:00",
            b"2024:01:01 24:00:00",
            b"2024:01:01 10:60:00",
            b"2024-01-01 10:00:00",
            b"2024:01:01 1\xB2:00:00",
        ] {
            assert_eq!(parse_date(s), None, "{}", String::from_utf8_lossy(s));
        }
    }

    #[test]
    fn hostile_offsets_never_panic() {
        let huge = u32::MAX;
        for ifd0 in [0u32, 1, 6, 7, 8, 100, 0xFFFF_FFF0, huge - 1, huge] {
            for val in [0u32, 1, 19, 20, 0xFFFF_FFF0, huge - 18, huge - 19, huge] {
                for tag in [0x0132u16, 0x8769, 0x9003] {
                    for total in [0usize, 14, 20, 64, 100] {
                        // Büyük ifd0 için bloğu şişirmeyelim; ofset yine de gövdede yazılır.
                        let small_ifd0 = ifd0.min(40);
                        let mut b = tiff(tag, val, small_ifd0, total);
                        b[10..14].copy_from_slice(&ifd0.to_le_bytes());
                        assert_eq!(date_from_bytes(&b), None);
                        assert_eq!(date_from_bytes(&jpeg(&b)), None);
                    }
                }
            }
        }
    }

    #[test]
    fn huge_entry_counts_and_truncated_data() {
        let mut b = with_date(b"2024:07:15 10:00:00");
        b[6 + 8..6 + 10].copy_from_slice(&u16::MAX.to_le_bytes()); // girdi sayısı
        b[6 + 8 + 2..6 + 8 + 4].copy_from_slice(&0x1234u16.to_le_bytes()); // eşleşmeyen etiket
        assert_eq!(date_from_bytes(&b), None);
        for cut in 0..b.len() {
            let _ = date_from_bytes(&b[..cut]);
            let _ = date_from_bytes(&jpeg(&b[..cut]));
        }
    }

    #[test]
    fn jpeg_segment_edge_cases() {
        // segLen < 2, segLen = 0, 1; kesik başlıklar; tek baytlık dosyalar
        for seg in [0u16, 1, 2, 5, 6, 0xFFFF] {
            let mut v = vec![0xFF, 0xD8, 0xFF, 0xE1];
            v.extend_from_slice(&seg.to_be_bytes());
            v.extend_from_slice(b"Exif\0\0MM\0*\0\0\0\x08");
            assert_eq!(date_from_bytes(&v), None);
            v.extend_from_slice(&[0xFF, 0xE1, 0, 0]);
            assert_eq!(date_from_bytes(&v), None);
        }
        for n in 0..8 {
            assert_eq!(
                date_from_bytes(&[0xFF, 0xD8, 0xFF, 0xE1, 0xFF, 0xFF, 0, 0][..n]),
                None
            );
        }
        assert_eq!(date_from_bytes(&[]), None);
    }

    /// IFD0'da DateTime ve Exif alt IFD bağı, alt IFD'de DateTimeOriginal olan blok.
    fn with_both(datetime: &[u8; 19], original: &[u8; 19]) -> Vec<u8> {
        // TIFF düzeni: başlık(8) | IFD0: 2 girdi (30) @8 | alt IFD: 1 girdi (18) @38 | veriler @56, @76
        let mut t = b"II*\0".to_vec();
        t.extend_from_slice(&8u32.to_le_bytes());
        t.extend_from_slice(&2u16.to_le_bytes());
        for (tag, kind, count, val) in [(0x0132u16, 2u16, 20u32, 56u32), (0x8769, 4, 1, 38)] {
            t.extend_from_slice(&tag.to_le_bytes());
            t.extend_from_slice(&kind.to_le_bytes());
            t.extend_from_slice(&count.to_le_bytes());
            t.extend_from_slice(&val.to_le_bytes());
        }
        t.extend_from_slice(&0u32.to_le_bytes());
        t.extend_from_slice(&1u16.to_le_bytes());
        t.extend_from_slice(&0x9003u16.to_le_bytes());
        t.extend_from_slice(&2u16.to_le_bytes());
        t.extend_from_slice(&20u32.to_le_bytes());
        t.extend_from_slice(&76u32.to_le_bytes());
        t.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(t.len(), 56);
        t.extend_from_slice(datetime);
        t.push(0);
        t.extend_from_slice(original);
        t.push(0);
        t.extend_from_slice(&[0; 4]);
        let mut v = b"Exif\0\0".to_vec();
        v.extend_from_slice(&t);
        v
    }

    #[test]
    fn capture_time_wins_over_file_time() {
        let blob = with_both(b"2025:01:02 09:00:00", b"2024:07:15 20:30:00");
        let dt = date_from_bytes(&jpeg(&blob)).unwrap();
        assert_eq!(dt.to_string(), "2024-07-15 20:30:00");
    }

    #[test]
    fn invalid_value_falls_through_to_the_next_tag() {
        let blob = with_both(b"2025:01:02 09:00:00", b"0000:00:00 00:00:00");
        assert_eq!(
            date_from_bytes(&blob).unwrap().to_string(),
            "2025-01-02 09:00:00"
        );
        assert_eq!(date_from_bytes(&with_date(b"0000:00:00 00:00:00")), None);
    }
}
