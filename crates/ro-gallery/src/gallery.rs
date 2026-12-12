//! QML'e açılan tek QObject: ızgara satır modeli (`QAbstractListModel`) ve denetleyici.
//!
//! Tüm mantık `state.rs` içindedir; burası yalnızca Qt'ye (özellikler, sinyaller, model) bağlayan ince katmandır.
//! Elle yazılmış `unsafe` yoktur; cxx-qt'nin ürettiği kod köprü modülünde yer alır.

#![allow(unsafe_code)] // cxx-qt köprüsünün ürettiği kod.

use crate::fmt::url_to_path;
use crate::options;
use crate::pool::{self, Pool};
use crate::settings::Settings;
use crate::state::{self as state_mod, ImportReport, Key, State, ThumbEffect};
use crate::thumbs::Thumbnailer;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QModelIndex, QString, QStringList, QVariant,
};
use ro_gallery_core::index::Index;
use ro_gallery_core::library::{self, Photo};
use ro_gallery_core::qt;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ROLE_KIND: i32 = 256;
const ROLE_LABEL: i32 = 257;
const ROLE_SUBTITLE: i32 = 258;
const ROLE_HEIGHT: i32 = 259;
const ROLE_CELL_H: i32 = 260;
const ROLE_CELLS: i32 = 261;
const ROLE_THUMBS: i32 = 262;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        // Tarama ve durum
        #[qproperty(bool, scanning)]
        #[qproperty(QString, scan_text)]
        #[qproperty(QString, status_text)]
        // Kısa bildirim (içe aktarma sonucu); QML birkaç saniye sonra temizler.
        #[qproperty(QString, notice)]
        #[qproperty(bool, show_unreadable)]
        #[qproperty(i32, total_count)]
        #[qproperty(i32, photo_count)]
        #[qproperty(i32, folder_count)]
        // Boş görünüm
        #[qproperty(bool, empty_visible)]
        #[qproperty(QString, empty_title)]
        #[qproperty(QString, empty_text)]
        #[qproperty(bool, empty_button)]
        // Kenar çubuğu ve görünüm
        #[qproperty(QString, sources_json)]
        #[qproperty(QString, filter_kind)]
        #[qproperty(QString, filter_value)]
        #[qproperty(QString, grouping)]
        #[qproperty(i32, row_height)]
        // Bütün satırların kesin toplam yüksekliği (kaydırma çubuğu ListView'in tahminini kullanmaz).
        #[qproperty(f64, total_height)]
        #[qproperty(i32, current_index)]
        // Görüntüleyici
        #[qproperty(bool, viewer_open)]
        // Açık öğe video mu (oynatıcı gösterilir).
        #[qproperty(bool, viewer_video)]
        // Video çözülemiyorsa kodeğin adı ("H.265/HEVC"); değilse boş.
        #[qproperty(QString, viewer_missing_codec)]
        // Canlı fotoğraf (oynatılacak hareketli video var) ve 360° öğe.
        #[qproperty(bool, viewer_live)]
        #[qproperty(bool, viewer_spherical)]
        #[qproperty(QString, viewer_name)]
        #[qproperty(QString, viewer_meta)]
        #[qproperty(QString, viewer_url)]
        #[qproperty(QString, viewer_thumb)]
        #[qproperty(QString, viewer_prev)]
        #[qproperty(QString, viewer_next)]
        #[qproperty(bool, viewer_favorite)]
        #[qproperty(i32, viewer_width)]
        #[qproperty(i32, viewer_height)]
        // Başlangıç ayarları (komut satırı ve kayıtlı pencere)
        #[qproperty(QString, version, READ, CONSTANT)]
        #[qproperty(QString, shot_path, READ, CONSTANT)]
        #[qproperty(QString, viewer_shot_path, READ, CONSTANT)]
        #[qproperty(i32, start_width, READ, CONSTANT)]
        #[qproperty(i32, start_height, READ, CONSTANT)]
        #[qproperty(i32, start_x, READ, CONSTANT)]
        #[qproperty(i32, start_y, READ, CONSTANT)]
        #[qproperty(bool, start_geometry, READ, CONSTANT)]
        #[qproperty(bool, start_fixed, READ, CONSTANT)]
        #[qproperty(bool, bench_scroll, READ, CONSTANT)]
        // Ayar dosyasının adresi (QML'in oynatıcı ses düzeyi gibi küçük ayarları için).
        #[qproperty(QString, settings_url, READ, CONSTANT)]
        type Gallery = super::GalleryRust;
    }

    unsafe extern "RustQt" {
        // --- QAbstractListModel
        #[qinvokable]
        #[cxx_override]
        fn data(self: &Gallery, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &Gallery, parent: &QModelIndex) -> i32;

        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &Gallery) -> QHash_i32_QByteArray;

        #[inherit]
        #[cxx_name = "beginResetModel"]
        fn begin_reset_model(self: Pin<&mut Gallery>);

        #[inherit]
        #[cxx_name = "endResetModel"]
        fn end_reset_model(self: Pin<&mut Gallery>);

        #[inherit]
        fn index(self: &Gallery, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;

        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(
            self: Pin<&mut Gallery>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        // --- sinyaller
        #[qsignal]
        fn ensure_row_visible(self: Pin<&mut Gallery>, row: i32);
        #[qsignal]
        fn restore_row(self: Pin<&mut Gallery>, row: i32);
        #[qsignal]
        fn scroll_to_top(self: Pin<&mut Gallery>);

        // --- ızgara
        #[qinvokable]
        fn configure_layout(
            self: Pin<&mut Gallery>,
            width: f64,
            dpr: f64,
            gap: f64,
            margin_x: f64,
            header_h: f64,
            group_gap: f64,
        );
        #[qinvokable]
        fn set_visible_range(self: Pin<&mut Gallery>, first_row: i32, last_row: i32);
        #[qinvokable]
        fn row_top(self: &Gallery, row: i32) -> f64;
        #[qinvokable]
        fn row_at(self: &Gallery, y: f64) -> i32;
        #[qinvokable]
        fn select_filter(self: Pin<&mut Gallery>, kind: &QString, value: &QString);
        #[qinvokable]
        fn set_search(self: Pin<&mut Gallery>, text: &QString);
        #[qinvokable]
        fn set_grouping_mode(self: Pin<&mut Gallery>, mode: &QString);
        #[qinvokable]
        fn set_zoom(self: Pin<&mut Gallery>, row_height: i32);
        #[qinvokable]
        fn set_current(self: Pin<&mut Gallery>, index: i32);
        #[qinvokable]
        fn key_pressed(self: Pin<&mut Gallery>, key: i32) -> bool;
        #[qinvokable]
        fn is_favorite_at(self: &Gallery, index: i32) -> bool;
        #[qinvokable]
        fn folder_of(self: &Gallery, index: i32) -> QString;
        #[qinvokable]
        fn toggle_favorite_at(self: Pin<&mut Gallery>, index: i32);
        #[qinvokable]
        fn delete_at(self: Pin<&mut Gallery>, index: i32);
        #[qinvokable]
        fn restore_at(self: Pin<&mut Gallery>, index: i32);

        // --- kaynaklar
        #[qinvokable]
        fn add_folder(self: Pin<&mut Gallery>, folder: &QString);
        #[qinvokable]
        fn remove_folder(self: Pin<&mut Gallery>, folder: &QString);
        #[qinvokable]
        fn import_files(self: Pin<&mut Gallery>, files: &QStringList);
        #[qinvokable]
        fn has_folders(self: &Gallery) -> bool;
        #[qinvokable]
        fn cancel_scan(self: Pin<&mut Gallery>);
        #[qinvokable]
        fn set_unreadable_visible(self: Pin<&mut Gallery>, on: bool);
        #[qinvokable]
        fn clear_notice(self: Pin<&mut Gallery>);
        #[qinvokable]
        fn tr(self: &Gallery, key: &QString) -> QString;
        #[qinvokable]
        fn file_url(self: &Gallery, path: &QString) -> QString;

        // --- görüntüleyici
        #[qinvokable]
        fn open_viewer(self: Pin<&mut Gallery>, index: i32);
        #[qinvokable]
        fn close_viewer(self: Pin<&mut Gallery>);
        #[qinvokable]
        fn navigate_viewer(self: Pin<&mut Gallery>, delta: i32);
        #[qinvokable]
        fn viewer_toggle_favorite(self: Pin<&mut Gallery>);
        #[qinvokable]
        fn viewer_delete_or_restore(self: Pin<&mut Gallery>);
        // Açık canlı fotoğrafın videosunun adresi (gömülü videoyu gerekirse önbelleğe çıkarır).
        #[qinvokable]
        fn viewer_live_url(self: &Gallery) -> QString;

        // --- pencere
        #[qinvokable]
        fn save_window_rect(self: &Gallery, x: i32, y: i32, width: i32, height: i32);
    }

    impl cxx_qt::Threading for Gallery {}
    impl cxx_qt::Initialize for Gallery {}
}

