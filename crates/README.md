# Rust kasaları

Ro-Gallery'nin Rust taşıması. Aşama 1'de arayüzsüz çekirdek ve eşlik komutları (`--dump-library`,
`--dump-settings`, `--exif-date`, `--is-image`) yazıldı; Aşama 2'de arayüz cxx-qt + QML (Kirigami) ile taşındı.
Aşama 3'te derleme ve paketleme Cargo'ya geçti ve C++ kaynağı kaldırıldı. Kodun yorumlarındaki
`src/*.cpp` göndermeleri o sürümü gösterir (git geçmişinde `c056873` ve öncesi).
Kayıtlı davranış için bkz. [`tests/parity/README.md`](../tests/parity/README.md).

| Kasa | Görev |
| --- | --- |
| `ro-gallery-core` | Kitaplık çekirdeği (kütüphane). Tarama (çok iş parçacıklı, ilerleme ve iptal destekli), EXIF tarihi, sıralama, tarihe göre gruplama, süzgeçler, arama, uzantı denetimi, `QJsonDocument` biçiminde JSON yazıcısı ve eşlik komutları. `#![deny(unsafe_code)]`. |
| `ro-gallery` | `ro-gallery` ikilisi: komut satırı, QApplication + QML motoru, arayüz denetleyicisi ve küçük resim hattı. Eşlik komutlarını `ro-gallery-core`'a verir; komut yoksa arayüzü açar. |

## Arayüz yapısı

Eski `src/` iskeleti (sol kenar çubuğu, yüzen üst çubuk, tarihe göre gruplanmış adalet ızgarası, görüntüleyici sayfası)
aynen korundu; görünümü Ro tema kurallarına göre yeniden yazıldı (aşağıda).

```
crates/ro-gallery/
  build.rs            cxx-qt-build: QML modülü org.roasd.RoGallery (QML dosyaları ikiliye gömülür)
  shim/app.{h,cpp}    QApplication'ı oluşturan C++ kabuğu (aşağıda gerekçe)
  src/
    main.rs           eşlik komutları -> komut satırı -> arayüz
    options.rs        --version/--help/--size/--screenshot/--viewer-shot (+ gizli --bench-scroll)
    app.rs            QApplication + QQmlApplicationEngine + olay döngüsü
    gallery.rs        tek QObject: ızgara satır modeli (QAbstractListModel) ve denetleyici (cxx-qt köprüsü)
    state.rs          Qt'siz uygulama durumu: kitaplık, görünüm, düzen, küçük resim durumu, görüntüleyici
    layout.rs         adalet düzeni (satırlar O(n)), hücre konumları, satır araması
    settings.rs       ro-gallery.ini (okuma/yazma çekirdekteki Qt kabuğunda), favori/silinen/klasör kümeleri
    thumbs.rs         freedesktop küçük resim önbelleği (PNG, tEXt parçaları, başarısızlık işaretleri)
    pool.rs           sınırlı işçi havuzu (çekirdek - 1), öncelikli ve iptal edilebilir kuyruk
    fmt.rs            tarih/boyut metni, URI kodlama, JSON kaçışı
  qml/
    Main.qml          pencere, kenar çubuğu + içerik, diyaloglar, durum hapı, boş görünüm
    Sidebar.qml, NavItem.qml, AlbumTile.qml
    TopBar.qml        Yıllar/Aylar/Günler, yakınlaştırma, İçe Aktar, arama
    PhotoGrid.qml, PhotoCell.qml, CornerMask.qml
    Viewer.qml
    DimLabel.qml      ikincil metin (zemin ile metnin %72 karışımı)
```

`Gallery` QObject'i hem `ListView`'in modelidir hem de QML'e özellikler, sinyaller ve çağrılabilir işlevler verir.
Mantığın tamamı `state.rs`'tedir (birim testli); köprü yalnızca Qt'ye bağlayan ince bir katmandır. Tarama,
süzgeç, arama ve gruplama için çekirdeğin işlevleri çağrılır (`scan_folders_with`, `apply_filter`, `apply_search`,
`group_photos`); mantık kopyalanmadı.

