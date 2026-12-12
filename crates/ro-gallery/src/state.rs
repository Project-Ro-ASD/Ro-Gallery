//! Arayüzden bağımsız uygulama durumu: kitaplık, görünüm (süzgeç + arama + gruplama), satır düzeni,
//! küçük resim durumu ve görüntüleyici bilgisi. Qt'ye dokunmaz; köprü (`gallery.rs`) ince bir katmandır.

use crate::fmt::{file_uri, human_date, human_size, json_string};
use crate::i18n;
use crate::layout::{self, GroupSpan, Params, Row, RowKind};
use crate::pool::{Job, Pool};
use crate::settings::Settings;
use crate::thumbs::{self, Bucket, Outcome, Thumbnailer};
use ro_gallery_core::i18n::Lang;
use ro_gallery_core::library::{self, Photo};
use ro_gallery_core::qstr::file_name;
use ro_gallery_core::qt;
use std::fmt::Write as _;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;

/// Küçük resim durumu (fotoğraf başına bir bayt).
pub const TS_NONE: u8 = 0;
pub const TS_LARGE: u8 = 1;
pub const TS_XLARGE: u8 = 2;
pub const TS_FAILED: u8 = 3;

/// En küçük/en büyük satır yüksekliği (`PhotoGrid::setRowHeight`).
pub const ROW_H_MIN: i32 = 110;
pub const ROW_H_MAX: i32 = 320;

/// Görünür aralığın altındaki/üstündeki, önceden üretilecek satır sayısı.
const PREFETCH_AHEAD: usize = 4;
const PREFETCH_BEHIND: usize = 2;
/// Tek seferde kuyruğa verilecek en çok iş.
const MAX_JOBS: usize = 600;

pub struct Cover {
    pub folder: String,
    pub name: String,
    pub photo: Option<String>,
    pub state: u8,
}

pub struct Viewer {
    pub video: bool,
    /// Canlı fotoğraf: oynatılacak hareketli video var mı.
    pub live: bool,
    /// Eşdörtgen 360° fotoğraf ya da video.
    pub spherical: bool,
    /// Video bu sistemde çözülemiyorsa kodeğin adı ("H.265/HEVC"); değilse boş.
    pub missing_codec: String,
    pub name: String,
    pub meta: String,
    pub path: String,
    pub favorite: bool,
    pub width: i32,
    pub height: i32,
}

pub enum ThumbEffect {
    None,
    /// Bu model satırının küçük resimleri değişti.
    Row(usize),
    Covers,
}

/// İçe aktarmanın sonucu (durum hapında gösterilir).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ImportReport {
    pub copied: usize,
    /// Görsel olmadığı için atlanan dosyalar.
    pub skipped: usize,
    /// Okunamayan ya da yazılamayan dosyalar.
    pub failed: usize,
}

impl ImportReport {
    pub fn text(&self, lang: Lang) -> String {
        let mut parts = Vec::new();
        match lang {
            Lang::Tr => {
                parts.push(format!("{} fotoğraf eklendi", self.copied));
                if self.skipped > 0 {
                    parts.push(format!("{} dosya görsel değil", self.skipped));
                }
                if self.failed > 0 {
                    parts.push(format!("{} dosya kopyalanamadı", self.failed));
                }
            }
            Lang::En => {
                parts.push(if self.copied == 1 {
                    "1 photo added".to_owned()
                } else {
                    format!("{} photos added", self.copied)
                });
                if self.skipped > 0 {
                    parts.push(format!("{} not an image", self.skipped));
                }
                if self.failed > 0 {
                    parts.push(format!("{} could not be copied", self.failed));
                }
            }
        }
        parts.join(" · ")
    }
}

pub struct State {
    pub lang: Lang,
    pub settings: Settings,
    pub all: Vec<Photo>,
    pub filter_kind: String,
    pub filter_value: String,
    pub search: String,
    /// Görüntü sırası: `all` içindeki indisler.
    pub order: Vec<u32>,
    pub groups: Vec<GroupSpan>,
    pub rows: Vec<Row>,
    /// Her satırın üst kenarının kesin konumu (piksel); son öğe toplam yüksekliktir.
    pub row_tops: Vec<f64>,
    pub params: Params,
    pub dpr: f64,
    pub thumb_state: Vec<u8>,
    /// Görünüm yeniden kurulunca artar; eski dönemin sonuçları yok sayılır.
    pub epoch: u64,
    pub cover_epoch: u64,
    pub current: i32,
    /// Yeniden düzende görünür kalacak ilk fotoğraf.
    pub anchor: i32,
    pub covers: Vec<Cover>,
    pub thumbnailer: Arc<Thumbnailer>,
    pub pool: Option<Pool>,
    pub scan_gen: Arc<AtomicU64>,
    pub scanning: bool,
}

impl State {
    pub fn new(settings: Settings, thumbnailer: Arc<Thumbnailer>) -> Self {
        Self {
            lang: Lang::from_env(),
            settings,
            all: Vec::new(),
            filter_kind: "library".into(),
            filter_value: String::new(),
            search: String::new(),
            order: Vec::new(),
            groups: Vec::new(),
            rows: Vec::new(),
            row_tops: vec![0.0],
            params: Params::default(),
            dpr: 1.0,
            thumb_state: Vec::new(),
            epoch: 1,
            cover_epoch: 1,
            current: -1,
            anchor: 0,
            covers: Vec::new(),
            thumbnailer,
            pool: None,
            scan_gen: Arc::new(AtomicU64::new(0)),
            scanning: false,
        }
    }