pub struct GalleryRust {
    scanning: bool,
    scan_text: QString,
    status_text: QString,
    notice: QString,
    show_unreadable: bool,
    total_count: i32,
    photo_count: i32,
    folder_count: i32,
    empty_visible: bool,
    empty_title: QString,
    empty_text: QString,
    empty_button: bool,
    sources_json: QString,
    filter_kind: QString,
    filter_value: QString,
    grouping: QString,
    row_height: i32,
    total_height: f64,
    current_index: i32,
    viewer_open: bool,
    viewer_video: bool,
    viewer_missing_codec: QString,
    viewer_live: bool,
    viewer_spherical: bool,
    viewer_name: QString,
    viewer_meta: QString,
    viewer_url: QString,
    viewer_thumb: QString,
    viewer_prev: QString,
    viewer_next: QString,
    viewer_favorite: bool,
    viewer_width: i32,
    viewer_height: i32,
    version: QString,
    shot_path: QString,
    viewer_shot_path: QString,
    start_width: i32,
    start_height: i32,
    start_x: i32,
    start_y: i32,
    start_geometry: bool,
    start_fixed: bool,
    bench_scroll: bool,
    settings_url: QString,
    state: State,
    /// Görüntüleyiciye açılan fotoğrafın görüntü sırasındaki indisi.
    viewer_index: i32,
    /// Kalıcı kitaplık indeksi (önceki taramanın sonucu) ve dosyası.
    index: Arc<Index>,
    index_path: PathBuf,
}

