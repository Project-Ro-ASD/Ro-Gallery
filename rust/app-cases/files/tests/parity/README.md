# Rust taşıması için eşlik (parity) kaydı

Bu klasör, C++ sürümün çekirdek davranışını kaydetmek içindir. Rust sürümü aynı kayıtları
birebir üretmeden "taşındı" sayılmaz.

Kayıt altına alınanlar:

- tarama,
- EXIF tarihi,
- tarihe göre gruplama,
- filtreler,
- arama,
- `ro-gallery.ini` okuma ve yazma biçimi.

Arayüz bu kayda dahil değildir. Arayüz ekran görüntüsü ve kontrol listesiyle ayrıca doğrulanır.

## Parçalar

| Dosya | Görev |
| --- | --- |
| `make-fixtures.py` | Örnek fotoğrafları üretir. Kişisel fotoğraf kullanılmaz. Çıktısı `fixtures/` repoya eklidir. |
| `settings/*.ini` | Ayar dosyası örnekleri. Qt'nin INI tuhaflıklarını da kapsar: tırnak, `\x` kaçışı, boş liste, `@Invalid()`. |
| `run.sh` | Ortamı (`TZ=UTC`, `LC_ALL=C.UTF-8`) ve EXIF'siz dosyaların değişiklik zamanlarını sabitler, sonra ikiliyi çalıştırır. |
| `inputs.jsonl` | Kaydedilecek vakalar (Rust Anything `app record --inputs` biçimi). |

Uygulamanın arayüzsüz komutları ([`src/cli.h`](../../src/cli.h)):

```bash
ro-gallery --dump-library [--settings INI] [--search METİN]... KÖK...
ro-gallery --dump-settings GİRİŞ.ini ÇIKIŞ.ini
ro-gallery --exif-date DOSYA...
ro-gallery --is-image AD...
```

## Kayıt ve doğrulama

Kayıt, CI ile aynı bağımlılıklara sahip bir Fedora 44 ortamında alınır. `qt6-qtimageformats`
kurulu olmalıdır, çünkü WebP ve TIFF boyutları bu eklentiden okunur. Bu eklenti eksik bir
makinede alınan kayıt geçersizdir.

```bash
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release && cmake --build build
rust-anything app record . --inputs tests/parity/inputs.jsonl --fresh -- bash tests/parity/run.sh build/ro-gallery
rust-anything app replay .                                   # orijinal %100 geçmeli
rust-anything app replay . --build "bash tests/parity/run.sh rust/target/release/ro-gallery"
```

## Kayda bilerek alınan mevcut davranışlar

Aşağıdaki davranışlar kusur olsa da şimdilik olduğu gibi kaydedilir. Rust sürümü önce bunları
aynen üretir. Düzeltmeler taşımadan sonra, kayıt bilinçli olarak güncellenerek yapılır.

- **Tarih önceliği:** IFD0 `DateTime`, `DateTimeOriginal`'dan önce gelir (`aksam.jpg` 2025 tarihli görünür).
- **Yönlendirme:** EXIF yönlendirmesi boyuta yansımaz (`dondurulmus.jpg` 300×200 kalır).
- **Okunamayan boyut:** Boyutu okunamayan dosya 4×3 sayılır (`bozuk.jpg`).
- **Arama:** Klasör yolunda da arar. Türkçe `İ`/`ı` için büyük/küçük harf eşleşmesi yapmaz.
- **Ayar değerleri:**
  - `rowHeight=abc` 0 olarak okunur.
  - Boş liste `@Invalid()` olarak yazılır.

Bozuk EXIF'te C++ sürümü bellek dışından okuyabiliyor. Bu tanımsız davranış olduğu için
kayda alınmaz. Rust sürümünde bu tür girdiler ayrı birim testleriyle güvenli biçimde reddedilir.
