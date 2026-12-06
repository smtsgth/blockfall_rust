//! Windows system font loading (design_spec §25).

use macroquad::text::{load_ttf_font_from_bytes, set_default_font};
use std::path::PathBuf;

/// Preferred fonts, in order. All ship with Windows 10/11 (Japanese capable first).
pub const CANDIDATES: [&str; 5] = ["BIZ-UDGothicB.ttc", "meiryob.ttc", "YuGothB.ttc", "msgothic.ttc", "segoeuib.ttf"];

pub fn fonts_dir() -> PathBuf {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    PathBuf::from(windir).join("Fonts")
}

/// Japanese-capable fonts on Linux / macOS, tried after the Windows ones.
pub const FALLBACK_PATHS: [&str; 6] = [
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
    "/usr/share/fonts/opentype/ipafont-gothic/ipag.ttf",
    "/usr/share/fonts/truetype/fonts-japanese-gothic.ttf",
    "/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc",
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
];

pub fn candidate_paths() -> Vec<PathBuf> {
    let dir = fonts_dir();
    CANDIDATES.iter().map(|n| dir.join(n)).chain(FALLBACK_PATHS.iter().map(PathBuf::from)).collect()
}

/// Loads the first usable font (Windows first, then Linux / macOS fallbacks) and makes it macroquad's default font.
/// Returns the file name used, or None (built-in font stays active).
pub fn install_windows_font() -> Option<String> {
    for path in candidate_paths() {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        if let Ok(font) = load_ttf_font_from_bytes(&bytes) {
            set_default_font(font);
            return path.file_name().map(|n| n.to_string_lossy().into_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn a_windows_font_is_available() {
        assert!(candidate_paths().iter().any(|p| p.exists()), "no candidate font in {:?}", fonts_dir());
    }

    /// The first available font must parse (TTC index 0) and contain Japanese glyphs.
    #[test]
    fn first_font_parses_and_has_japanese() {
        let Some(path) = candidate_paths().into_iter().find(|p| p.exists()) else { return };
        let bytes = std::fs::read(&path).unwrap();
        let font = fontdue::Font::from_bytes(bytes.as_slice(), fontdue::FontSettings::default())
            .unwrap_or_else(|e| panic!("{path:?}: {e}"));
        if !path.to_string_lossy().contains("segoe") {
            for ch in ['設', '定', 'ゲ', 'ー', 'ム', 'A', '←'] {
                assert_ne!(font.lookup_glyph_index(ch), 0, "{path:?} lacks {ch}");
            }
        }
    }
}