    pub fn photo(&self, display: i32) -> Option<&Photo> {
        let i = usize::try_from(display).ok()?;
        self.all.get(*self.order.get(i)? as usize)
    }

    pub fn count(&self) -> i32 {
        self.order.len() as i32
    }

    /// Arayüz metni (bkz. [`i18n`]).
    pub fn tr(&self, key: &str) -> String {
        i18n::text(self.lang, key).to_owned()
    }

    /// Durum hapı: "1.234 fotoğraf · 5 video · 2 klasör".
    pub fn status_text(&self) -> String {
        let videos = self
            .order
            .iter()
            .filter(|&&i| self.all[i as usize].is_video())
            .count();
        let photos = self.order.len() - videos;
        let lang = self.lang;
        let num = |n: usize| group_digits(n, lang);
        let folders = self.settings.folders().len();
        let mut parts = Vec::new();
        if photos > 0 || videos == 0 {
            parts.push(match lang {
                Lang::Tr => format!("{} fotoğraf", num(photos)),
                Lang::En if photos == 1 => "1 photo".to_owned(),
                Lang::En => format!("{} photos", num(photos)),
            });
        }
        if videos > 0 {
            parts.push(match lang {
                Lang::En if videos != 1 => format!("{} videos", num(videos)),
                _ => format!("{} video", num(videos)),
            });
        }
        parts.push(match lang {
            Lang::Tr => format!("{folders} klasör"),
            Lang::En if folders == 1 => "1 folder".to_owned(),
            Lang::En => format!("{folders} folders"),
        });
        parts.join(" · ")
    }

    /// Tarama ilerlemesi: "Taranıyor… 120 / 4.000".
    pub fn scan_text(&self, done: usize, total: usize) -> String {
        let word = match self.lang {
            Lang::Tr => "Taranıyor…",
            Lang::En => "Scanning…",
        };
        if total == 0 {
            word.to_owned()
        } else {
            format!(
                "{word} {} / {}",
                group_digits(done, self.lang),
                group_digits(total, self.lang)
            )
        }
    }

    pub fn is_deleted_view(&self) -> bool {
        self.filter_kind == "deleted"
    }

    pub fn row_height(&self) -> f64 {
        f64::from(self.settings.row_height().clamp(ROW_H_MIN, ROW_H_MAX))
    }

    fn aspect_of(&self, display: u32) -> f64 {
        self.all[self.order[display as usize] as usize].aspect()
    }

    // ---------------------------------------------------------------- görünüm

    /// Süzgeç, arama ve gruplamayı uygulayıp görüntü sırasını yeniden kurar; seçimi yola göre korur.
    /// Satır düzeni ayrıca `relayout` ile hesaplanır.
    pub fn rebuild_view(&mut self) {
        let keep: Option<String> = self.photo(self.current).map(|p| p.path.clone());
        let mut filtered = library::apply_filter(
            &self.all,
            &self.filter_kind,
            &self.filter_value,
            self.settings.favorites(),
            self.settings.deleted(),
        );
        if !self.settings.show_unreadable() {
            filtered.retain(|p| !p.is_unreadable());
        }
        let searched = library::apply_search(&filtered, &self.search);
        let base = self.all.as_ptr() as usize;
        let size = std::mem::size_of::<Photo>();
        let index_of = |p: &Photo| ((std::ptr::from_ref(p) as usize - base) / size) as u32;

        self.order = searched.iter().map(|p| index_of(p)).collect();
        self.groups = library::group_photos_in(
            searched.iter().copied(),
            self.settings.grouping(),
            self.lang,
        )
        .into_iter()
        .scan(0u32, |start, g| {
            let span = GroupSpan {
                label: g.label,
                subtitle: g.subtitle,
                start: *start,
                len: g.photos.len() as u32,
            };
            *start += span.len;
            Some(span)
        })
        .collect();
        self.thumb_state = vec![TS_NONE; self.order.len()];
        self.epoch += 1;
        self.current = keep
            .and_then(|path| {
                self.order
                    .iter()
                    .position(|&i| self.all[i as usize].path == path)
            })
            .map_or(-1, |i| i as i32);
        self.anchor = self.anchor.clamp(0, (self.count() - 1).max(0));
    }

    /// Genişlik, yakınlaştırma ya da gruplama değişince satırları yeniden hesaplar.
    pub fn relayout(&mut self) {
        self.params.row_h = self.row_height();
        if self.params.width <= 0.0 {
            self.rows.clear();
            self.row_tops = vec![0.0];
            return;
        }
        let aspect = |i: u32| self.aspect_of(i);
        self.rows = layout::compute(&self.groups, &aspect, &self.params);
        self.row_tops = std::iter::once(0.0)
            .chain(self.rows.iter().scan(0.0, |y, r| {
                *y += f64::from(r.height);
                Some(*y)
            }))
            .collect();
    }

