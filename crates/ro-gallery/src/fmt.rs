//! Küçük biçimlendirme yardımcıları (görüntüleyici üst bilgisi, URI, JSON kaçışı).

use chrono::{Datelike, NaiveDateTime};
use ro_gallery_core::i18n::Lang;

/// "July 2, 2024" / "2 Temmuz 2024".
pub fn human_date(dt: &NaiveDateTime, lang: Lang) -> String {
    let month = lang.month(dt.month0());
    match lang {
        Lang::En => format!("{month} {}, {}", dt.day(), dt.year()),
        Lang::Tr => format!("{} {month} {}", dt.day(), dt.year()),
    }
}

/// "1.4 MB" / "1,4 MB".
pub fn human_size(bytes: u64, lang: Lang) -> String {
    let s = human_size_c(bytes);
    match lang {
        Lang::En => s,
        Lang::Tr => s.replace('.', ","),
    }
}

fn human_size_c(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < 3 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{v:.0} {}", UNITS[u])
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

/// RFC 3986 uyumlu yol kodlaması: harf, rakam ve `-._~`, ayrıca yolda yaygın olan `/!$&'()*+,;=:@`
/// olduğu gibi kalır (QUrl::toEncoded ve GLib ile aynı küme); gerisi `%XX` olur.
pub fn encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 8);
    for &b in path.as_bytes() {
        let plain = b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'-' | b'.'
                    | b'_'
                    | b'~'
                    | b'/'
                    | b'!'
                    | b'$'
                    | b'&'
                    | b'\''
                    | b'('
                    | b')'
                    | b'*'
                    | b'+'
                    | b','
                    | b';'
                    | b'='
                    | b':'
                    | b'@'
            );
        if plain {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Yerel dosya yolundan `file://` adresi.
pub fn file_uri(path: &str) -> String {
    format!("file://{}", encode_path(path))
}

/// `file:///a%20b` ya da düz yol; düz yola çevirir (QML'in verdiği adresler için).
pub fn url_to_path(url: &str) -> String {
    let Some(rest) = url.strip_prefix("file://") else {
        return url.to_owned();
    };
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let hex = |b: u8| char::from(b).to_digit(16).map(|d| d as u8);
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// JSON metin değeri için kaçış (tırnaklar dahil).
pub fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn size_and_date() {
        assert_eq!(human_size(0, Lang::En), "0 B");
        assert_eq!(human_size(1536, Lang::En), "1.5 KB");
        assert_eq!(human_size(1536, Lang::Tr), "1,5 KB");
        assert_eq!(human_size(5 * 1024 * 1024, Lang::En), "5.0 MB");
        let d = NaiveDate::from_ymd_opt(2024, 7, 2)
            .unwrap()
            .and_hms_opt(1, 2, 3)
            .unwrap();
        assert_eq!(human_date(&d, Lang::En), "July 2, 2024");
        assert_eq!(human_date(&d, Lang::Tr), "2 Temmuz 2024");
    }

    #[test]
    fn uri_roundtrip() {
        let p = "/home/a b/ğ #1.jpg";
        let u = file_uri(p);
        assert_eq!(u, "file:///home/a%20b/%C4%9F%20%231.jpg");
        assert_eq!(url_to_path(&u), p);
        assert_eq!(url_to_path("/düz/yol"), "/düz/yol");
        assert_eq!(url_to_path("file:///a%2"), "/a%2");
    }

    #[test]
    fn json_escape() {
        assert_eq!(json_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }
}