impl Default for GalleryRust {
    fn default() -> Self {
        let opts = options::global();
        let settings_path = qt::default_settings_path();
        let settings = Settings::load(&settings_path);
        let rect = settings.window_rect();
        let state = State::new(settings, Arc::new(Thumbnailer::new(options::VERSION)));
        let (w, h, fixed) = match opts.size {
            Some((w, h)) => (w, h, true),
            None => rect.map_or((1380, 880, false), |r| (r.2, r.3, false)),
        };
        let show_unreadable = state.settings.show_unreadable();
        Self {
            scanning: false,
            scan_text: QString::default(),
            status_text: QString::default(),
            notice: QString::default(),
            show_unreadable,
            total_count: 0,
            photo_count: 0,
            folder_count: 0,
            empty_visible: false,
            empty_title: QString::default(),
            empty_text: QString::default(),
            empty_button: false,
            sources_json: QString::from("[]"),
            filter_kind: QString::from("library"),
            filter_value: QString::default(),
            grouping: QString::from(state.settings.grouping()),
            row_height: state.settings.row_height(),
            total_height: 0.0,
            current_index: -1,
            viewer_open: false,
            viewer_video: false,
            viewer_missing_codec: QString::default(),
            viewer_live: false,
            viewer_spherical: false,
            viewer_name: QString::default(),
            viewer_meta: QString::default(),
            viewer_url: QString::default(),
            viewer_thumb: QString::default(),
            viewer_prev: QString::default(),
            viewer_next: QString::default(),
            viewer_favorite: false,
            viewer_width: 0,
            viewer_height: 0,
            version: QString::from(options::VERSION),
            shot_path: QString::from(opts.screenshot.as_deref().unwrap_or("")),
            viewer_shot_path: QString::from(opts.viewer_shot.as_deref().unwrap_or("")),
            start_width: w,
            start_height: h,
            start_x: rect.map_or(0, |r| r.0),
            start_y: rect.map_or(0, |r| r.1),
            start_geometry: rect.is_some() && !fixed,
            start_fixed: fixed,
            bench_scroll: opts.bench_scroll,
            settings_url: QString::from(crate::fmt::file_uri(&settings_path).as_str()),
            state,
            viewer_index: -1,
            index: Arc::new(Index::default()),
            index_path: crate::thumbs::cache_base()
                .join("ro-gallery")
                .join("library-index"),
        }
    }
}

// ------------------------------------------------------------------ başlatma