    /// Bütün satırların kesin toplam yüksekliği.
    pub fn total_height(&self) -> f64 {
        self.row_tops.last().copied().unwrap_or(0.0)
    }

    /// Satırın üst kenarı (yoksa toplam yükseklik).
    pub fn row_top(&self, row: i32) -> f64 {
        usize::try_from(row)
            .ok()
            .and_then(|r| self.row_tops.get(r))
            .copied()
            .unwrap_or_else(|| self.total_height())
    }

    /// `y` konumunu içeren satır (ikili arama; dışarıdaysa ilk ya da son satır).
    pub fn row_at(&self, y: f64) -> i32 {
        if self.rows.is_empty() {
            return 0;
        }
        let i = self.row_tops.partition_point(|&top| top <= y);
        (i.saturating_sub(1)).min(self.rows.len() - 1) as i32
    }

    pub fn row_of_photo(&self, display: i32) -> Option<usize> {
        layout::row_of_photo(&self.rows, &self.groups, u32::try_from(display).ok()?)
    }

    /// Satırın `kind` rolü: 0 başlık, 1 fotoğraf satırı.
    pub fn row_kind(&self, row: usize) -> i32 {
        match self.rows.get(row).map(|r| r.kind) {
            Some(RowKind::Header(_)) => 0,
            _ => 1,
        }
    }

    /// Satırdaki hücrelerin düzeni: `[{"i":indis,"x":x,"w":genişlik},…]`; videoda `"d":"1:23"` süresi de.
    pub fn cells_json(&self, row: usize) -> String {
        let Some(Row {
            kind: RowKind::Photos { first, count },
            cell_h,
            ..
        }) = self.rows.get(row).copied()
        else {
            return "[]".into();
        };
        let aspect = |i: u32| self.aspect_of(i);
        let mut s = String::from("[");
        for (k, (x, w)) in layout::cell_extents(first, count, cell_h, &self.params, &aspect)
            .into_iter()
            .enumerate()
        {
            if k > 0 {
                s.push(',');
            }
            let i = first + k as u32;
            let _ = write!(s, "{{\"i\":{i},\"x\":{x:.2},\"w\":{w:.2}");
            if let Some(p) = self.photo(i as i32) {
                if p.is_video() {
                    let _ = write!(s, ",\"d\":{}", json_string(&duration_text(p.duration_ms)));
                }
                if p.is_live() {
                    s.push_str(",\"l\":1");
                }
                if p.spherical {
                    s.push_str(",\"s\":1");
                }
            }
            s.push('}');
        }
        s.push(']');
        s
    }

    /// Satırdaki hücrelerin hazır küçük resim adresleri (hazır değilse boş metin, çözülemediyse `!`).
    pub fn thumbs_json(&self, row: usize) -> String {
        let Some(RowKind::Photos { first, count }) = self.rows.get(row).map(|r| r.kind) else {
            return "[]".into();
        };
        let mut s = String::from("[");
        for i in first..first + count {
            if i > first {
                s.push(',');
            }
            if self.thumb_state[i as usize] == TS_FAILED {
                s.push_str("\"!\"");
            } else {
                s.push_str(&json_string(&self.thumb_url(i)));
            }
        }
        s.push(']');
        s
    }

    fn thumb_url(&self, display: u32) -> String {
        let bucket = match self.thumb_state[display as usize] {
            TS_LARGE => Bucket::Large,
            TS_XLARGE => Bucket::XLarge,
            _ => return String::new(),
        };
        match self.photo(display as i32) {
            Some(p) => self.file_url(bucket, &p.path),
            None => String::new(),
        }
    }

    fn file_url(&self, bucket: Bucket, photo_path: &str) -> String {
        let f = self.thumbnailer.file_for(bucket, photo_path);
        file_uri(&f.to_string_lossy())
    }

    /// Görüntüleyicide anında gösterilecek (varsa) küçük resim.
    pub fn thumb_url_of(&self, display: i32) -> String {
        u32::try_from(display)
            .ok()
            .filter(|&i| (i as usize) < self.thumb_state.len())
            .map(|i| self.thumb_url(i))
            .unwrap_or_default()
    }

    // ----------------------------------------------------------- küçük resimler

    fn state_satisfies(state: u8, need: Bucket) -> bool {
        match state {
            TS_FAILED | TS_XLARGE => true,
            TS_LARGE => need == Bucket::Large,
            _ => false,
        }
    }

