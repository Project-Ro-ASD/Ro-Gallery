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

Kayıt Rust Anything 5.3.1 ile, depo `/src` yoluna bağlı bir `fedora:44` podman konteynerinde
alındı. Saklanan çalıştırma komutu `/src/build-parity/ro-gallery` olduğu için tekrar oynatmalar
da aynı konteynerde yapılır.

```bash
podman run -d --name ro-gallery-parity --security-opt label=disable -v "$PWD":/src -w /src \
    registry.fedoraproject.org/fedora:44 sleep infinity
podman exec ro-gallery-parity dnf install -y gcc-c++ cmake ninja-build qt6-qtbase-devel \
    qt6-qtimageformats python3 cargo rust openssl-devel pkgconf git
podman exec ro-gallery-parity cargo install --locked rust-anything --version 5.3.1
podman exec ro-gallery-parity bash -c 'cmake -S . -B build-parity -G Ninja -DCMAKE_BUILD_TYPE=Release && cmake --build build-parity'

RA=/root/.cargo/bin/rust-anything
podman exec ro-gallery-parity $RA app record . --inputs tests/parity/inputs.jsonl \
    --fresh tests/parity --name ro-gallery -- bash tests/parity/run.sh /src/build-parity/ro-gallery
podman exec ro-gallery-parity $RA app replay .               # orijinal %100 geçmeli
podman exec ro-gallery-parity $RA app replay . --build "bash tests/parity/run.sh /src/rust/target/release/ro-gallery"
```

Kayıt `rust/app-cases/` altındadır: 320 vaka (15 elle yazılmış, 5 belgelerden, 300 Rust Anything
tuzağı). Hiçbir alanda joker (`[..]`) yoktur; her çıktı iki çalıştırmada da birebir aynıdır.

## Kayda bilerek alınan mevcut davranışlar

Aşağıdaki davranışlar kusur olsa da şimdilik olduğu gibi kaydedilir. Rust sürümü önce bunları
aynen üretir. Düzeltmeler taşımadan sonra, kayıt bilinçli olarak güncellenerek yapılır.

- **Tarih önceliği:** IFD0 `DateTime`, `DateTimeOriginal`'dan önce gelir (`aksam.jpg` 2025 tarihli görünür).
- **Yönlendirme:** EXIF yönlendirmesi boyuta yansımaz (`dondurulmus.jpg` 300×200 kalır).
- **Okunamayan boyut:** Boyutu okunamayan dosya 4×3 sayılır (`bozuk.jpg`).
- **Uzantı:** Yalnızca `.jpg` adlı dosya görsel sayılır (Qt bu dosyanın uzantısını `jpg` olarak okur).
- **Arama:** Klasör yolunda da arar; boş arama her şeyi döndürür. Türkçe `İ`/`ı` için büyük/küçük harf eşleşmesi yapmaz.
- **Ayar değerleri:**
  - `rowHeight=abc` 0 olarak okunur.
  - Boş liste `@Invalid()` olarak yazılır.

Bozuk EXIF'te C++ sürümü bellek dışından okuyabiliyor. Bu tanımsız davranış olduğu için
kayda alınmaz. Rust sürümünde bu tür girdiler ayrı birim testleriyle güvenli biçimde reddedilir.
