//! Video üst verisi ve küçük resim karesi (FFmpeg ince kabuğu, `shim/video_shim.cpp`).

#![allow(unsafe_code)] // cxx köprüsünün ürettiği kod; elle yazılmış unsafe yoktur.

use chrono::{DateTime, Local, NaiveDateTime};

#[cxx::bridge(namespace = "ro")]
mod ffi {
    /// `probe_video` sonucu; açılamazsa `ok == false`.
    struct VideoInfo {
        ok: bool,
        /// Döndürme uygulanmış görüntü boyutu.
        width: i32,
        height: i32,
        /// Saat yönünde 0, 90, 180 ya da 270.
        rotation: i32,
        duration_ms: i64,
        /// Kapsayıcının çekim tarihi etiketi (ISO 8601, olduğu gibi); yoksa boş.
        created: String,
        /// FFmpeg'in kodek adı ("h264", "hevc", "vp9"...).
        codec: String,
        /// Bu sistemde çözücüsü var mı.
        decodable: bool,
        /// Eşdörtgen 360° video.
        spherical: bool,
    }

    unsafe extern "C++" {
        include!("ro-gallery-core/shim/video_shim.h");

        type ThumbImage = crate::qt::ThumbImage;

        fn probe_video(path: &str) -> VideoInfo;
        fn video_frame(path: &str, max_side: i32) -> UniquePtr<ThumbImage>;
    }
}

/// Bir videonun kitaplık için gereken bilgisi.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoMeta {
    pub width: i32,
    pub height: i32,
    pub duration_ms: i64,
    /// Kapsayıcıdaki çekim tarihi (yerel saat); yoksa `None`.
    pub created: Option<NaiveDateTime>,
    /// FFmpeg'in kodek adı.
    pub codec: String,
    /// Bu sistemde çözücüsü var mı.
    pub decodable: bool,
    /// Eşdörtgen 360° video.
    pub spherical: bool,
}

/// Videoyu FFmpeg ile açar; video akışı olmayan ya da açılamayan dosya `None`.
pub fn probe(path: &str) -> Option<VideoMeta> {
    let info = ffi::probe_video(path);
    info.ok.then(|| VideoMeta {
        width: info.width,
        height: info.height,
        duration_ms: info.duration_ms.max(0),
        created: parse_created(&info.created),
        codec: info.codec,
        decodable: info.decodable,
        spherical: info.spherical,
    })
}

/// Kullanıcıya gösterilecek kodek adı ("hevc" → "H.265/HEVC").
pub fn codec_display_name(codec: &str) -> String {
    match codec {
        "hevc" => "H.265/HEVC".to_owned(),
        "h264" => "H.264/AVC".to_owned(),
        "vvc" => "H.266/VVC".to_owned(),
        "av1" => "AV1".to_owned(),
        "vp9" => "VP9".to_owned(),
        "vp8" => "VP8".to_owned(),
        "mpeg4" => "MPEG-4 Part 2".to_owned(),
        "mpeg2video" => "MPEG-2".to_owned(),
        "prores" => "Apple ProRes".to_owned(),
        "dnxhd" => "Avid DNxHD".to_owned(),
        other => other.to_uppercase(),
    }
}

/// Küçük resim için tek kare (en uzun kenarı en çok `max_side`, döndürülmüş).
pub fn frame(path: &str, max_side: i32) -> Option<cxx::UniquePtr<crate::qt::ThumbImage>> {
    let img = ffi::video_frame(path, max_side);
    (!img.is_null()).then_some(img)
}

/// Kapsayıcı tarih etiketini yerel saate çevirir.
///
/// * `2024-07-15T10:00:00.000000Z` (MP4/MKV `creation_time`, UTC),
/// * `2024-07-15T13:00:00+0300` (QuickTime `creationdate`, telefonun yerel saati ve ofseti),
/// * `2024-07-15 10:00:00` (bazı kameralar; saat dilimi yok, yerel kabul edilir).
///
/// Kodlayıcıların boş bıraktığı sıfır tarihler (1904/1970 başlangıcı) yok sayılır.
pub fn parse_created(s: &str) -> Option<NaiveDateTime> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let dt = DateTime::parse_from_rfc3339(s)
        .or_else(|_| DateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%z"))
        .or_else(|_| DateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f%z"))
        .map(|d| d.with_timezone(&Local).naive_local())
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S"))
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S"))
        .ok()?;
    (chrono::Datelike::year(&dt) > 1971).then_some(dt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[test]
    fn container_dates() {
        let utc = Utc.with_ymd_and_hms(2024, 7, 15, 10, 0, 0).unwrap();
        let local = utc.with_timezone(&Local).naive_local();
        assert_eq!(parse_created("2024-07-15T10:00:00.000000Z"), Some(local));
        assert_eq!(parse_created("2024-07-15T13:00:00+0300"), Some(local));
        assert_eq!(parse_created("2024-07-15T13:00:00+03:00"), Some(local));
        assert_eq!(
            parse_created("2024-07-15 10:00:00").map(|d| d.to_string()),
            Some("2024-07-15 10:00:00".to_owned())
        );
        assert_eq!(parse_created("1970-01-01T00:00:00.000000Z"), None);
        assert_eq!(parse_created("1904-01-01T00:00:00Z"), None);
        assert_eq!(parse_created(""), None);
        assert_eq!(parse_created("çöp"), None);
    }

    #[test]
    fn codec_names() {
        assert_eq!(codec_display_name("hevc"), "H.265/HEVC");
        assert_eq!(codec_display_name("wmv3"), "WMV3");
    }
}