impl cxx_qt::Initialize for qobject::Gallery {
    fn initialize(mut self: Pin<&mut Self>) {
        // Küçük resim havuzu: sonuçlar arayüz iş parçacığına aktarılır.
        let qt_thread = Mutex::new(self.qt_thread());
        let pool = Pool::new(
            pool::default_workers(),
            Arc::clone(&self.rust().state.thumbnailer),
            move |job, outcome| {
                if let Ok(th) = qt_thread.lock() {
                    let _ = th.queue(move |g| g.thumb_done(&job, outcome));
                }
            },
        );
        self.as_mut().rust_mut().state.pool = Some(pool);
        self.as_mut().sync_sources();
        // Önceki taramanın sonucu hemen gösterilir; tarama arka planda yalnız değişenleri okur.
        let index = Index::load(&self.rust().index_path);
        let cached = library::pair_live_photos(index.photos(self.st().settings.folders()));
        self.as_mut().rust_mut().index = Arc::new(index);
        if !cached.is_empty() {
            {
                let st = self.as_mut().st_mut();
                st.all = cached;
                st.rebuild_covers();
            }
            self.as_mut().sync_sources();
            self.as_mut().refresh_view();
        }
        self.as_mut().rescan();
    }
}

// ----------------------------------------------------------------- yardımcılar

fn qs(s: &str) -> QString {
    QString::from(s)
}

impl qobject::Gallery {
    fn st(&self) -> &State {
        &self.rust().state
    }

    fn st_mut(self: Pin<&mut Self>) -> &mut State {
        &mut self.rust_mut().get_mut().state
    }

    /// Durumdan türeyen özellikleri (sayılar, boş görünüm, seçim) Qt'ye yansıtır.
    fn sync_props(mut self: Pin<&mut Self>) {
        let status = self.st().status_text();
        self.as_mut().set_status_text(qs(&status));
        let (total, count, folders, empty, current, kind, value, grouping, row_h) = {
            let st = self.st();
            (
                st.all.len() as i32,
                st.count(),
                st.settings.folders().len() as i32,
                st.empty_state(),
                st.current,
                st.filter_kind.clone(),
                st.filter_value.clone(),
                st.settings.grouping().to_owned(),
                st.settings.row_height(),
            )
        };
        self.as_mut().set_total_count(total);
        self.as_mut().set_photo_count(count);
        self.as_mut().set_folder_count(folders);
        self.as_mut().set_current_index(current);
        self.as_mut().set_filter_kind(qs(&kind));
        self.as_mut().set_filter_value(qs(&value));
        self.as_mut().set_grouping(qs(&grouping));
        self.as_mut().set_row_height(row_h);
        match empty {
            Some((title, text, button)) => {
                self.as_mut().set_empty_title(qs(&title));
                self.as_mut().set_empty_text(qs(&text));
                self.as_mut().set_empty_button(button);
                self.as_mut().set_empty_visible(true);
            }
            None => self.as_mut().set_empty_visible(false),
        }
    }

    fn sync_sources(mut self: Pin<&mut Self>) {
        let json = self.st().sources_json();
        self.as_mut().set_sources_json(qs(&json));
    }

    /// Süzgeç/arama/gruplama sonrası görünümü yeniden kurar ve modeli sıfırlar.
    fn refresh_view(mut self: Pin<&mut Self>) {
        self.as_mut().begin_reset_model();
        {
            let st = self.as_mut().st_mut();
            st.rebuild_view();
            st.relayout();
        }
        self.as_mut().end_reset_model();
        let total = self.st().total_height();
        self.as_mut().set_total_height(total);
        self.as_mut().sync_props();
    }

    /// Yalnızca satır düzenini yeniler (genişlik/yakınlaştırma); görünür kalan fotoğraf korunur.
    fn relayout_keep_anchor(mut self: Pin<&mut Self>) {
        self.as_mut().begin_reset_model();
        self.as_mut().st_mut().relayout();
        self.as_mut().end_reset_model();
        let total = self.st().total_height();
        self.as_mut().set_total_height(total);
        let anchor = self.st().anchor;
        if let Some(row) = self.st().row_of_photo(anchor) {
            // Başlığın hemen altındaki ilk satır değil, başlığın kendisi görünür kalsın.
            let row = if row > 0 && self.st().row_kind(row - 1) == 0 {
                row - 1
            } else {
                row
            };
            self.as_mut().restore_row(row as i32);
        }
    }

