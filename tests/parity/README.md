# Rust taşıması için eşlik (parity) kaydı

Bu klasör, C++ sürümün çekirdek davranışını kaydetmek içindir. Rust sürümü aynı kayıtları
birebir üretmeden "taşındı" sayılmaz. C++ kaynağı Aşama 3'te depodan kaldırıldı; kayıt alınan
sürüm git geçmişindedir (`c056873` ve öncesi, `src/`).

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
| `make-live-fixtures.py` | Canlı fotoğraf ve 360° örneklerini (`fixtures/kok-c/`: Apple çifti, eşleşmeyen uzun video, Android hareketli fotoğraf, 360° fotoğraf) PIL ve ffmpeg ile üretir. |
| `make-video-fixtures.sh` | Örnek videoları (`fixtures/kok-b/klipler/`: VP9, 90° döndürülmüş MPEG-4, bozuk MKV) ffmpeg ile üretir. |
| `settings/*.ini` | Ayar dosyası örnekleri. Qt'nin INI tuhaflıklarını da kapsar: tırnak, `\x` kaçışı, boş liste, `@Invalid()`. |
| `run.sh` | Ortamı (`TZ=UTC`, `LC_ALL=C.UTF-8`) ve EXIF'siz dosyaların değişiklik zamanlarını sabitler, sonra ikiliyi çalıştırır. |
| `inputs.jsonl` | Kaydedilecek vakalar (Rust Anything `app record --inputs` biçimi). |
| `replay.py` | Kaydı Rust Anything olmadan, ağsız tekrar oynatır (CI ve RPM `%check`). |

Uygulamanın arayüzsüz komutları ([`cli.rs`](../../crates/ro-gallery-core/src/cli.rs)):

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

Kayıt Rust Anything 5.3.1 ile, depo `/src` yoluna bağlı bir `fedora:44` podman konteynerinde,
C++ sürümünden (`/src/build-parity/ro-gallery`) alındı. Rust Anything ile tekrar oynatmalar da
aynı konteynerde, `--build` ile Rust ikilisi verilerek yapılır.

Günlük doğrulama için Rust Anything gerekmez:

```bash
python3 tests/parity/replay.py target/release/ro-gallery     # 319 geçti, 1 atlandı (arayüz)
```

`replay.py` her vakayı `rust/app-cases/files/` kopyasında çalıştırır; çıkış kodu, stdout,
stderr ve yazılan dosyalar (`VAKA.out/`) birebir karşılaştırılır. Argümansız `example-001`
arayüzü açtığı için atlanır; arayüz `tests/smoke.py` ile ayrıca denetlenir.

Kurulum ve kayıt (C++ sürümü artık depoda olmadığı için yeni kayıt Rust ikilisiyle alınır):

```bash
podman run -d --name ro-gallery-parity --security-opt label=disable -v "$PWD":/src -w /src \
    registry.fedoraproject.org/fedora:44 sleep infinity
podman exec ro-gallery-parity dnf install -y gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel \
    qt6-qtimageformats python3 cargo rust openssl-devel pkgconf git
podman exec ro-gallery-parity cargo install --locked rust-anything --version 5.3.1
podman exec ro-gallery-parity cargo build --release --locked

RA=/root/.cargo/bin/rust-anything
podman exec ro-gallery-parity $RA app replay . --build "bash tests/parity/run.sh /src/target/release/ro-gallery"
# Davranış bilerek değiştiğinde kayıt Rust ikilisiyle yeniden alınır (bkz. aşağıdaki tablo):
podman exec ro-gallery-parity $RA app record . --inputs tests/parity/inputs.jsonl \
    --fresh tests/parity --name ro-gallery -- bash tests/parity/run.sh /src/target/release/ro-gallery
```

Kayıt `rust/app-cases/` altındadır: 320 vaka (15 elle yazılmış, 5 belgelerden, 300 Rust Anything
tuzağı). Hiçbir alanda joker (`[..]`) yoktur; her çıktı iki çalıştırmada da birebir aynıdır.

## Aşama 4'te bilerek değiştirilen davranışlar

C++ sürümünden alınan ilk kayıt bu kusurları da içeriyordu; Rust sürümü önce onları aynen üretti.
Aşama 4'te düzeltildiler ve kayıt Rust ikilisiyle yeniden alındı (vaka kümesi aynı 320 vaka).
Değişen çıktılar tek tek gözden geçirildi; çıkış kodu ya da hata çıktısı değişen vaka yoktur.

| Konu | Önce | Şimdi |
| --- | --- | --- |
| Tarih önceliği | IFD0 `DateTime` önce; geçersiz değerde durur (`aksam.jpg` 2025) | `DateTimeOriginal`, `DateTimeDigitized`, `DateTime`; geçersiz değer atlanır (`aksam.jpg` 2024) |
| Yönlendirme | Boyuta yansımaz (`dondurulmus.jpg` 300×200) | EXIF yönlendirmesi uygulanır (200×300) |
| Okunamayan boyut | 4×3 sayılır | 0×0; arayüzde ayara göre gizlenir ya da uyarı simgesiyle gösterilir |
| Uzantı | Adı yalnız `.jpg` olan dosya görsel sayılır | Sayılmaz |
| Arama | Tam klasör yolunda da arar; `İ`/`ı` eşleşmez | Dosya adında ve klasör adında arar; I/İ/ı/i ayrımı yok sayılır |
| `rowHeight=abc` | 0 okunur | Varsayılan (190) okunur |
| Boş liste | `@Invalid()` yazılır | Anahtar yazılmaz |
| `view/showUnreadable` | yok | `--dump-settings` çıktısında `showUnreadable` |

Bozuk EXIF'te C++ sürümü bellek dışından okuyabiliyor. Bu tanımsız davranış olduğu için
kayda alınmaz. Rust sürümünde bu tür girdiler ayrı birim testleriyle güvenli biçimde reddedilir.
