# Ro-Gallery

Ro-ASD için Rust ile, Qt Quick ve Kirigami arayüzüyle (cxx-qt) geliştirilen yerel
fotoğraf ve video kitaplığı ve görüntüleyici. Görünümü Ro tema kurallarına uyar. Proje geliştirme aşamasındadır; henüz Ro-Repo üzerinden yayınlanmaz.

Fotoğrafları seçilen klasörlerden tarar, çekim tarihine göre gruplar, dosya ve
klasör adına göre arar ve favorilere ekler. Görüntüleyicide yakınlaştırma, kaydırma
ve klavye ile gezinme bulunur. Fotoğraflar bilgisayarda kalır; **İçe Aktar** eylemi
dosyaları ilk kaynak klasöre kopyalar. Arayüz sistem diline göre Türkçe ya da
İngilizcedir; masaüstünde ve pencere başlığında uygulamanın adı da sistem diline göre
**Galeri** / **Gallery** olarak görünür. Videolar libmpv ile oynatılır (altyazı, ses parçası, hız, tam ekran,
Plasma medya denetimleri). Canlı fotoğraflar (iPhone Live Photo, Android hareketli
fotoğraf) ve 360° fotoğraf/videolar tanınır ve kendi görünümlerinde açılır.

## Fedora 44 üzerinde geliştirme

```bash
sudo dnf install cargo rust rustfmt clippy gcc-c++ pkgconf-pkg-config qt6-qtbase-devel \
    qt6-qtdeclarative-devel qt6-qtimageformats qt6-qtsvg kf6-kirigami kf6-qqc2-desktop-style \
    ro-theme python3 desktop-file-utils appstream rpm-build cargo-rpm-macros \
    mpv-devel libavformat-free-devel libavcodec-free-devel libavutil-free-devel \
    libswscale-free-devel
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

- **Kaynaklar +** ile fotoğraf klasörlerini ekleyin; alt klasörler de taranır. Uzun bir
  tarama durum hapındaki düğmeyle durdurulabilir.
- **Yıllar / Aylar / Günler** ile gruplamayı, sürgü ile küçük resim boyutunu değiştirin.
- Arama dosya adında ve dosyanın bulunduğu klasörün adında yapılır; büyük/küçük harf ve
  Türkçe I/İ/ı/i ayrımı yok sayılır.
- Videoya çift tıklayınca oynatıcı açılır. `Boşluk` oynatır/duraklatır, `←` / `→` 5 sn
  (`Shift` ile 30 sn) atlar, `↑` / `↓` sesi, `M` sessizi, `F11` ya da çift tıklama tam
  ekranı değiştirir; `PageUp` / `PageDown` öğeler arasında gezinir. Videonun yanındaki
  altyazı dosyaları (ya da `sub`, `subs`, `Altyazı` klasörlerindekiler) kendiliğinden
  yüklenir; altyazı menüsünden başka bir dosya eklenebilir.
- **Canlı Fotoğraflar**: iPhone Live Photo'ları (aynı klasörde aynı adlı HEIC/JPEG ve en çok
  6 sn'lik MOV/MP4; video ızgarada ayrıca görünmez) ve Android hareketli fotoğrafları
  (JPEG'e gömülü MP4) tanınır. Görüntüleyicide **Canlı** düğmesi ya da `L` videoyu bir kez
  oynatır; gömülü video ilk oynatmada `~/.cache/ro-gallery/motion/` altına çıkarılır.
- **360°**: XMP `GPano:ProjectionType=equirectangular` fotoğraflar ve küresel üst verili
  videolar perspektif görünümle açılır; sürükleyerek bakılır, tekerlekle yakınlaştırılır.
- Ro-Gallery tek örnek çalışır: ikinci kez başlatılınca açık pencere öne gelir.
- **Ayarlar** (sol alt): bozuk ya da desteklenmeyen dosyalar varsayılan olarak gizlenir;
  "Tanımlanamayan görselleri göster" açılırsa uyarı simgeli boş bir kutu olarak görünür.
- Fotoğrafa çift tıklayarak görüntüleyiciyi açın. Tekerlek yakınlaştırır;
  sürükleme görüntüyü kaydırır; `←` / `→` gezinir, `Esc` kapatır.
- `F` favori durumunu, `Del` uygulama içindeki silindi işaretini değiştirir.

Silme işlemi dosyayı fiziksel olarak silmez veya sistem çöp kutusuna taşımaz.
**Deleted** görünümünde uygulama içi işaretleme kullanılır.

| Veri | Varsayılan konum |
| --- | --- |
| Ayarlar, kaynaklar ve favoriler | `~/.config/Ro-ASD/ro-gallery.ini` |
| Küçük resim önbelleği | `~/.cache/thumbnails/` (freedesktop ortak önbelleği) |
| Kitaplık indeksi | `~/.cache/ro-gallery/library-index` |

Kitaplık indeksi bir önceki taramanın sonucudur: açılışta kitaplık hemen ondan
gösterilir, arka plandaki tarama yalnız değişen dosyaları (boyut ya da değişiklik
zamanı) yeniden okur. Silinirse ilk açılışta yeniden oluşur. XDG ortam değişkenleri
desteklenir.

## Video biçimleri

Tanınan uzantılar: mp4, m4v, mov, qt, mkv, webm, avi, wmv, asf, flv, f4v, 3gp, 3g2,
mts, m2ts, ts, mpg, mpeg, mpe, vob, ogv, ogm, mxf, dv, divx, rm, rmvb. Üst veri,
küçük resim ve oynatma aynı FFmpeg kitaplıklarını kullanır; açılabilen her video
oynatılabilir. Fedora'nın FFmpeg'i (`ffmpeg-free`) VP8/VP9, AV1, Theora, MPEG-2 ve
MPEG-4 Part 2'yi açar; H.264 Cisco OpenH264 ile açılır; H.265/HEVC açılmaz. RPM
Fusion'ın FFmpeg'i kuruluysa uygulama değişiklik gerekmeden onu kullanır. Çözücüsü
olmayan video oynatıcıya verilmez (yalnız ses çalardı); görüntüleyici kodeğin adını
ve ek çözücü paketiyle açılabileceğini söyler. HEVC'nin Ro'da varsayılan olarak
açılması dağıtım kararıdır (RPM Fusion FFmpeg'i ve VA-API sürücüleri).

Oynatıcı az kaynak için hızlı ölçekleme (`profile=fast`), donanım çözücü
(`hwdec=auto-safe`, VA-API) ve 64 MB ön bellek kullanır. Sorun ararken
`RO_GALLERY_MPV_LOG=v ro-gallery` mpv'nin ayrıntılı kaydını verir.

## Kontroller ve paketleme

```bash
bash tools/project-ci
bash tools/build-rpm 0.5.3 x86_64 "$PWD/release-rpms"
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