    /// Görünür satır aralığı için bekleyen işler: önce görünenler, sonra aşağıdaki ve yukarıdaki
    /// birkaç satır; albüm kapakları en önde.
    pub fn wanted_jobs(&self, first_row: usize, last_row: usize) -> Vec<Job> {
        let mut jobs = Vec::new();
        for (k, c) in self.covers.iter().enumerate() {
            if let (Some(path), false) = (&c.photo, Self::state_satisfies(c.state, Bucket::Large)) {
                jobs.push(Job {
                    epoch: self.cover_epoch,
                    key: k as u32,
                    cover: true,
                    path: path.clone(),
                    need: Bucket::Large,
                });
            }
        }
        let n = self.rows.len();
        if n == 0 {
            return jobs;
        }
        let lo = first_row.min(n - 1);
        let hi = last_row.clamp(lo, n - 1);
        let order = (lo..=hi)
            .chain(hi + 1..=(hi + PREFETCH_AHEAD).min(n - 1))
            .chain((lo.saturating_sub(PREFETCH_BEHIND)..lo).rev());
        for r in order {
            let Row {
                kind: RowKind::Photos { first, count },
                cell_h,
                ..
            } = self.rows[r]
            else {
                continue;
            };
            for i in first..first + count {
                let aspect = layout::clamp_aspect(self.aspect_of(i));
                let longest = (aspect.max(1.0) * f64::from(cell_h)) * self.dpr;
                let need = thumbs::bucket_for(longest);
                if Self::state_satisfies(self.thumb_state[i as usize], need) {
                    continue;
                }
                if let Some(p) = self.photo(i as i32) {
                    jobs.push(Job {
                        epoch: self.epoch,
                        key: i,
                        cover: false,
                        path: p.path.clone(),
                        need,
                    });
                }
            }
            if jobs.len() >= MAX_JOBS {
                break;
            }
        }
        jobs
    }

    /// Görünür aralığı işler, kuyruğu günceller ve yeniden düzen için çapa fotoğrafı kaydeder.
    pub fn set_visible_range(&mut self, first_row: i32, last_row: i32) {
        let first_row = usize::try_from(first_row).unwrap_or(0);
        let last_row = usize::try_from(last_row).unwrap_or(0);
        if let Some(row) = self.rows.get(first_row) {
            let start = match row.kind {
                RowKind::Photos { first, .. } => Some(first),
                RowKind::Header(g) => self.groups.get(g as usize).map(|g| g.start),
            };
            if let Some(s) = start {
                self.anchor = s as i32;
            }
        }
        let jobs = self.wanted_jobs(first_row, last_row);
        if let Some(pool) = &self.pool {
            pool.set_wanted(jobs);
        }
    }

    pub fn thumb_done(&mut self, job: &Job, outcome: Outcome) -> ThumbEffect {
        let state = match outcome {
            Outcome::Ready(Bucket::Large) => TS_LARGE,
            Outcome::Ready(Bucket::XLarge) => TS_XLARGE,
            Outcome::Failed => TS_FAILED,
        };
        if job.cover {
            if job.epoch != self.cover_epoch {
                return ThumbEffect::None;
            }
            let Some(c) = self.covers.get_mut(job.key as usize) else {
                return ThumbEffect::None;
            };
            c.state = state;
            return ThumbEffect::Covers;
        }
        if job.epoch != self.epoch {
            return ThumbEffect::None;
        }
        let Some(slot) = self.thumb_state.get_mut(job.key as usize) else {
            return ThumbEffect::None;
        };
        // Daha iyi bir kova varken kötüsüyle üzerine yazma.
        if *slot == TS_XLARGE && state == TS_LARGE {
            return ThumbEffect::None;
        }
        *slot = state;
        self.row_of_photo(job.key as i32)
            .map_or(ThumbEffect::None, ThumbEffect::Row)
    }

    // -------------------------------------------------------------- kenar çubuğu

    /// Taramadan sonra her kaynak klasörün kapağı (tarih sırasındaki ilk fotoğraf).
    pub fn rebuild_covers(&mut self) {
        self.cover_epoch += 1;
        self.covers = self
            .settings
            .folders()
            .iter()
            .map(|folder| {
                let name = file_name(folder);
                Cover {
                    folder: folder.clone(),
                    name: if name.is_empty() {
                        folder.clone()
                    } else {
                        name.to_owned()
                    },
                    photo: self
                        .all
                        .iter()
                        .find(|p| p.root == *folder && !p.is_unreadable())
                        .map(|p| p.path.clone()),
                    state: TS_NONE,
                }
            })
            .collect();
    }

    /// `[{"name":…,"folder":…,"cover":"file://…"|""}]`
    pub fn sources_json(&self) -> String {
        let mut s = String::from("[");
        for (k, c) in self.covers.iter().enumerate() {
            if k > 0 {
                s.push(',');
            }
            let cover = match (c.state, &c.photo) {
                (TS_LARGE, Some(p)) => self.file_url(Bucket::Large, p),
                (TS_XLARGE, Some(p)) => self.file_url(Bucket::XLarge, p),
                _ => String::new(),
            };
            let _ = write!(
                s,
                "{{\"name\":{},\"folder\":{},\"cover\":{}}}",
                json_string(&c.name),
                json_string(&c.folder),
                json_string(&cover)
            );
        }
        s.push(']');
        s
    }

    // ------------------------------------------------------------------- durum

