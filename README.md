# Ro-Gallery

Ro-ASD için Rust ile, Qt Quick ve Kirigami arayüzüyle (cxx-qt) geliştirilen yerel
fotoğraf kitaplığı ve görüntüleyici. Görünümü Ro tema kurallarına uyar. Proje geliştirme aşamasındadır; henüz Ro-Repo üzerinden yayınlanmaz.

Fotoğrafları seçilen klasörlerden tarar, tarihe göre gruplar, dosya adına göre
arar ve favorilere ekler. Görüntüleyicide yakınlaştırma, kaydırma ve klavye ile
gezinme bulunur. Fotoğraflar bilgisayarda kalır; **Upload** eylemi dosyaları ilk
kaynak klasöre kopyalar. Video ve bazı yardımcı gezinme öğeleri henüz uygulanmamıştır.

## Fedora 44 üzerinde geliştirme

```bash
sudo dnf install cargo rust rustfmt clippy gcc-c++ pkgconf-pkg-config qt6-qtbase-devel \
    qt6-qtdeclarative-devel qt6-qtimageformats qt6-qtsvg kf6-kirigami kf6-qqc2-desktop-style \
    ro-theme python3 desktop-file-utils appstream rpm-build cargo-rpm-macros
./run.sh
```

```bash
cargo build --release --locked
cargo test --workspace --release --locked
python3 tests/parity/replay.py target/release/ro-gallery
./target/release/ro-gallery
```

Arayüz `org.ro.theme` QML modülünü `/usr/share/ro-theme/qml` altında arar (`ro-theme`
paketi). Paket kurulu değilse bir Ro-Theme çalışma kopyası
`QML_IMPORT_PATH=…/Ro-Theme/platform/qml` ile verilebilir. Desteklenen görüntü
biçimleri kurulu Qt görüntü eklentilerine bağlıdır. `./install.sh` uygulamayı mevcut
kullanıcı için `~/.local` altına kurar. Derleme sırasında kullanıcının ev dizinine veya
sistemine dosya yüklenmez.

## Kullanım

- **Sources +** ile fotoğraf klasörlerini ekleyin; alt klasörler de taranır.
- **Years / Months / Days** ile gruplamayı, sürgü ile küçük resim boyutunu değiştirin.
- Fotoğrafa çift tıklayarak görüntüleyiciyi açın. Tekerlek yakınlaştırır;
  sürükleme görüntüyü kaydırır; `←` / `→` gezinir, `Esc` kapatır.
- `F` favori durumunu, `Del` uygulama içindeki silindi işaretini değiştirir.

Silme işlemi dosyayı fiziksel olarak silmez veya sistem çöp kutusuna taşımaz.
**Deleted** görünümünde uygulama içi işaretleme kullanılır.

| Veri | Varsayılan konum |
| --- | --- |
| Ayarlar, kaynaklar ve favoriler | `~/.config/Ro-ASD/ro-gallery.ini` |
| Küçük resim önbelleği | `~/.cache/thumbnails/` (freedesktop ortak önbelleği) |

XDG ortam değişkenleri desteklenir. Önceki prototipin ayarları otomatik taşınmaz.

## Kontroller ve paketleme

```bash
bash tools/project-ci
bash tools/build-rpm 0.2.0 x86_64 "$PWD/release-rpms"
```

RPM derlemesi Fedora 44 üzerinde, hedef mimaride çalıştırılır; `x86_64` ve
`aarch64` desteklenir. Çıktı dizini boş olmalıdır. Her derleme bir `ro-gallery`
ikili RPM'si ve ona karşılık gelen SRPM üretir. Yerel araçlar paket yüklemez;
CI konteynerlerinde bağımlılıklar otomatik kurulur.

GitHub CI'nin sabit sonuç kontrolü **ro-app-gate** olarak korunur.
`tools/project-ci` sözleşme, masaüstü/AppStream doğrulaması, `cargo fmt`, `clippy`,
derleme, birim testleri, kayıtlı eşlik vakalarının tekrar oynatılması, Ro tema
denetimi ve izole uygulama açılış testini çalıştırır. Tema denetimi ve QML modülü
için Ro-Theme sabit bir etiketten (`v2.0.6`) alınır; `RO_THEME_DIR` ile yerel bir
çalışma kopyası verilebilir.

RPM, Rust kasalarını SRPM içindeki vendor arşivinden ağsız derler. `%check`
aşamasında birim testleri ve eşlik kaydı çalışır.
Testler kişisel fotoğrafları veya mevcut kullanıcı ayarlarını okumaz.

`vX.Y.Z` etiketi mevcut sürüm iş akışını başlatır: iki mimari için Fedora 44
RPM'leri, SRPM, `SHA256SUMS`, `component-artifact-manifest-v1.json` ve GitHub
attestation üretilir. Üretim imzalama anahtarları Ro-Repo'da kalır.
Etiket oluşturmak yayın işlemidir; geliştirme aktarımı için etiket gerekmez.

[Ro-Repo uyumu ve kalan kabul adımları](docs/RO-REPO.md).

## Kaynak düzeni

| Dizin / dosya | Görev |
| --- | --- |
| `crates/ro-gallery-core/` | Kitaplık çekirdeği: tarama, EXIF tarihi, gruplama, süzgeçler, arama ([ayrıntı](crates/README.md)) |
| `crates/ro-gallery/` | Uygulama: QML arayüzü, denetleyici, küçük resim hattı |
| `rust/app-cases/` | C++ sürümünden kaydedilmiş davranış ([ayrıntı](tests/parity/README.md)) |
| `assets/ro-gallery.svg` | Uygulama simgesi |
| `ro-gallery.desktop`, `data/` | Linux masaüstü ve AppStream entegrasyonu |
| `packaging/ro-gallery.spec` | Fedora RPM tarifi |
| `.roasd/app.json` | Ro-ASD uygulama sözleşmesi |
| `tools/` | CI, sözleşme doğrulaması ve RPM üretimi |
| `tests/` | İzole uygulama açılış testi ve eşlik kaydı araçları |

Yerel tasarım referansları, kök dizindeki raster görseller, örnek fotoğraf
üreticisi ve derleme çıktıları `.gitignore` ile dışlanır. SRPM kaynağı yalnız
uygulama için açıkça seçilmiş dosyalardan hazırlanır.

Lisans: [GPL-3.0-or-later](LICENSE).
