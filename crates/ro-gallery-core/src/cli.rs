//! Arayüzsüz eşlik komutları (`src/cli.cpp`):
//!
//! ```text
//! ro-gallery --dump-library [--settings INI] [--search METİN]... KÖK...
//! ro-gallery --dump-settings GİRİŞ.ini ÇIKIŞ.ini
//! ro-gallery --exif-date DOSYA...
//! ro-gallery --is-image AD...
//! ```

use crate::exif;
use crate::json::{Json, Object};
use crate::library::{self, Photo};
use crate::qstr::{self, cmp_utf16};
use crate::qt::{self, SettingsData};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;

const COMMANDS: [&str; 4] = [
    "--dump-library",
    "--dump-settings",
    "--exif-date",
    "--is-image",
];

/// `args` program adını içermez. Parity komutu değilse `None`; aksi halde çıkış kodu.
pub fn run(args: &[String]) -> Option<i32> {
    let cmd = args.first()?.as_str();
    if !COMMANDS.contains(&cmd) {
        return None;
    }
    qt::init();
    let rest = &args[1..];
    Some(match cmd {
        "--dump-library" => dump_library(rest),
        "--dump-settings" => dump_settings(rest),
        "--exif-date" => exif_dates(rest),
        _ => is_image(rest),
    })
}

fn print_json(value: Object) {
    let text = Json::Object(value).to_qt_string();
    let mut out = std::io::stdout().lock();
    // Kapanmış bir boru (ör. `| head`) hata sayılmaz; C++ fwrite da sonucu denetlemiyordu.
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

fn usage(msg: &str) -> i32 {
    eprintln!("ro-gallery: {msg}");
    2
}

fn indices_of(subset: &[&Photo], index_by_path: &HashMap<&str, usize>) -> Json {
    Json::Array(
        subset
            .iter()
            .map(|p| Json::Int(index_by_path.get(p.path.as_str()).map_or(-1, |&i| i as i64)))
            .collect(),
    )
}

/// Tekrarları atar, UTF-16 sırasına göre (`std::sort` + `QString <`) sıralar.
fn sorted_unique(list: &[String]) -> Vec<String> {
    let mut v: Vec<String> = list
        .iter()
        .collect::<HashSet<_>>()
        .into_iter()
        .cloned()
        .collect();
    v.sort_by(|a, b| cmp_utf16(a, b));
    v
}

fn dump_library(args: &[String]) -> i32 {
    let mut settings_path = String::new();
    let mut searches: Vec<&str> = Vec::new();
    let mut roots: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--settings" || a == "--search" {
            if i + 1 >= args.len() {
                return usage("--settings ve --search bir değer ister");
            }
            i += 1;
            if a == "--settings" {
                settings_path = args[i].clone();
            } else {
                searches.push(&args[i]);
            }
        } else {
            roots.push(args[i].clone());
        }
        i += 1;
    }
    if roots.is_empty() {
        return usage("--dump-library en az bir kök klasör ister");
    }

    let mut fav = HashSet::new();
    let mut del = HashSet::new();
    if !settings_path.is_empty() {
        let s = qt::read_settings(&settings_path);
        fav = s.favorites.into_iter().collect();
        del = s.deleted.into_iter().collect();
    }

    let photos = library::scan_folders(&roots);
    let mut index_by_path: HashMap<&str, usize> = HashMap::new();
    let mut photo_arr = Vec::with_capacity(photos.len());
    for (i, p) in photos.iter().enumerate() {
        index_by_path.insert(&p.path, i);
        let mut o = Object::new();
        o.insert("path", Json::str(&p.path));
        o.insert("root", Json::str(&p.root));
        o.insert("folder", Json::str(&p.folder));
        o.insert("name", Json::str(&p.name));
        o.insert("size", Json::Int(i64::try_from(p.size).unwrap_or(i64::MAX)));
        o.insert("dt", Json::str(library::format_dt(&p.dt)));
        o.insert("width", Json::Int(i64::from(p.width)));
        o.insert("height", Json::Int(i64::from(p.height)));
        // Fotoğrafların çıktısı değişmez; videolarda tür ve süre eklenir.
        if p.is_video() {
            o.insert("kind", Json::str("video"));
            o.insert("duration", Json::Int(p.duration_ms));
        }
        match &p.live {
            library::Live::None => {}
            library::Live::Paired(video) => {
                o.insert("live", Json::str("paired"));
                o.insert("liveVideo", Json::str(qstr::file_name(video)));
            }
            library::Live::Embedded(start) => {
                o.insert("live", Json::str("embedded"));
                o.insert(
                    "liveStart",
                    Json::Int(i64::try_from(*start).unwrap_or(i64::MAX)),
                );
            }
        }
        if p.spherical {
            o.insert("spherical", Json::Bool(true));
        }
        photo_arr.push(Json::Object(o));
    }

    let mut groups = Object::new();
    for mode in ["years", "months", "days"] {
        let arr = library::group_photos(&photos, mode)
            .iter()
            .map(|g| {
                let mut o = Object::new();
                o.insert("label", Json::str(&g.label));
                o.insert("subtitle", Json::str(&g.subtitle));
                o.insert("photos", indices_of(&g.photos, &index_by_path));
                Json::Object(o)
            })
            .collect();
        groups.insert(mode, Json::Array(arr));
    }

    let mut filters = Object::new();
    const KINDS: [&str; 9] = [
        "library",
        "photos",
        "videos",
        "favorites",
        "deleted",
        "util:live",
        "util:panoramas",
        "util:screenshots",
        "util:360",
    ];
    for kind in KINDS {
        let subset = library::apply_filter(&photos, kind, "", &fav, &del);
        filters.insert(kind, indices_of(&subset, &index_by_path));
    }
    for root in &roots {
        for kind in ["source", "album"] {
            let subset = library::apply_filter(&photos, kind, root, &fav, &del);
            filters.insert(
                format!("{kind}:{root}"),
                indices_of(&subset, &index_by_path),
            );
        }
    }

    let mut search = Object::new();
    let visible = library::apply_filter(&photos, "library", "", &fav, &del);
    for term in searches {
        let hits = library::apply_search(&visible, term);
        search.insert(term, indices_of(&hits, &index_by_path));
    }

    let mut top = Object::new();
    top.insert("photos", Json::Array(photo_arr));
    top.insert("groups", groups.into());
    top.insert("filters", filters.into());
    top.insert("search", search.into());
    print_json(top);
    0
}

