//! `QJsonDocument::toJson(Indented)` çıktısını birebir üreten küçük JSON yazıcısı.
//!
//! Qt biçimi: 4 boşluk girinti, nesne anahtarları UTF-16 sırasına göre sıralı, boş dizi/nesne
//! `[` + satır sonu + girinti + `]`, ondalıksız tam sayılar, sonda satır sonu.

use crate::qstr::cmp_utf16;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Array(Vec<Json>),
    Object(Object),
}

/// Anahtarları sıralı tutan nesne (`QJsonObject` gibi: aynı anahtar değeri değiştirir).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Object {
    entries: Vec<(String, Json)>,
}

impl Object {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: impl Into<String>, value: Json) {
        let key = key.into();
        match self.entries.binary_search_by(|(k, _)| cmp_utf16(k, &key)) {
            Ok(i) => self.entries[i].1 = value,
            Err(i) => self.entries.insert(i, (key, value)),
        }
    }
}

impl From<Object> for Json {
    fn from(o: Object) -> Self {
        Json::Object(o)
    }
}

impl Json {
    pub fn str(s: impl Into<String>) -> Json {
        Json::Str(s.into())
    }

    pub fn strings<I, S>(items: I) -> Json
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Json::Array(items.into_iter().map(Json::str).collect())
    }

    /// Qt'nin `Indented` çıktısı (sonda satır sonuyla).
    pub fn to_qt_string(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, 0);
        out.push('\n');
        out
    }

    fn write(&self, out: &mut String, level: usize) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Int(n) => out.push_str(&n.to_string()),
            Json::Str(s) => write_string(out, s),
            Json::Array(items) => {
                out.push_str("[\n");
                for (i, item) in items.iter().enumerate() {
                    indent(out, level + 1);
                    item.write(out, level + 1);
                    if i + 1 < items.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                indent(out, level);
                out.push(']');
            }
            Json::Object(o) => {
                out.push_str("{\n");
                for (i, (key, value)) in o.entries.iter().enumerate() {
                    indent(out, level + 1);
                    write_string(out, key);
                    out.push_str(": ");
                    value.write(out, level + 1);
                    if i + 1 < o.entries.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                indent(out, level);
                out.push('}');
            }
        }
    }
}

fn indent(out: &mut String, level: usize) {
    for _ in 0..level {
        out.push_str("    ");
    }
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_containers_and_nesting() {
        let mut inner = Object::new();
        inner.insert("b", Json::Array(vec![]));
        inner.insert("a", Json::Array(vec![Json::Int(0), Json::Int(1)]));
        let mut top = Object::new();
        top.insert("o", Json::Object(Object::new()));
        top.insert("i", inner.into());
        let text = Json::Object(top).to_qt_string();
        assert_eq!(
            text,
            "{\n    \"i\": {\n        \"a\": [\n            0,\n            1\n        ],\n        \"b\": [\n        ]\n    },\n    \"o\": {\n    }\n}\n"
        );
    }

    #[test]
    fn escapes_and_duplicate_keys() {
        let mut o = Object::new();
        o.insert("k", Json::Int(1));
        o.insert("k", Json::str("a\"b\\c\n\u{1}ç"));
        assert_eq!(
            Json::Object(o).to_qt_string(),
            "{\n    \"k\": \"a\\\"b\\\\c\\n\\u0001ç\"\n}\n"
        );
    }

    #[test]
    fn keys_sorted_by_utf16() {
        let mut o = Object::new();
        o.insert("\u{FF5E}", Json::Null);
        o.insert("\u{1F600}", Json::Bool(true));
        o.insert("B", Json::Null);
        o.insert("a", Json::Null);
        let text = Json::Object(o).to_qt_string();
        let pos = |k: &str| text.find(k).unwrap();
        assert!(pos("B") < pos("a"));
        assert!(pos("a") < pos("\u{1F600}"));
        assert!(pos("\u{1F600}") < pos("\u{FF5E}"));
    }
}