### Izgara modeli

Model satırları ya bir tarih başlığıdır ya da yan yana dizilmiş bir fotoğraf satırıdır; satır düzeni Rust'ta, genişlik,
yakınlaştırma ya da gruplama değişince (kısa gecikmeyle) O(n) hesaplanır. Satır başına bellekte yalnızca küçük bir kayıt
durur (tür, ilk fotoğraf indisi, sayı, yükseklik). Hücre konumları (`cells` rolü) ve hazır küçük resim adresleri
(`thumbs` rolü) satır istendiğinde üretilir; küçük resim hazır olunca yalnızca o satırın `thumbs` rolü yenilenir.
Fotoğraf başına QObject yoktur. `ListView` `reuseItems` ile çalışır, `cacheBuffer` sıfırdır: yalnızca görünen
satırların temsilcileri vardır. Hücre köşeleri katman/maske kullanmadan, zemin renginde bir `Shape` ile yuvarlatılır
(ekran dışı doku yok, GPU belleği artmaz).

Düzen ölçüleri (boşluk, kenar boşluğu, başlık yüksekliği) QML'den gelir ve token/yazı tipi ölçülerine dayanır;
Rust'ta sabit ölçü yoktur. Düzen değişince görünür kalan ilk fotoğraf çapa olarak korunur.

### Küçük resim hattı

1. QML, görünür satır aralığını (en çok ~15 Hz) `setVisibleRange` ile Rust'a bildirir. Rust, görünen satırları
   önce, ardından altlarındaki 4 ve üstlerindeki 2 satırı, sınırlı bir iş listesi olarak havuza verir. Havuz kuyruğu her
   güncellemede **bütünüyle değiştirilir**: ekrandan çıkan öğelerin işi iptal olur, çalışmakta olan iş bitirilir.
2. Havuz `max(1, çekirdek - 1)` iş parçacığıdır. Boştayken hepsi koşul değişkeninde bekler (CPU ~0).
3. Her iş, freedesktop önbelleğine bakar: `$XDG_CACHE_HOME/thumbnails` (yoksa `~/.cache/thumbnails`), `large` (256 px)
   ve `x-large` (512 px) kovaları, dosya adı = dosya adresinin (`file://…`, yüzde kodlu) MD5'i. PNG'deki `Thumb::MTime`
   dosyanınkiyle aynıysa küçük resim aynen kullanılır (Dolphin'in ürettikleri dahil). Değilse Qt ile
   (`QImageReader::setScaledSize`, otomatik döndürme; çekirdekteki kabuk) çözülür, `Thumb::URI` ve `Thumb::MTime`
   tEXt parçalarıyla PNG olarak yazılır (dizin 0700, dosya 0600, geçici dosya + yeniden adlandırma). Çözülemeyen
   dosyalar `fail/ro-gallery-<sürüm>/` altına işaretlenir ve bir daha denenmez.
4. Kova, hücrenin en uzun kenarından (× DPR) seçilir; 256 px'in 1,5 katına kadar `large` yeter. Zaten daha büyük kova
   varsa o kullanılır; yakınlaştırma çubuğu yeniden üretim yaptırmaz (yalnızca satır yüksekliği × DPR `large`ı çok
   aşarsa bir kez `x-large` üretilir).
5. Hazır küçük resim, QML `Image`'a dosya adresi olarak verilir (`asynchronous: true`, açık `sourceSize`). Küçük resim
   durumu fotoğraf başına bir bayttır; görüntüler Qt'nin piksel önbelleğindedir. Qt, hiçbir öğenin göstermediği
   girdileri sınırlı tutar; kaydırma yeni öğe getirince eskileri bırakır ve her görünen öğe gerektiğinde dosyadan
   yeniden okunur. Eski uygulamadaki "önbellek taşınca küçük resimler görünmez" hatası bu tasarımda yoktur: görünürlük
   önbelleğin içeriğine değil, dosyaya bağlıdır.

### Görüntüleyici

Görsel önce pencere boyutu × DPR'da (256 px adımlarla) çözülür; yalnızca sığdırmanın ötesine yakınlaşılınca (ve
görsel o kutudan büyükse) tam çözünürlük yüklenir, sığdırmaya dönünce bırakılır. Önceki/sonraki fotoğraf aynı
boyutta önceden çözülür; hızlı gezintide `source` değişince bekleyen yükleme düşer. Görüntüleyici bir `Loader`
içindedir: sayfadan çıkınca tüm görüntüler serbest kalır. EXIF yönlendirmesi uygulanmış boyut ayrı bir Qt çağrısıyla
(`oriented_size`) alınır; tarama boyutu (kayıtlı davranış) değişmedi.