fn dump_settings(args: &[String]) -> i32 {
    let [input, output] = args else {
        return usage("--dump-settings GİRİŞ.ini ÇIKIŞ.ini ister");
    };
    let s = qt::read_settings(input);
    let favorites = sorted_unique(&s.favorites);
    let deleted = sorted_unique(&s.deleted);

    let mut o = Object::new();
    o.insert("folders", Json::strings(s.folders.iter().cloned()));
    o.insert("favorites", Json::strings(favorites.iter().cloned()));
    o.insert("deleted", Json::strings(deleted.iter().cloned()));
    o.insert("rowHeight", Json::Int(i64::from(s.row_height)));
    o.insert("grouping", Json::str(&s.grouping));
    o.insert("showUnreadable", Json::Bool(s.show_unreadable));
    print_json(o);

    // Qt'nin INI yazım biçimini kaydetmek için okunanı sıralı listelerle yeniden yaz.
    let out = SettingsData {
        folders: s.folders,
        favorites,
        deleted,
        row_height: s.row_height,
        grouping: s.grouping,
        show_unreadable: s.show_unreadable,
    };
    if qt::write_settings(output, &out) {
        0
    } else {
        1
    }
}

fn exif_dates(args: &[String]) -> i32 {
    if args.is_empty() {
        return usage("--exif-date en az bir dosya ister");
    }
    let mut result = Object::new();
    for f in args {
        let value = exif::date_only(Path::new(f))
            .map_or(Json::Null, |dt| Json::str(library::format_dt(&dt)));
        result.insert(f.as_str(), value);
    }
    print_json(result);
    0
}

fn is_image(args: &[String]) -> i32 {
    let mut result = Object::new();
    for f in args {
        result.insert(f.as_str(), Json::Bool(library::is_image_file(f)));
    }
    print_json(result);
    0
}