    /// Boş görünüm metni: `(başlık, metin, düğme)`; fotoğraf varsa `None` (`MainWindow::updateEmptyState`).
    pub fn empty_state(&self) -> Option<(String, String, bool)> {
        if !self.order.is_empty() {
            return None;
        }
        let k = self.filter_kind.as_str();
        let tr = self.lang == Lang::Tr;
        let pick = |a: &str, b: &str| if tr { a.to_owned() } else { b.to_owned() };
        Some(if self.settings.folders().is_empty() {
            (
                pick("Fotoğraf kitaplığınız boş", "Your photo library is empty"),
                pick(
                    "Başlamak için soldaki Kaynaklar bölümünden + düğmesiyle taranacak klasörleri seçin.",
                    "To begin, choose the folders to scan with the + button under Sources on the left.",
                ),
                true,
            )
        } else if k == "util:live" && self.search.trim().is_empty() {
            (
                pick("Canlı fotoğraf yok", "No live photos"),
                pick(
                    "iPhone Live Photo'ları (aynı adlı fotoğraf ve kısa video) ile Android hareketli fotoğrafları burada görünür.",
                    "iPhone Live Photos (a photo and a short video with the same name) and Android motion photos appear here.",
                ),
                false,
            )
        } else if k == "util:360" && self.search.trim().is_empty() {
            (
                pick("360° fotoğraf ya da video yok", "No 360° photos or videos"),
                pick(
                    "360° kameralarla ya da telefonun panorama küresiyle çekilenler burada görünür.",
                    "Shots from 360° cameras or a phone's photo sphere appear here.",
                ),
                false,
            )
        } else if k == "videos" && self.search.trim().is_empty() {
            (
                pick("Video yok", "No videos"),
                pick(
                    "Kaynak klasörlerinizdeki videolar burada görünür.",
                    "Videos in your source folders appear here.",
                ),
                false,
            )
        } else if k == "deleted" {
            (
                pick("Çöp kutusu boş", "Trash is empty"),
                pick(
                    "Sildiğiniz fotoğraflar burada görünür.",
                    "Photos you delete appear here.",
                ),
                false,
            )
        } else if !self.search.trim().is_empty() {
            (
                pick("Sonuç yok", "No results"),
                if tr {
                    format!("“{}” için eşleşen fotoğraf bulunamadı.", self.search.trim())
                } else {
                    format!("No photos match “{}”.", self.search.trim())
                },
                false,
            )
        } else {
            (
                pick("Fotoğraf bulunamadı", "No photos found"),
                pick(
                    "Bu görünümde gösterilecek fotoğraf yok.",
                    "There are no photos to show in this view.",
                ),
                false,
            )
        })
    }

    // ------------------------------------------------------------ klavye gezintisi

    /// Izgara klavye gezintisi (`PhotoGrid::keyPressEvent`). Dönüş: `(yeni geçerli indis, aç)`.
    /// `None`: tuş işlenmedi.
    pub fn navigate_key(&self, key: Key) -> Option<(i32, bool)> {
        let n = self.count();
        if n == 0 {
            return None;
        }
        let cur = self.current;
        if cur < 0 && key == Key::Enter {
            return Some((0, false));
        }
        let row = self.row_of_photo(cur);
        let photo_row_first = |r: usize| match self.rows[r].kind {
            RowKind::Photos { first, .. } => Some(first as i32),
            RowKind::Header(_) => None,
        };
        match key {
            Key::Left => Some(((cur - 1).max(0), false)),
            Key::Right => Some((if cur < 0 { 0 } else { (cur + 1).min(n - 1) }, false)),
            Key::Up => {
                let target = row.and_then(|r| (0..r).rev().find_map(photo_row_first));
                Some((target.unwrap_or(cur), false))
            }
            Key::Down => match row {
                Some(r) => Some((
                    (r + 1..self.rows.len())
                        .find_map(photo_row_first)
                        .unwrap_or(cur),
                    false,
                )),
                None => Some((0, false)),
            },
            Key::Home => Some((0, false)),
            Key::End => Some((n - 1, false)),
            Key::Enter | Key::Space => (cur >= 0).then_some((cur, true)),
        }
    }

    // ------------------------------------------------------------ görüntüleyici

    pub fn viewer_info(&self, index: i32) -> Option<Viewer> {
        let p = self.photo(index)?;
        let (mut w, mut h) = qt::read_oriented_size(&p.path);
        if w <= 0 || h <= 0 {
            (w, h) = (p.width, p.height);
        }
        let dims = if p.is_unreadable() {
            self.tr("viewer.unreadable")
        } else {
            format!("{}×{}", p.width, p.height)
        };
        let missing_codec = if p.is_video() {
            ro_gallery_core::video::probe(&p.path)
                .filter(|m| !m.decodable)
                .map(|m| ro_gallery_core::video::codec_display_name(&m.codec))
                .unwrap_or_default()
        } else {
            String::new()
        };
        Some(Viewer {
            video: p.is_video(),
            live: p.is_live(),
            spherical: p.spherical,
            missing_codec,
            name: p.name.clone(),
            meta: format!(
                "{} · {} · {dims} · {}/{}",
                human_date(&p.dt, self.lang),
                human_size(p.size, self.lang),
                index + 1,
                self.count()
            ),
            path: p.path.clone(),
            favorite: self.settings.is_favorite(&p.path),
            width: w,
            height: h,
        })
    }