### Bellek ve CPU sınırları

| Kaynak | Sınır |
| --- | --- |
| Temsilciler | Yalnızca görünen satırlar; `cacheBuffer: 0`, `reuseItems` |
| Küçük resim iş kuyruğu | En çok 600 iş; her güncellemede değiştirilir |
| İşçi iş parçacığı | `max(1, çekirdek - 1)` |
| Küçük resim durumu | Fotoğraf başına 1 bayt |
| Görüntü belleği | Qt piksel önbelleği (kullanılmayanlar sınırlı); görüntüleyicide en çok geçerli + 2 komşu + isteğe bağlı tam çözünürlük |
| Boşta | Zamanlayıcı/animasyon yok; işçiler uyur, CPU ~%0 |

Ölçüm sonuçları ve karşılaştırma için bkz. aşağıdaki "Ölçüm".

## Qt sınırı ve C++ kabukları

Qt iki iş için yetkili kalır ve Rust'tan ince C++ kabukları üzerinden çağrılır:

1. **Çekirdek kabuğu** (`ro-gallery-core/shim/qt_shim.cpp`, köprü: `ro-gallery-core/src/qt.rs`, `cxx`):
   görsel boyutu ve çözme (`QImageReader`: WebP, HEIC, AVIF, JXL, RAW gibi biçimler Qt/kimageformats eklentileriyle aynen
   davranır) ve `ro-gallery.ini` okuma/yazma (`QSettings(IniFormat)`; mevcut kullanıcı dosyaları, `@Invalid()` ve Qt
   tırnaklama/kaçışları bozulmaz). Aşama 2'de eklenenler: `oriented_size`, `load_scaled` (küçük resim çözümü),
   `update_settings` (`clear()` çağırmaz; pencere geometrisini silmez), `read_window_rect`/`write_window_rect`
   (`window/geometry` bir `QRect`; eski `QByteArray` değeri yok sayılır), `default_settings_path`.
2. **Uygulama kabuğu** (`ro-gallery/shim/app.{h,cpp}`, yaklaşık 60 satır): `QApplication`'ı oluşturur ve olay döngüsünü
   çalıştırır; uygulama adı/kurum/sürüm/masaüstü dosyası, `org.kde.desktop` Quick stili. **Gerekçe:** cxx-qt-lib yalnızca
   `QGuiApplication` sağlar; Ro-Style'ın Quick kontrollerini çizen qqc2-desktop-style ise `QStyle` ve dolayısıyla
   `QApplication` ister. Başka C++ yoktur: QML motoru, model, sinyaller ve diyaloglar cxx-qt/QML'dedir.

`ro-gallery-core/build.rs` Qt'yi `pkg-config` (`Qt6Core`, `Qt6Gui`) ile bulur; `ro-gallery/build.rs` cxx-qt-build'i
kullanır ve QML dosyalarını `qmlcachegen` ile derleyip ikiliye gömer (çalışırken ayrı QML dosyası gerekmez).

## Tema kuralları

Görünüm Ro tema rehberine (`Ro-Theme-Docs/docs/uygulama-rehberi/`) uyar:

