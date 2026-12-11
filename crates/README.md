# Rust kasaları

Ro-Gallery'nin Rust taşıması. Aşama 1'de yalnızca arayüzsüz eşlik komutları vardır
(`--dump-library`, `--dump-settings`, `--exif-date`, `--is-image`); arayüz Aşama 2'de gelecek.
Kayıtlı davranış için bkz. [`tests/parity/README.md`](../tests/parity/README.md).

| Kasa | Görev |
| --- | --- |
| `ro-gallery-core` | Kitaplık çekirdeği (kütüphane). Tarama, EXIF tarihi, sıralama, tarihe göre gruplama, süzgeçler, arama, uzantı denetimi, `QJsonDocument` biçiminde JSON yazıcısı ve eşlik komutları. |
| `ro-gallery` | `ro-gallery` ikilisi. Argümanları `ro-gallery-core`'a verir; eşlik komutu değilse şimdilik arayüzün taşınmadığını söyleyip 2 ile çıkar. |

## Qt sınırı

Qt iki iş için yetkili kalır ve Rust'tan ince bir C++ kabuğu üzerinden `cxx` ile çağrılır
(`ro-gallery-core/shim/qt_shim.cpp`, köprü: `ro-gallery-core/src/qt.rs`):

1. **Görsel boyutu:** `QImageReader` (otomatik döndürme açık). WebP, HEIC, AVIF, JXL, RAW gibi biçimler
   Qt/kimageformats eklentileriyle aynen davranır.
2. **Ayarlar:** `ro-gallery.ini` okuma ve yazma `QSettings(IniFormat)` ile yapılır. Böylece kullanıcıların
   mevcut dosyaları (`@Invalid()`, Qt tırnaklama ve kaçışları) bozulmadan korunur.

Kabuk dört işlevden oluşur: `init_qt`, `image_size`, `read_settings`, `write_settings`. Başka her mantık Rust'tadır.
`build.rs`, Qt'yi `pkg-config` (`Qt6Core`, `Qt6Gui`) ile bulur; ek bağımlılık gerekmez.

## Kurallar

- Elle yazılmış `unsafe` yoktur (`ro-gallery-core` `#![deny(unsafe_code)]`; yalnızca `qt.rs`, `cxx` köprüsünün
  ürettiği kod için izin verir).
- EXIF okuyucu bozuk girdide panik etmez, `None` döner (birim testleri `exif.rs` içindedir).
- Kayıttaki mevcut davranış kusurları (tarih önceliği, yönlendirmenin boyuta yansımaması vb.) bilerek korunur;
  düzeltmeler ayrı bir aşamada, kayıt bilinçli güncellenerek yapılır.

## Derleme ve doğrulama

```bash
cargo build --release          # target/release/ro-gallery
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
podman exec ro-gallery-parity /root/.cargo/bin/rust-anything app replay . \
    --build "bash tests/parity/run.sh /src/target/release/ro-gallery"
```

Aşama 1'de beklenen sonuç 319/320'dir: yalnızca `example-001` (argümansız çalıştırma, arayüzü açar) kalır.