    /// Canlı fotoğrafın videosunun adresi. Apple çiftinde aynı adlı video; Android hareketli
    /// fotoğrafta JPEG'e gömülü MP4, önbelleğe bir kez çıkarılır. Yoksa boş.
    pub fn live_url(&self, display: i32, cache: &std::path::Path) -> String {
        let Some(p) = self.photo(display) else {
            return String::new();
        };
        match &p.live {
            library::Live::None => String::new(),
            library::Live::Paired(video) => file_uri(video),
            library::Live::Embedded(start) => extract_motion_video(&p.path, *start, cache)
                .map(|f| file_uri(&f.to_string_lossy()))
                .unwrap_or_default(),
        }
    }

    /// Görüntüleyicinin önceden çözeceği komşu fotoğrafın adresi (video ise boş).
    pub fn photo_url(&self, display: i32) -> String {
        self.photo(display)
            .filter(|p| !p.is_video())
            .map(|p| file_uri(&p.path))
            .unwrap_or_default()
    }

    // -------------------------------------------------------------- içe aktarma

    /// İçe aktarmanın hedefi: ilk kaynak klasör.
    pub fn import_target(&self) -> Option<String> {
        self.settings.folders().first().cloned()
    }
}

/// Dosyaları `dest` klasörüne kopyalar: aynı ad varsa `ad-1.uzantı`. Görsel olmayanlar atlanır.
/// Arayüzü bekletmemek için arka plan iş parçacığında çağrılır; `progress(kopyalanan, toplam)`.
pub fn import_files(files: &[String], dest: &str, progress: &dyn Fn(usize, usize)) -> ImportReport {
    let mut report = ImportReport::default();
    for (k, f) in files.iter().enumerate() {
        let name = file_name(f);
        if !library::is_image_file(name) {
            report.skipped += 1;
            continue;
        }
        let (base, suffix) = match name.rfind('.') {
            Some(i) => (&name[..i], &name[i + 1..]),
            None => (name, ""),
        };
        if copy_without_overwrite(f, dest, name, base, suffix) {
            report.copied += 1;
        } else {
            report.failed += 1;
        }
        progress(k + 1, files.len());
    }
    report
}

