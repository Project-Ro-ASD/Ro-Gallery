//! Arayüzden bağımsız uygulama durumu: kitaplık, görünüm (süzgeç + arama + gruplama), satır düzeni,
//! küçük resim durumu ve görüntüleyici bilgisi. Qt'ye dokunmaz; köprü (`gallery.rs`) ince bir katmandır.

use crate::fmt::{file_uri, human_date, human_size, json_string};
use crate::layout::{self, GroupSpan, Params, Row, RowKind};
use crate::pool::{Job, Pool};
use crate::settings::Settings;
use crate::thumbs::{self, Bucket, Outcome, Thumbnailer};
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

pub struct State {
    pub settings: Settings,
    pub all: Vec<Photo>,
    pub filter_kind: String,
    pub filter_value: String,
    pub search: String,
    /// Görüntü sırası: `all` içindeki indisler.
    pub order: Vec<u32>,
    pub groups: Vec<GroupSpan>,
    pub rows: Vec<Row>,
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
            settings,
            all: Vec::new(),
            filter_kind: "library".into(),
            filter_value: String::new(),
            search: String::new(),
            order: Vec::new(),
            groups: Vec::new(),
            rows: Vec::new(),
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
        let filtered = library::apply_filter(
            &self.all,
            &self.filter_kind,
            &self.filter_value,
            self.settings.favorites(),
            self.settings.deleted(),
        );
        let searched = library::apply_search(&filtered, &self.search);
        let base = self.all.as_ptr() as usize;
        let size = std::mem::size_of::<Photo>();
        let index_of = |p: &Photo| ((std::ptr::from_ref(p) as usize - base) / size) as u32;

        self.order = searched.iter().map(|p| index_of(p)).collect();
        self.groups = library::group_photos(searched.iter().copied(), self.settings.grouping())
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
            return;
        }
        let aspect = |i: u32| self.aspect_of(i);
        self.rows = layout::compute(&self.groups, &aspect, &self.params);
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

    /// Satırdaki hücrelerin düzeni: `[{"i":indis,"x":x,"w":genişlik},…]`.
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
            let _ = write!(
                s,
                "{{\"i\":{},\"x\":{x:.2},\"w\":{w:.2}}}",
                first + k as u32
            );
        }
        s.push(']');
        s
    }

    /// Satırdaki hücrelerin hazır küçük resim adresleri (hazır değilse boş metin).
    pub fn thumbs_json(&self, row: usize) -> String {
        let Some(RowKind::Photos { first, count }) = self.rows.get(row).map(|r| r.kind) else {
            return "[]".into();
        };
        let mut s = String::from("[");
        for i in first..first + count {
            if i > first {
                s.push(',');
            }
            s.push_str(&json_string(&self.thumb_url(i)));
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
                        .find(|p| p.root == *folder)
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
        Some(if self.settings.folders().is_empty() {
            (
                "Fotoğraf kitaplığınız boş".into(),
                "Başlamak için soldaki Sources bölümünden + düğmesiyle taranacak klasörleri seçin."
                    .into(),
                true,
            )
        } else if matches!(k, "videos" | "util:live" | "util:360") {
            (
                "2. adımda gelecek".into(),
                "Video desteği sonraki adımda eklenecek.".into(),
                false,
            )
        } else if k == "deleted" {
            (
                "Çöp kutusu boş".into(),
                "Sildiğiniz fotoğraflar burada görünür.".into(),
                false,
            )
        } else if !self.search.is_empty() {
            (
                "Sonuç yok".into(),
                format!("“{}” için eşleşen fotoğraf bulunamadı.", self.search),
                false,
            )
        } else {
            (
                "Fotoğraf bulunamadı".into(),
                "Bu görünümde gösterilecek fotoğraf yok.".into(),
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
        Some(Viewer {
            name: p.name.clone(),
            meta: format!(
                "{} · {} · {}×{} · {}/{}",
                human_date(&p.dt),
                human_size(p.size),
                p.width,
                p.height,
                index + 1,
                self.count()
            ),
            path: p.path.clone(),
            favorite: self.settings.is_favorite(&p.path),
            width: w,
            height: h,
        })
    }

    pub fn photo_url(&self, display: i32) -> String {
        self.photo(display)
            .map(|p| file_uri(&p.path))
            .unwrap_or_default()
    }

    // -------------------------------------------------------------- içe aktarma

    /// Dosyaları ilk kaynak klasöre kopyalar (`MainWindow::importPhotos`): aynı ad varsa `ad-1.uzantı`.
    pub fn import_files(&self, files: &[String]) -> usize {
        let Some(dest) = self.settings.folders().first() else {
            return 0;
        };
        let mut copied = 0;
        for f in files {
            let name = file_name(f);
            let (base, suffix) = match name.rfind('.') {
                Some(i) => (&name[..i], &name[i + 1..]),
                None => (name, ""),
            };
            if copy_without_overwrite(f, dest, name, base, suffix) {
                copied += 1;
            }
        }
        copied
    }
}

/// `ad`, yoksa `ad-1.uzantı`, `ad-2.uzantı`... adıyla kopyalar. Hedef `create_new` ile açılır:
/// arada başka biri aynı adı oluştursa bile var olan dosyanın üzerine yazılmaz.
fn copy_without_overwrite(src: &str, dest: &str, name: &str, base: &str, suffix: &str) -> bool {
    let Ok(mut input) = std::fs::File::open(src) else {
        return false;
    };
    let mut target = format!("{dest}/{name}");
    for i in 1..=10_000u32 {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
        {
            Ok(mut out) => {
                if std::io::copy(&mut input, &mut out).is_ok() {
                    return true;
                }
                drop(out);
                let _ = std::fs::remove_file(&target);
                return false;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                target = format!("{dest}/{base}-{i}.{suffix}");
            }
            Err(_) => return false,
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
            path: format!("/r/{i}.jpg"),
            root: "/r".into(),
            folder: "/r".into(),
            name: format!("{i}.jpg"),
            size: 10,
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
        st.filter_kind = "videos".into();
        assert_eq!(st.empty_state().unwrap().0, "2. adımda gelecek");
    }
}