    fn rescan(mut self: Pin<&mut Self>) {
        let folders: Vec<String> = self.st().settings.folders().to_vec();
        self.as_mut().sync_sources();
        let gen = Arc::clone(&self.st().scan_gen);
        let token = gen.fetch_add(1, Ordering::SeqCst) + 1;
        if folders.is_empty() {
            self.as_mut().set_scanning(false);
            {
                let st = self.as_mut().st_mut();
                st.all.clear();
                st.scanning = false;
                st.rebuild_covers();
            }
            self.as_mut().sync_sources();
            self.as_mut().refresh_view();
            return;
        }
        self.as_mut().set_scanning(true);
        let text = self.st().scan_text(0, 0);
        self.as_mut().set_scan_text(qs(&text));
        self.as_mut().st_mut().scanning = true;
        let cache = Arc::clone(&self.rust().index);
        let index_path = self.rust().index_path.clone();
        let th = Mutex::new((self.qt_thread(), Instant::now()));
        std::thread::spawn(move || {
            let progress = |n: usize, total: usize| {
                if !n.is_multiple_of(20) && n != total {
                    return;
                }
                if let Ok(mut g) = th.lock() {
                    if g.1.elapsed() < Duration::from_millis(120) && n != total {
                        return;
                    }
                    g.1 = Instant::now();
                    let _ = g.0.queue(move |q| {
                        q.scan_progress(token, n, total);
                    });
                }
            };
            let cancelled = || gen.load(Ordering::SeqCst) != token;
            let photos = library::scan_folders_with(&folders, Some(&cache), &progress, &cancelled);
            if cancelled() {
                return;
            }
            let index = Index::from_photos(&photos);
            if let Err(e) = index.save(&index_path) {
                eprintln!(
                    "ro-gallery: kitaplık indeksi yazılamadı: {}: {e}",
                    index_path.display()
                );
            }
            // İndeks ham taramayı saklar; Live Photo çiftleri gösterimden önce birleştirilir.
            let photos = library::pair_live_photos(photos);
            if let Ok(g) = th.lock() {
                let _ = g.0.queue(move |q| q.scan_finished(token, photos, index));
            }
        });
    }

    fn scan_progress(mut self: Pin<&mut Self>, token: u64, n: usize, total: usize) {
        if self.st().scan_gen.load(Ordering::SeqCst) != token {
            return;
        }
        let text = self.st().scan_text(n, total);
        self.as_mut().set_scan_text(qs(&text));
    }

    fn scan_finished(mut self: Pin<&mut Self>, token: u64, photos: Vec<Photo>, index: Index) {
        if self.st().scan_gen.load(Ordering::SeqCst) != token {
            return;
        }
        // İndeksten gösterilen kitaplık tazelendiyse kullanıcının baktığı yer korunur.
        let anchor_path = self.st().photo(self.st().anchor).map(|p| p.path.clone());
        let had_photos = !self.st().all.is_empty();
        let unchanged = self.st().all == photos;
        self.as_mut().rust_mut().index = Arc::new(index);
        {
            let st = self.as_mut().st_mut();
            st.scanning = false;
            if !unchanged {
                st.all = photos;
            }
            st.rebuild_covers();
        }
        self.as_mut().set_scanning(false);
        self.as_mut().sync_sources();
        if unchanged {
            self.as_mut().sync_props();
            return;
        }
        self.as_mut().refresh_view();
        let anchor_row = anchor_path
            .and_then(|path| {
                self.st()
                    .order
                    .iter()
                    .position(|&i| self.st().all[i as usize].path == path)
            })
            .and_then(|i| self.st().row_of_photo(i as i32));
        match anchor_row {
            Some(row) if had_photos => self.as_mut().restore_row(row as i32),
            _ => self.as_mut().scroll_to_top(),
        }
    }

    fn thumb_done(
        mut self: Pin<&mut Self>,
        job: &crate::pool::Job,
        outcome: crate::thumbs::Outcome,
    ) {
        match self.as_mut().st_mut().thumb_done(job, outcome) {
            ThumbEffect::None => {}
            ThumbEffect::Covers => self.as_mut().sync_sources(),
            ThumbEffect::Row(row) => {
                let idx = self.index(row as i32, 0, &QModelIndex::default());
                let mut roles = QList::<i32>::default();
                roles.append(ROLE_THUMBS);
                self.as_mut().data_changed(&idx, &idx, &roles);
            }
        }
    }

