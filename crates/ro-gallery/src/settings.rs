//! Kullanıcı ayarları: `ro-gallery.ini` (Qt'nin QSettings biçimi; okuma/yazma çekirdekteki Qt kabuğundadır).
//!
//! Anahtarlar C++ sürümündekiyle aynıdır, artı `view/showUnreadable`. Pencere geometrisi
//! (`window/geometry`) ayrı yazılır ve diğer anahtarların yazımı onu silmez.

use ro_gallery_core::qstr::clean_path;
use ro_gallery_core::qt::{self, SettingsData};
use std::collections::HashSet;

pub struct Settings {
    path: String,
    folders: Vec<String>,
    favorites: HashSet<String>,
    deleted: HashSet<String>,
    row_height: i32,
    grouping: String,
    show_unreadable: bool,
}

impl Settings {
    pub fn load(path: &str) -> Self {
        let d = qt::read_settings(path);
        Self {
            path: path.to_owned(),
            folders: d.folders,
            favorites: d.favorites.into_iter().collect(),
            deleted: d.deleted.into_iter().collect(),
            row_height: d.row_height,
            grouping: d.grouping,
            show_unreadable: d.show_unreadable,
        }
    }

    fn save(&self) {
        let mut favorites: Vec<String> = self.favorites.iter().cloned().collect();
        let mut deleted: Vec<String> = self.deleted.iter().cloned().collect();
        favorites.sort();
        deleted.sort();
        let data = SettingsData {
            folders: self.folders.clone(),
            favorites,
            deleted,
            row_height: self.row_height,
            grouping: self.grouping.clone(),
            show_unreadable: self.show_unreadable,
        };
        if !qt::update_settings(&self.path, &data) {
            eprintln!("ro-gallery: ayarlar yazılamadı: {}", self.path);
        }
    }

    pub fn folders(&self) -> &[String] {
        &self.folders
    }

    pub fn favorites(&self) -> &HashSet<String> {
        &self.favorites
    }

    pub fn deleted(&self) -> &HashSet<String> {
        &self.deleted
    }

    pub fn row_height(&self) -> i32 {
        self.row_height
    }

    pub fn grouping(&self) -> &str {
        &self.grouping
    }

    /// Klasörü (temizlenmiş yolla) ekler; zaten varsa `false`.
    pub fn add_folder(&mut self, path: &str) -> bool {
        let clean = clean_path(path);
        if self.folders.contains(&clean) {
            return false;
        }
        self.folders.push(clean);
        self.save();
        true
    }

    pub fn remove_folder(&mut self, path: &str) {
        let clean = clean_path(path);
        self.folders.retain(|f| *f != clean);
        self.save();
    }

    pub fn is_favorite(&self, path: &str) -> bool {
        self.favorites.contains(path)
    }

    pub fn toggle_favorite(&mut self, path: &str) {
        if !self.favorites.remove(path) {
            self.favorites.insert(path.to_owned());
        }
        self.save();
    }

    pub fn soft_delete(&mut self, path: &str) {
        self.deleted.insert(path.to_owned());
        self.save();
    }

    pub fn restore(&mut self, path: &str) {
        self.deleted.remove(path);
        self.save();
    }

    pub fn set_row_height(&mut self, h: i32) {
        self.row_height = h;
        self.save();
    }

    pub fn set_grouping(&mut self, g: &str) {
        self.grouping = g.to_owned();
        self.save();
    }

    /// Boyutu okunamayan görseller de gösterilsin mi.
    pub fn show_unreadable(&self) -> bool {
        self.show_unreadable
    }

    pub fn set_show_unreadable(&mut self, on: bool) {
        self.show_unreadable = on;
        self.save();
    }

    pub fn window_rect(&self) -> Option<(i32, i32, i32, i32)> {
        qt::read_window_rect(&self.path)
    }

    pub fn set_window_rect(&self, x: i32, y: i32, w: i32, h: i32) {
        qt::write_window_rect(&self.path, x, y, w, h);
    }
}
