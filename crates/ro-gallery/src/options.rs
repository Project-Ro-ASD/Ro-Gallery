//! Komut satırı (C++ sürümündeki `src/main.cpp` ile uyumlu): `--version`, `--help`, `--size WxH`, `--screenshot DOSYA`,
//! `--viewer-shot DOSYA`.

use std::sync::OnceLock;

/// Sürüm: paket derlemesi `RO_GALLERY_VERSION` ile verir (etiketteki sürüm), yoksa Cargo sürümü.
pub const VERSION: &str = match option_env!("RO_GALLERY_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Options {
    pub size: Option<(i32, i32)>,
    pub screenshot: Option<String>,
    pub viewer_shot: Option<String>,
    /// Gizli ölçüm kancası: kitaplık yüklenince ızgarayı baştan sona ve geri kaydırır, `bench: done` yazar.
    pub bench_scroll: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    Run(Options),
    /// Çıktı yazıldı; verilen kodla çık.
    Exit(i32),
}

static OPTIONS: OnceLock<Options> = OnceLock::new();

pub fn set_global(o: Options) {
    let _ = OPTIONS.set(o);
}

pub fn global() -> Options {
    OPTIONS.get().cloned().unwrap_or_default()
}

const HELP: &str = "Usage: ro-gallery [options]
Ro-Gallery photo library and viewer

Options:
  -h, --help             Displays help on commandline options.
  -v, --version          Displays version information.
  --size <size>          Window size (WIDTHxHEIGHT)
  --screenshot <file>    Save window screenshot and exit
  --viewer-shot <file>   Save viewer screenshot and exit
";

fn parse_size(s: &str) -> Option<(i32, i32)> {
    let (w, h) = s.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// `args` program adını içermez. Çıktıyı `out`/`err` yerine standart akışlara yazar.
pub fn parse(args: &[String]) -> Parsed {
    let mut o = Options::default();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let (name, inline) = match a.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n, Some(v.to_owned())),
            _ => (a, None),
        };
        match name {
            "-h" | "--help" => {
                print!("{HELP}");
                return Parsed::Exit(0);
            }
            "--bench-scroll" => o.bench_scroll = true,
            "-v" | "--version" => {
                println!("ro-gallery {VERSION}");
                return Parsed::Exit(0);
            }
            "--size" | "--screenshot" | "--viewer-shot" => {
                let value = match inline {
                    Some(v) => v,
                    None => {
                        i += 1;
                        match args.get(i) {
                            Some(v) => v.clone(),
                            None => {
                                eprintln!("Missing value after '{name}'.");
                                return Parsed::Exit(1);
                            }
                        }
                    }
                };
                match name {
                    "--size" => o.size = parse_size(&value).filter(|&(w, h)| w > 0 && h > 0),
                    "--screenshot" => o.screenshot = Some(value),
                    _ => o.viewer_shot = Some(value),
                }
            }
            n if n.starts_with("--") => {
                eprintln!("Unknown option '{}'.", &n[2..]);
                return Parsed::Exit(1);
            }
            // Tek tireli Qt seçenekleri (-platform vb.) ve konumsal argümanlar QApplication'a bırakılır.
            _ => {}
        }
        i += 1;
    }
    Parsed::Run(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_owned()).collect()
    }

    #[test]
    fn parses_options() {
        let Parsed::Run(o) = parse(&s(&["--size", "960x640", "--screenshot=/tmp/a.png"])) else {
            panic!()
        };
        assert_eq!(o.size, Some((960, 640)));
        assert_eq!(o.screenshot.as_deref(), Some("/tmp/a.png"));
        assert_eq!(parse(&s(&["--nope"])), Parsed::Exit(1));
        assert_eq!(parse(&s(&["--size"])), Parsed::Exit(1));
        assert_eq!(parse(&s(&["--version"])), Parsed::Exit(0));
        assert!(matches!(
            parse(&s(&["-platform", "offscreen"])),
            Parsed::Run(_)
        ));
    }
}