    fn show_viewer(mut self: Pin<&mut Self>, index: i32) {
        let Some(v) = self.st().viewer_info(index) else {
            return;
        };
        let (thumb, prev, next) = {
            let st = self.st();
            (
                st.thumb_url_of(index),
                st.photo_url(index - 1),
                st.photo_url(index + 1),
            )
        };
        self.as_mut().rust_mut().get_mut().viewer_index = index;
        // Boyut adresten önce gelir: QML adres değişince sığdırırken doğru boyutu görsün.
        self.as_mut().set_viewer_video(v.video);
        self.as_mut().set_viewer_missing_codec(qs(&v.missing_codec));
        self.as_mut().set_viewer_live(v.live);
        self.as_mut().set_viewer_spherical(v.spherical);
        self.as_mut().set_viewer_width(v.width);
        self.as_mut().set_viewer_height(v.height);
        self.as_mut().set_viewer_name(qs(&v.name));
        self.as_mut().set_viewer_meta(qs(&v.meta));
        self.as_mut().set_viewer_thumb(qs(&thumb));
        self.as_mut().set_viewer_prev(qs(&prev));
        self.as_mut().set_viewer_next(qs(&next));
        self.as_mut().set_viewer_favorite(v.favorite);
        self.as_mut()
            .set_viewer_url(qs(&crate::fmt::file_uri(&v.path)));
        self.as_mut().set_viewer_open(true);
    }

    /// Fotoğraf değiştikten (favori/silme) sonra görünümü tazeler, görüntüleyiciyi uyarlar.
    fn after_mutation(mut self: Pin<&mut Self>) {
        let viewing = *self.viewer_open();
        let idx = self.rust().viewer_index;
        self.as_mut().refresh_view();
        if !viewing {
            return;
        }
        let n = self.st().count();
        if n == 0 {
            self.as_mut().close_viewer();
        } else {
            self.as_mut().show_viewer(idx.clamp(0, n - 1));
        }
    }

    fn path_at(&self, index: i32) -> Option<String> {
        self.st().photo(index).map(|p| p.path.clone())
    }
}

// ------------------------------------------------------------------- model

impl qobject::Gallery {
    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.st().rows.len() as i32
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut h = QHash::<QHashPair_i32_QByteArray>::default();
        h.insert(ROLE_KIND, QByteArray::from("kind"));
        h.insert(ROLE_LABEL, QByteArray::from("label"));
        h.insert(ROLE_SUBTITLE, QByteArray::from("subtitle"));
        h.insert(ROLE_HEIGHT, QByteArray::from("rowHeight"));
        h.insert(ROLE_CELL_H, QByteArray::from("cellHeight"));
        h.insert(ROLE_CELLS, QByteArray::from("cells"));
        h.insert(ROLE_THUMBS, QByteArray::from("thumbs"));
        h
    }

    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let st = self.st();
        let Ok(row) = usize::try_from(index.row()) else {
            return QVariant::default();
        };
        let Some(r) = st.rows.get(row) else {
            return QVariant::default();
        };
        let header = match r.kind {
            crate::layout::RowKind::Header(g) => st.groups.get(g as usize),
            crate::layout::RowKind::Photos { .. } => None,
        };
        match role {
            ROLE_KIND => QVariant::from(&st.row_kind(row)),
            ROLE_LABEL => QVariant::from(&qs(header.map_or("", |g| g.label.as_str()))),
            ROLE_SUBTITLE => QVariant::from(&qs(header.map_or("", |g| g.subtitle.as_str()))),
            ROLE_HEIGHT => QVariant::from(&f64::from(r.height)),
            ROLE_CELL_H => QVariant::from(&f64::from(r.cell_h)),
            ROLE_CELLS => QVariant::from(&qs(&st.cells_json(row))),
            ROLE_THUMBS => QVariant::from(&qs(&st.thumbs_json(row))),
            _ => QVariant::default(),
        }
    }
}

// ------------------------------------------------------------------ ızgara

impl qobject::Gallery {
    pub fn configure_layout(
        mut self: Pin<&mut Self>,
        width: f64,
        dpr: f64,
        gap: f64,
        margin_x: f64,
        header_h: f64,
        group_gap: f64,
    ) {
        let changed = {
            let st = self.as_mut().st_mut();
            let p = crate::layout::Params {
                width,
                row_h: st.params.row_h,
                gap,
                margin_x,
                header_h,
                group_gap,
            };
            let changed = p != st.params || (dpr - st.dpr).abs() > f64::EPSILON;
            st.params = p;
            st.dpr = dpr.max(1.0);
            changed
        };
        if changed {
            self.relayout_keep_anchor();
        }
    }

    pub fn set_visible_range(self: Pin<&mut Self>, first_row: i32, last_row: i32) {
        self.st_mut().set_visible_range(first_row, last_row);
    }