- Sabit renk yok; renkler `Kirigami.Theme` rolleridir. Rolü olmayan yüzeyler zemin ile metnin opaklık token'larıyla
  karışımıdır (`opacityMixCard`, `opacityHover`, `opacityGlassStrong`, `opacityFrameEdge`). Fotoğraf pikselleri elbette
  gerçek renktir.
- Köşe ve boşluklar `org.ro.theme` `RoTokens` ölçeğindendir (`engine.addImportPath("/usr/share/ro-theme/qml")`);
  stil sayfası, zorla yazı tipi (eski "Inter"), kendi gölge/bulanıklık yok. Yazı boyutları `Kirigami.Theme.defaultFont`'tan türer.
- Hazır `QQC2`/Kirigami kontrolleri (`ItemDelegate`, `TabBar`, `Slider`, `Button`, `ToolButton`, `Menu`, `SearchField`,
  `PlaceholderMessage`, `ScrollBar`) kullanılır; bunları Ro-Style çizer.
- Animasyon yoktur (boşta CPU ~0); gecikmeler `motionFastMs` token'ından alınır.
- Denetim: `python3 Ro-Theme/docs/uygulama-rehberi/ro-tema-denetim.py crates --uyari-hata` sıfır bulgu verir.
- Simgeler tema adlarıyla (`*-symbolic`) istenir; simge seti Ro'nun karar bekleyen konusudur (rehber 07).

## Komut satırı

```
ro-gallery [--size GENxYÜK] [--screenshot DOSYA | --viewer-shot DOSYA] [--version] [--help]
ro-gallery --dump-library | --dump-settings | --exif-date | --is-image …   (eşlik komutları, arayüzsüz)
```

Argümansız çalıştırma arayüzü açar ve pencere kapanana kadar çalışır. `--screenshot`: ~3,5 sn sonra pencereyi kaydedip
çıkar; `--viewer-shot`: ~1,5 sn sonra ilk fotoğrafı açar, ~4,5 sn sonra kaydedip çıkar (`tests/smoke.py` bunları kullanır).
Gizli `--bench-scroll`: kitaplık yüklenince ızgarayı baştan sona ve geri kaydırır (`bench: start` / `bench: done`);
yalnızca bellek ölçümü içindir.

## Kurallar

- Elle yazılmış `unsafe` yoktur. `ro-gallery-core` `#![deny(unsafe_code)]`; yalnızca `qt.rs`, `cxx` köprüsünün ürettiği kod
  için izin verir. `ro-gallery`'de `gallery.rs`, cxx-qt köprüsünün ürettiği kod için izin verir.
- EXIF okuyucu bozuk girdide panik etmez, `None` döner (birim testleri `exif.rs` içindedir).
- Kayıttaki davranış kusurları Aşama 4'te düzeltildi ve kayıt bilinçli olarak yeniden alındı
  (bkz. [`tests/parity/README.md`](../tests/parity/README.md)).
- Arayüz metinleri `src/i18n.rs` tablosundadır (Türkçe/İngilizce, sistem diline göre); QML `gallery.tr("anahtar")`
  ile alır. Testler QML'deki her anahtarın çevirisi olduğunu denetler. Eşlik komutları İngilizce kalır.
- Gerekli Rust sürümü 1.88 (`cxx`, `cxx-qt`). Bağımlılıklar tam sürümle sabitlenmiştir (`=`): `cxx`/`cxx-build` 1.0.206,
  `cxx-qt`/`cxx-qt-lib`/`cxx-qt-build` 0.10.0, `png` 0.18.1, `md-5` 0.11.0, `chrono` 0.4.46.

## Derleme ve doğrulama

Gerekli Fedora paketleri (konteyner): `qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtimageformats qt6-qtsvg
kf6-kirigami kf6-kirigami-devel kf6-qqc2-desktop-style breeze-icon-theme mesa-dri-drivers`, Ro-Theme QML modülü
(`/usr/share/ro-theme/qml/org/ro/theme`).

