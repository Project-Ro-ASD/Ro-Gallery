//! Fotoğrafın XMP paketinden iki işaret: Android hareketli fotoğraf (Motion Photo) ve 360°
//! (Photo Sphere). XMP, EXIF için zaten okunan dosya başındadır (JPEG APP1); ayrı okuma gerekmez.
//!
//! * Motion Photo: `GCamera:MotionPhoto="1"` (yeni) ya da `GCamera:MicroVideo="1"` (eski). Video,
//!   JPEG'in sonuna eklenmiş bir MP4'tür; yeri `Container:Directory` içindeki
//!   `Item:Semantic="MotionPhoto"` öğesinin `Item:Length` değerinden (dosya sonundan uzunluk) ya da
//!   `GCamera:MicroVideoOffset`ten (dosya sonundan uzaklık) bulunur.
//! * 360°: `GPano:ProjectionType="equirectangular"` (öznitelik ya da öğe biçiminde).
//!
//! Ayrıştırma basit metin aramasıdır; bozuk XMP hiçbir zaman panik yaratmaz, yalnızca işaret bulunmaz.

/// XMP'den çıkarılan işaretler.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct XmpFlags {
    /// Hareketli fotoğraf (sonuna video eklenmiş).
    pub motion: bool,
    /// Gömülü videonun dosya sonundan uzunluğu (bayt): videonun başı `boyut - uzunluk`.
    pub motion_tail: Option<u64>,
    /// Eşdörtgen (equirectangular) 360° fotoğraf.
    pub spherical: bool,
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// `key="değer"` ya da `<key>değer</key>` biçimindeki ilk değer.
fn value_of<'a>(xmp: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    let mut attr = key.to_vec();
    attr.extend_from_slice(b"=\"");
    if let Some(i) = find(xmp, &attr) {
        let rest = &xmp[i + attr.len()..];
        return rest.iter().position(|&b| b == b'"').map(|end| &rest[..end]);
    }
    let mut open = b"<".to_vec();
    open.extend_from_slice(key);
    open.push(b'>');
    let i = find(xmp, &open)?;
    let rest = &xmp[i + open.len()..];
    rest.iter().position(|&b| b == b'<').map(|end| &rest[..end])
}

fn number(v: &[u8]) -> Option<u64> {
    std::str::from_utf8(v).ok()?.trim().parse().ok()
}

/// `Item:Semantic="MotionPhoto"` öğesinin `Item:Length` değeri.
fn motion_item_length(xmp: &[u8]) -> Option<u64> {
    let at = find(xmp, b"Semantic=\"MotionPhoto\"")?;
    let start = xmp[..at].iter().rposition(|&b| b == b'<')?;
    let end = at + xmp[at..].iter().position(|&b| b == b'>')?;
    value_of(&xmp[start..=end], b"Item:Length").and_then(number)
}

/// Dosya başındaki XMP paketini (varsa) tarar.
pub fn scan(head: &[u8]) -> XmpFlags {
    let Some(start) = find(head, b"<x:xmpmeta") else {
        return XmpFlags::default();
    };
    let body = &head[start..];
    let xmp = find(body, b"</x:xmpmeta>").map_or(body, |end| &body[..end]);
    let flag = |key: &[u8]| value_of(xmp, key).is_some_and(|v| v.trim_ascii() == b"1");
    let motion = flag(b"GCamera:MotionPhoto") || flag(b"GCamera:MicroVideo");
    let motion_tail = motion
        .then(|| {
            motion_item_length(xmp)
                .or_else(|| value_of(xmp, b"GCamera:MicroVideoOffset").and_then(number))
        })
        .flatten()
        .filter(|&n| n > 0);
    let spherical = value_of(xmp, b"GPano:ProjectionType")
        .is_some_and(|v| v.trim_ascii().eq_ignore_ascii_case(b"equirectangular"));
    XmpFlags {
        motion,
        motion_tail,
        spherical,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_photo_with_container_directory() {
        let xmp = br#"xx<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:Description GCamera:MotionPhoto="1"
            GCamera:MotionPhotoVersion="1"><Container:Directory><rdf:Seq>
            <rdf:li><Container:Item Item:Mime="image/jpeg" Item:Semantic="Primary" Item:Length="0"/></rdf:li>
            <rdf:li><Container:Item Item:Mime="video/mp4" Item:Semantic="MotionPhoto" Item:Length="12345"/></rdf:li>
            </rdf:Seq></Container:Directory></rdf:Description></x:xmpmeta>"#;
        let f = scan(xmp);
        assert!(f.motion && !f.spherical);
        assert_eq!(f.motion_tail, Some(12345));
    }

    #[test]
    fn micro_video_and_photo_sphere() {
        let old = br#"<x:xmpmeta><rdf:Description GCamera:MicroVideo="1" GCamera:MicroVideoOffset="999"/></x:xmpmeta>"#;
        assert_eq!(scan(old).motion_tail, Some(999));
        let sphere = br#"<x:xmpmeta><GPano:ProjectionType>equirectangular</GPano:ProjectionType></x:xmpmeta>"#;
        assert!(scan(sphere).spherical);
        let attr = br#"<x:xmpmeta GPano:ProjectionType="Equirectangular"></x:xmpmeta>"#;
        assert!(scan(attr).spherical);
    }

    #[test]
    fn nothing_and_garbage() {
        assert_eq!(scan(b""), XmpFlags::default());
        assert_eq!(
            scan(b"<x:xmpmeta GCamera:MotionPhoto=\"0\""),
            XmpFlags::default()
        );
        // Kesik paket, eksik tırnak, sayı olmayan uzunluk: işaret var ama konum yok.
        let cut =
            br#"<x:xmpmeta GCamera:MotionPhoto="1" Item:Semantic="MotionPhoto" Item:Length="abc"#;
        let f = scan(cut);
        assert!(f.motion);
        assert_eq!(f.motion_tail, None);
        for n in 0..cut.len() {
            let _ = scan(&cut[..n]);
        }
    }
}