    pub fn row_top(&self, row: i32) -> f64 {
        self.st().row_top(row)
    }

    pub fn row_at(&self, y: f64) -> i32 {
        self.st().row_at(y)
    }

    pub fn select_filter(mut self: Pin<&mut Self>, kind: &QString, value: &QString) {
        {
            let st = self.as_mut().st_mut();
            st.filter_kind = kind.to_string();
            st.filter_value = value.to_string();
            st.anchor = 0;
        }
        self.as_mut().refresh_view();
        self.scroll_to_top();
    }

    pub fn set_search(mut self: Pin<&mut Self>, text: &QString) {
        let text = text.to_string();
        if self.st().search == text {
            return;
        }
        self.as_mut().st_mut().search = text;
        self.as_mut().refresh_view();
        self.scroll_to_top();
    }

    pub fn set_grouping_mode(mut self: Pin<&mut Self>, mode: &QString) {
        let mode = mode.to_string();
        if self.st().settings.grouping() == mode {
            return;
        }
        self.as_mut().st_mut().settings.set_grouping(&mode);
        self.as_mut().refresh_view();
    }

    pub fn set_zoom(mut self: Pin<&mut Self>, row_height: i32) {
        let h = row_height.clamp(crate::state::ROW_H_MIN, crate::state::ROW_H_MAX);
        if self.st().settings.row_height() == h {
            return;
        }
        self.as_mut().st_mut().settings.set_row_height(h);
        self.as_mut().set_row_height(h);
        self.relayout_keep_anchor();
    }

    pub fn set_current(mut self: Pin<&mut Self>, index: i32) {
        let n = self.st().count();
        if index < -1 || index >= n {
            return;
        }
        self.as_mut().st_mut().current = index;
        self.set_current_index(index);
    }

    /// Izgara klavye gezintisi; tuş işlendiyse `true`.
    pub fn key_pressed(mut self: Pin<&mut Self>, key: i32) -> bool {
        let Some(key) = Key::from_qt(key) else {
            return false;
        };
        let Some((target, open)) = self.st().navigate_key(key) else {
            return false;
        };
        self.as_mut().set_current(target);
        if open {
            self.as_mut().open_viewer(target);
        } else if let Some(row) = self.st().row_of_photo(target) {
            self.ensure_row_visible(row as i32);
        }
        true
    }

    pub fn is_favorite_at(&self, index: i32) -> bool {
        self.path_at(index)
            .is_some_and(|p| self.st().settings.is_favorite(&p))
    }

    pub fn folder_of(&self, index: i32) -> QString {
        self.st()
            .photo(index)
            .map_or_else(QString::default, |p| qs(&p.folder))
    }

    pub fn toggle_favorite_at(mut self: Pin<&mut Self>, index: i32) {
        if let Some(p) = self.path_at(index) {
            self.as_mut().st_mut().settings.toggle_favorite(&p);
            self.refresh_view();
        }
    }

    pub fn delete_at(mut self: Pin<&mut Self>, index: i32) {
        if let Some(p) = self.path_at(index) {
            self.as_mut().st_mut().settings.soft_delete(&p);
            self.after_mutation();
        }
    }

    pub fn restore_at(mut self: Pin<&mut Self>, index: i32) {
        if let Some(p) = self.path_at(index) {
            self.as_mut().st_mut().settings.restore(&p);
            self.after_mutation();
        }
    }
}

// --------------------------------------------------------------- kaynaklar

impl qobject::Gallery {
    pub fn add_folder(mut self: Pin<&mut Self>, folder: &QString) {
        let path = url_to_path(&folder.to_string());
        if path.is_empty() {
            return;
        }
        if self.as_mut().st_mut().settings.add_folder(&path) {
            self.rescan();
        }
    }

    pub fn remove_folder(mut self: Pin<&mut Self>, folder: &QString) {
        self.as_mut()
            .st_mut()
            .settings
            .remove_folder(&url_to_path(&folder.to_string()));
        self.rescan();
    }