```bash
cargo build --release --locked          # target/release/ro-gallery
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
python3 tests/parity/replay.py target/release/ro-gallery                # 319 geçti, 1 atlandı
podman exec ro-gallery-parity /root/.cargo/bin/rust-anything app replay . \
    --build "bash tests/parity/run.sh /src/target/release/ro-gallery"     # 320/320
python3 tests/smoke.py target/release/ro-gallery
```

Hepsi `tools/project-ci` içinde de çalışır (tema denetimi ve smoke testi için Ro-Theme `v2.0.6`).

Aşama 2'de beklenen sonuç 320/320'dir (`example-001`, argümansız çalıştırma, artık arayüzü açıp öldürülene kadar çalışır).
Konteynerde Ro-Style kurulu değildir; kontroller yedek stille (Fusion/Breeze) çizilir.

## Ölçüm

`QT_QPA_PLATFORM=offscreen`, konteyner (16 çekirdek), pencere 1380×880. "Yüklenince": tarama bitip kaydırma başlarken;
"kaydırma sonrası": baştan sona ve geri 24 sn kaydırma + 5 sn sonra. Boşta CPU 10 sn'lik ortalamadır.
5.000 sentetik JPEG (16 farklı en-boy, ~0,5–2 MP; `/tmp` altında üretilir, depoda yoktur). C++ sürümü, aynı
koşullarda kaydırma yapabilmek için `/tmp` altındaki geçici bir kopyasına eklenen kaydırma zamanlayıcısıyla ölçüldü
(depodaki `src/` değişmedi); Rust sürümünde bunun karşılığı gizli `--bench-scroll`'dur.

| Senaryo | C++ (RSS / RssAnon, MB) | Rust (RSS / RssAnon, MB) |
| --- | --- | --- |
| Fixture, yüklenince | 49 / 16 | 99 / 30 |
| Fixture, kaydırma sonrası | 50 / 17 | 102 / 33 |
| 5.000 JPEG, önbellek boş, yüklenince | 60 / 27 | 104 / 34 |
| 5.000 JPEG, önbellek boş, kaydırma sonrası (tepe) | 153 / 120 (158) | 123 / 54 (125) |
| 5.000 JPEG, önbellek dolu, yüklenince | 53 / 21 | 103 / 34 |
| 5.000 JPEG, önbellek dolu, kaydırma sonrası (tepe) | 134 / 101 (134) | 120 / 51 (120) |
| 5.000 JPEG, `QT_QUICK_BACKEND=software` açıkça, önbellek dolu, kaydırma sonrası | - | 122 / 53 |
| Boşta CPU (10 sn, hepsi) | %0,00 | %0,00 |

Ek: 50.000 JPEG (sabit bağlantılarla, tek tarih grubu), önbellek boş, Rust: yüklenince 123 / 54, tepe 141 MB; boşta CPU %0,00.

Okuma:

- Rust sürümünün tabanı (QtQuick, Controls, Kirigami kitaplıkları ve QML motoru) C++ Widgets sürümünden ~50 MB RSS / ~14 MB
  RssAnon fazladır; bunun büyük kısmı dosya destekli (paylaşılan) kitaplık sayfalarıdır.
- Kaydırdıkça fark kapanır ve tersine döner: C++ sürümünün küçük resim önbelleği 400 görsel / 64 MB'a kadar şişer
  (anon 101-120 MB), Rust sürümünde ise küçük resimler önbellek dosyalarında durur ve Qt'nin sınırlı piksel
  önbelleğinden okunur (anon ~50 MB, kitaplık boyutuna bağlı değil).
- İlk açılışta (önbellek boş) çözme tamponlarının bıraktığı yığın belleği için iş parçacığı başına arena kapatıldı
  (`M_ARENA_MAX=2`) ve işçiler boşa çıkınca `malloc_trim` çağrılır (`shim/app.cpp`); bu, kaydırma sonrası anon'u 87 MB'tan 54 MB'a indirdi.
- 5.000 görselde bellek 50.000 görsele göre yalnızca ~20 MB (anon) değişir: fotoğraf başına bellek `Photo` kaydı
  (~250 bayt) + 1 bayt durum + satır başına küçük kayıttır.
