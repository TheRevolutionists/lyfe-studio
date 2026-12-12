//! The suite and its apps, read from brand/brand.json (the same file the rebrand tools use).

use serde::Deserialize;

#[derive(Deserialize, Clone)]
pub struct Suite {
    pub name: String,
    pub publisher: String,
    pub website: String,
    pub releases_repo: String,
}

#[derive(Deserialize, Clone)]
pub struct App {
    pub id: String,
    pub name: String,
    pub tagline: String,
    /// The program's file stem: it is `<exe>.exe` (`lyfe-write.exe`).
    pub exe: String,
    /// The program's old stem (`wordcraft`), for copies installed before the rename.
    pub upstream: String,
    pub colors: [String; 2],
    /// File types it opens (`.pdf`), registered with Windows on install.
    #[serde(default)]
    pub extensions: Vec<String>,
    /// What Windows calls those files ("PDF Document").
    #[serde(default)]
    pub file_kind: String,
}

impl App {
    pub fn accent(&self) -> [u8; 3] {
        let h = self.colors[1].trim_start_matches('#');
        let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("80"), 16).unwrap_or(0x80);
        [byte(0), byte(2), byte(4)]
    }

    pub fn icon_png(&self) -> &'static [u8] {
        match self.id.as_str() {
            "lyfe-synch" => include_bytes!("../../brand/icons/lyfe-synch/lyfe-synch-128.png"),
            "lyfe-write" => include_bytes!("../../brand/icons/lyfe-write/lyfe-write-128.png"),
            "lyfe-sheets" => include_bytes!("../../brand/icons/lyfe-sheets/lyfe-sheets-128.png"),
            "lyfe-slides" => include_bytes!("../../brand/icons/lyfe-slides/lyfe-slides-128.png"),
            "lyfe-photo" => include_bytes!("../../brand/icons/lyfe-photo/lyfe-photo-128.png"),
            "lyfe-pdf" => include_bytes!("../../brand/icons/lyfe-pdf/lyfe-pdf-128.png"),
            "lyfe-film" => include_bytes!("../../brand/icons/lyfe-film/lyfe-film-128.png"),
            "lyfe-mail" => include_bytes!("../../brand/icons/lyfe-mail/lyfe-mail-128.png"),
            "lyfe-music" => include_bytes!("../../brand/icons/lyfe-music/lyfe-music-128.png"),
            _ => LOGO_PNG,
        }
    }
}

pub const LOGO_PNG: &[u8] = include_bytes!("../../brand/icons/lyfe-studio/lyfe-studio-128.png");

#[derive(Deserialize)]
pub struct Brand {
    pub suite: Suite,
    pub apps: Vec<App>,
}

pub fn load() -> Brand {
    serde_json::from_str(include_str!("../../brand/brand.json")).expect("brand.json")
}