    /// Dosyaları ilk kaynak klasöre arka planda kopyalar; ilerleme ve sonuç bildirimde görünür.
    pub fn import_files(mut self: Pin<&mut Self>, files: &QStringList) {
        let paths: Vec<String> = files.iter().map(|f| url_to_path(&f.to_string())).collect();
        let Some(dest) = self.st().import_target() else {
            return;
        };
        if paths.is_empty() {
            return;
        }
        let lang = self.st().lang;
        let first = match lang {
            ro_gallery_core::i18n::Lang::Tr => "Kopyalanıyor…",
            ro_gallery_core::i18n::Lang::En => "Copying…",
        };
        self.as_mut().set_notice(qs(first));
        let th = Mutex::new(self.qt_thread());
        std::thread::spawn(move || {
            let progress = |done: usize, total: usize| {
                let text = format!(
                    "{first} {} / {}",
                    state_mod::group_digits(done, lang),
                    state_mod::group_digits(total, lang)
                );
                if let Ok(g) = th.lock() {
                    let _ = g.queue(move |q| q.set_notice(qs(&text)));
                }
            };
            let report = state_mod::import_files(&paths, &dest, &progress);
            if let Ok(g) = th.lock() {
                let _ = g.queue(move |q| q.import_finished(report));
            }
        });
    }

    fn import_finished(mut self: Pin<&mut Self>, report: ImportReport) {
        let text = report.text(self.st().lang);
        self.as_mut().set_notice(qs(&text));
        if report.copied > 0 {
            self.rescan();
        }
    }

    pub fn cancel_scan(mut self: Pin<&mut Self>) {
        if !self.st().scanning {
            return;
        }
        // Çalışan tarama kendi belirtecinin eskidiğini görüp durur; ekrandaki liste kalır.
        self.st().scan_gen.fetch_add(1, Ordering::SeqCst);
        self.as_mut().st_mut().scanning = false;
        self.as_mut().set_scanning(false);
        self.sync_props();
    }

    pub fn set_unreadable_visible(mut self: Pin<&mut Self>, on: bool) {
        if self.st().settings.show_unreadable() == on {
            return;
        }
        self.as_mut().st_mut().settings.set_show_unreadable(on);
        self.as_mut().set_show_unreadable(on);
        self.refresh_view();
    }

    pub fn clear_notice(self: Pin<&mut Self>) {
        self.set_notice(QString::default());
    }

    pub fn tr(&self, key: &QString) -> QString {
        qs(&self.st().tr(&key.to_string()))
    }

    pub fn has_folders(&self) -> bool {
        !self.st().settings.folders().is_empty()
    }

    pub fn file_url(&self, path: &QString) -> QString {
        qs(&crate::fmt::file_uri(&path.to_string()))
    }
}

// ----------------------------------------------------------- görüntüleyici

impl qobject::Gallery {
    pub fn open_viewer(self: Pin<&mut Self>, index: i32) {
        if index < 0 || index >= self.st().count() {
            return;
        }
        self.show_viewer(index);
    }

    pub fn close_viewer(mut self: Pin<&mut Self>) {
        let idx = self.rust().viewer_index;
        self.as_mut().set_viewer_open(false);
        // Sürüm dışı bırakılan görseller kaynaklarıyla birlikte QML tarafında bırakılır.
        self.as_mut().set_viewer_url(QString::default());
        self.as_mut().set_viewer_thumb(QString::default());
        self.as_mut().set_viewer_prev(QString::default());
        self.as_mut().set_viewer_next(QString::default());
        self.as_mut().set_current(idx);
        if let Some(row) = self.st().row_of_photo(idx) {
            self.ensure_row_visible(row as i32);
        }
    }

    pub fn navigate_viewer(self: Pin<&mut Self>, delta: i32) {
        let n = self.st().count();
        if n == 0 {
            self.close_viewer();
            return;
        }
        let next = (self.rust().viewer_index + delta).clamp(0, n - 1);
        self.show_viewer(next);
    }

    pub fn viewer_toggle_favorite(mut self: Pin<&mut Self>) {
        let idx = self.rust().viewer_index;
        if let Some(p) = self.path_at(idx) {
            self.as_mut().st_mut().settings.toggle_favorite(&p);
            self.after_mutation();
        }
    }

    pub fn viewer_delete_or_restore(self: Pin<&mut Self>) {
        let idx = self.rust().viewer_index;
        if self.st().is_deleted_view() {
            self.restore_at(idx);
        } else {
            self.delete_at(idx);
        }
    }

    pub fn viewer_live_url(&self) -> QString {
        let cache = crate::thumbs::cache_base()
            .join("ro-gallery")
            .join("motion");
        qs(&self.st().live_url(self.rust().viewer_index, &cache))
    }

    pub fn save_window_rect(&self, x: i32, y: i32, width: i32, height: i32) {
        self.st().settings.set_window_rect(x, y, width, height);
    }
}
