//! Ro-Gallery çekirdeği.
//!
//! Qt yalnızca iki iş için yetkilidir ([`qt`]): görsel boyutu ve `ro-gallery.ini`. Video üst verisi
//! ve küçük resim karesi FFmpeg'dendir ([`video`]). Geri kalan her şey (tarama, EXIF tarihi,
//! sıralama, gruplama, süzgeçler, arama, JSON) saf Rust'tır.

#![deny(unsafe_code)]

pub mod cli;
pub mod exif;
pub mod i18n;
pub mod index;
pub mod json;
pub mod library;
pub mod qstr;
pub mod qt;
pub mod video;
pub mod xmp;