/// Hareketli fotoğrafın gömülü MP4'ünü `cache` altına çıkarır (adı fotoğraf adresinin MD5'i;
/// fotoğraf değişmedikçe yeniden yazılmaz). Yazım geçici dosya + `rename` ile atomiktir; 0600.
pub fn extract_motion_video(
    photo: &str,
    start: u64,
    cache: &std::path::Path,
) -> Option<std::path::PathBuf> {
    use std::fs;
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

    let meta = fs::metadata(photo).ok()?;
    let len = meta.len().checked_sub(start).filter(|&n| n > 8)?;
    let name = format!(
        "{}.mp4",
        crate::thumbs::name_for_uri(&file_uri(photo)).trim_end_matches(".png")
    );
    let target = cache.join(name);
    let fresh = fs::metadata(&target)
        .ok()
        .zip(meta.modified().ok())
        .is_some_and(|(t, src)| t.len() == len && t.modified().is_ok_and(|m| m >= src));
    if fresh {
        return Some(target);
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(cache)
        .ok()?;
    let mut input = fs::File::open(photo).ok()?;
    input.seek(SeekFrom::Start(start)).ok()?;
    let tmp = cache.join(format!(".{}.{}.part", std::process::id(), start));
    // Çökmüş eski bir çalıştırmadan kalan geçici dosya (aynı süreç kimliği) çıkarmayı engellemesin.
    let _ = fs::remove_file(&tmp);
    let written = (|| -> std::io::Result<()> {
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        std::io::copy(&mut input.take(len), &mut out)?;
        out.flush()?;
        fs::rename(&tmp, &target)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
        return None;
    }
    Some(target)
}

/// Video süresi: "0:07", "12:34", "1:02:03". Bilinmiyorsa boş.
pub fn duration_text(ms: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    let total = (ms + 500) / 1000;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Binlik ayırıcılı sayı: "12,345" / "12.345".
pub fn group_digits(n: usize, lang: Lang) -> String {
    let sep = match lang {
        Lang::Tr => '.',
        Lang::En => ',',
    };
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// `ad`, yoksa `ad-1.uzantı`, `ad-2.uzantı`... adıyla kopyalar; var olan dosyanın üzerine asla yazmaz.
///
/// Önce hedef klasörde gizli bir geçici dosyaya kopyalanır (tarama `.` ile başlayan adları atlar),
/// özgün dosyanın değişiklik zamanı korunur ve veri diske yazdırılır (`sync_all`). Sonra
/// `hard_link` ile asıl ada bağlanır: bağlantı var olan adı ezmez ve yarım kalmış bir kopya hiçbir
/// zaman asıl adla görünmez (uygulama kopyalarken kapanırsa yalnız gizli geçici dosya kalır).
/// Sert bağlantı desteklemeyen dosya sistemlerinde (FAT/exFAT) asıl ad `create_new` ile yazılır.
fn copy_without_overwrite(src: &str, dest: &str, name: &str, base: &str, suffix: &str) -> bool {
    use std::fs::{self, File, OpenOptions};
    use std::sync::atomic::{AtomicU64, Ordering};
    static SERIAL: AtomicU64 = AtomicU64::new(0);

    let Ok(mut input) = File::open(src) else {
        return false;
    };
    let modified = input.metadata().and_then(|m| m.modified()).ok();
    let tmp = format!(
        "{dest}/.ro-gallery-import-{}-{}.part",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    );
    let Ok(mut out) = OpenOptions::new().write(true).create_new(true).open(&tmp) else {
        return false;
    };
    let written = std::io::copy(&mut input, &mut out).is_ok()
        && modified.is_none_or(|t| out.set_modified(t).is_ok())
        && out.sync_all().is_ok();
    drop(out);
    let published = written && publish_copy(&tmp, dest, name, base, suffix);
    let _ = fs::remove_file(&tmp);
    if published {
        // Yeni adın kendisi de diske yazılsın (dizin girdisi).
        let _ = File::open(dest).and_then(|d| d.sync_all());
    }
    published
}

/// Diske yazılmış geçici kopyayı ilk boş ada bağlar.
fn publish_copy(tmp: &str, dest: &str, name: &str, base: &str, suffix: &str) -> bool {
    use std::fs::{self, File, OpenOptions};
    use std::io::ErrorKind;

    let mut target = format!("{dest}/{name}");
    for i in 1..=10_000u32 {
        let taken = match fs::hard_link(tmp, &target) {
            Ok(()) => return true,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => true,
            // Sert bağlantı yok: asıl adı create_new ile aç ve geçici dosyadan kopyala.
            Err(_) => match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
            {
                Ok(mut out) => {
                    let ok = File::open(tmp)
                        .and_then(|mut f| std::io::copy(&mut f, &mut out))
                        .is_ok()
                        && fs::metadata(tmp)
                            .and_then(|m| m.modified())
                            .is_ok_and(|t| out.set_modified(t).is_ok())
                        && out.sync_all().is_ok();
                    drop(out);
                    if !ok {
                        let _ = fs::remove_file(&target);
                    }
                    return ok;
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => true,
                Err(_) => return false,
            },
        };
        if taken {
            target = format!("{dest}/{base}-{i}.{suffix}");
        }
    }
    false
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Enter,
    Space,
}

impl Key {
    /// Qt tuş kodundan (`Qt::Key`).
    pub fn from_qt(code: i32) -> Option<Self> {
        Some(match code {
            0x0100_0012 => Self::Left,
            0x0100_0014 => Self::Right,
            0x0100_0013 => Self::Up,
            0x0100_0015 => Self::Down,
            0x0100_0010 => Self::Home,
            0x0100_0011 => Self::End,
            0x0100_0004 | 0x0100_0005 => Self::Enter,
            0x20 => Self::Space,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn photo(i: u32, ratio: (i32, i32), day: u32) -> Photo {
        Photo {
            kind: library::Kind::Photo,
            live: library::Live::None,
            spherical: false,
            duration_ms: 0,
            path: format!("/r/{i}.jpg"),
            root: "/r".into(),
            folder: "/r".into(),
            name: format!("{i}.jpg"),
            size: 10,
            modified_ns: 0,
            dt: NaiveDate::from_ymd_opt(2024, 5, day)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
            width: ratio.0,
            height: ratio.1,
        }
    }

    fn state_with(n: u32) -> State {
        let dir = std::env::temp_dir().join(format!(
            "ro-gallery-state-test-{}-{}.ini",
            std::process::id(),
            n
        ));
        let _ = std::fs::remove_file(&dir);
        let mut st = State::new(
            Settings::load(&dir.to_string_lossy()),
            Arc::new(Thumbnailer::with_root(
                std::env::temp_dir().join("rg-thumbs"),
                "0",
            )),
        );
        st.lang = Lang::Tr;
        st.all = (0..n).map(|i| photo(i, (3, 2), 1 + (i / 10))).collect();
        st.params.width = 900.0;
        st.rebuild_view();
        st.relayout();
        st
    }

    #[test]
    fn view_rows_and_navigation() {
        qt::init();
        let mut st = state_with(25);
        assert_eq!(st.count(), 25);
        assert_eq!(st.groups.len(), 1); // gruplama varsayılanı "months"
        assert!(st.rows.len() > 2);
        assert_eq!(st.navigate_key(Key::Enter), Some((0, false)));
        st.current = 0;
        assert_eq!(st.navigate_key(Key::Left), Some((0, false)));
        assert_eq!(st.navigate_key(Key::Right), Some((1, false)));
        let (down, _) = st.navigate_key(Key::Down).unwrap();
        assert!(down > 0);
        st.current = down;
        let (up, _) = st.navigate_key(Key::Up).unwrap();
        assert_eq!(up, 0);
        assert_eq!(st.navigate_key(Key::Space), Some((down, true)));
        assert_eq!(st.navigate_key(Key::End), Some((24, false)));
        // Kesin satır konumları: artan, toplam son satırın sonu, ikili arama sınırları.
        assert_eq!(st.row_tops.len(), st.rows.len() + 1);
        assert!(st.row_tops.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(st.row_at(-5.0), 0);
        assert_eq!(st.row_at(0.0), 0);
        let second = st.row_top(1);
        assert_eq!(st.row_at(second), 1);
        assert_eq!(st.row_at(second - 0.5), 0);
        assert_eq!(
            st.row_at(st.total_height() + 100.0),
            st.rows.len() as i32 - 1
        );
    }

    #[test]
    fn wanted_jobs_cover_visible_rows_first() {
        qt::init();
        let st = state_with(60);
        let jobs = st.wanted_jobs(0, 1);
        assert!(!jobs.is_empty());
        assert_eq!(jobs[0].key, 0);
        assert!(jobs.iter().all(|j| !j.cover && j.epoch == st.epoch));
        assert!(st.cells_json(1).starts_with("[{\"i\":0,"));
    }

    #[test]
    fn empty_state_texts() {
        qt::init();
        let mut st = state_with(0);
        let (title, _, button) = st.empty_state().unwrap();
        assert_eq!(title, "Fotoğraf kitaplığınız boş");
        assert!(button);
        // Klasör eklenince (ayar dosyası geçici) diğer metinler görünür.
        st.settings.add_folder("/x");
        assert_eq!(st.empty_state().unwrap().0, "Fotoğraf bulunamadı");
        st.search = "x".into();
        assert_eq!(st.empty_state().unwrap().0, "Sonuç yok");
        st.filter_kind = "deleted".into();
        assert_eq!(st.empty_state().unwrap().0, "Çöp kutusu boş");
        st.search.clear();
        st.filter_kind = "util:live".into();
        assert_eq!(st.empty_state().unwrap().0, "Canlı fotoğraf yok");
        st.lang = Lang::En;
        st.filter_kind = "util:360".into();
        assert_eq!(st.empty_state().unwrap().0, "No 360° photos or videos");
        st.filter_kind = "videos".into();
        assert_eq!(st.empty_state().unwrap().0, "No videos");
    }

    #[test]
    fn unreadable_photos_follow_the_setting() {
        qt::init();
        let mut st = state_with(5);
        st.all[2].width = 0;
        st.all[2].height = 0;
        st.rebuild_view();
        assert_eq!(st.count(), 4);
        st.settings.set_show_unreadable(true);
        st.rebuild_view();
        assert_eq!(st.count(), 5);
        st.settings.set_show_unreadable(false);
    }

    #[test]
    fn texts_and_numbers() {
        assert_eq!(group_digits(0, Lang::Tr), "0");
        assert_eq!(group_digits(1234567, Lang::Tr), "1.234.567");
        assert_eq!(group_digits(12345, Lang::En), "12,345");
        assert_eq!(duration_text(0), "");
        assert_eq!(duration_text(7_400), "0:07");
        assert_eq!(duration_text(754_000), "12:34");
        assert_eq!(duration_text(3_723_000), "1:02:03");
        let r = ImportReport {
            copied: 3,
            skipped: 1,
            failed: 0,
        };
        assert_eq!(
            r.text(Lang::Tr),
            "3 fotoğraf eklendi · 1 dosya görsel değil"
        );
        let r = ImportReport {
            copied: 1,
            skipped: 0,
            failed: 2,
        };
        assert_eq!(r.text(Lang::En), "1 photo added · 2 could not be copied");
    }

    #[test]
    fn motion_video_is_extracted_once() {
        let photo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/parity/fixtures/kok-c/PXL_hareketli.MP.jpg");
        let photo = photo.to_string_lossy().into_owned();
        let cache = std::env::temp_dir().join(format!("ro-gallery-motion-{}", std::process::id()));
        let start = 1840;
        let out = extract_motion_video(&photo, start, &cache).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert_eq!(&bytes[4..8], b"ftyp");
        assert_eq!(
            bytes.len() as u64,
            std::fs::metadata(&photo).unwrap().len() - start
        );
        let mode = std::os::unix::fs::PermissionsExt::mode(
            &std::fs::metadata(&out).unwrap().permissions(),
        );
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(extract_motion_video(&photo, start, &cache).unwrap(), out); // önbellekten
        assert!(extract_motion_video(&photo, u64::MAX, &cache).is_none());
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn import_skips_non_images_and_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("ro-gallery-import-{}", std::process::id()));
        let src = dir.join("src");
        let dest = dir.join("dest");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(src.join("a.jpg"), b"yeni").unwrap();
        std::fs::write(src.join("not.txt"), b"x").unwrap();
        std::fs::write(dest.join("a.jpg"), b"eski").unwrap();
        let files: Vec<String> = ["a.jpg", "not.txt", "yok.jpg"]
            .iter()
            .map(|n| src.join(n).to_string_lossy().into_owned())
            .collect();
        let r = import_files(&files, &dest.to_string_lossy(), &|_, _| {});
        assert_eq!(
            r,
            ImportReport {
                copied: 1,
                skipped: 1,
                failed: 1
            }
        );
        assert_eq!(std::fs::read(dest.join("a.jpg")).unwrap(), b"eski");
        assert_eq!(std::fs::read(dest.join("a-1.jpg")).unwrap(), b"yeni");
        let mtime = |p: &std::path::Path| std::fs::metadata(p).unwrap().modified().unwrap();
        assert_eq!(mtime(&dest.join("a-1.jpg")), mtime(&src.join("a.jpg")));
        let leftovers: Vec<_> = std::fs::read_dir(&dest)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with('.'))
            .collect();
        assert!(leftovers.is_empty(), "geçici dosya kaldı");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
