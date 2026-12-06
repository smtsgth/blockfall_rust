//! Display language (design_spec §33). Strings are written in pairs at the call
//! site: `t("日本語", "English")` returns the one for the current language.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ja,
    En,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::Ja, Lang::En];

    pub fn label(self) -> &'static str {
        match self {
            Lang::Ja => "日本語",
            Lang::En => "English",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Lang::Ja => "ja",
            Lang::En => "en",
        }
    }

    pub fn from_key(s: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.key().eq_ignore_ascii_case(s))
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(l: Lang) {
    CURRENT.store(if l == Lang::En { 1 } else { 0 }, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == 1 {
        Lang::En
    } else {
        Lang::Ja
    }
}

/// Pick the string for the current language.
pub fn t<'a>(ja: &'a str, en: &'a str) -> &'a str {
    match lang() {
        Lang::Ja => ja,
        Lang::En => en,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T34 (language is global, so all switching is checked in one test)
    #[test]
    fn switching_language_changes_text() {
        set_lang(Lang::En);
        assert_eq!(t("設定", "Settings"), "Settings");
        assert!(crate::voices::name(0).contains("Strings"));
        set_lang(Lang::Ja);
        assert_eq!(t("設定", "Settings"), "設定");
        assert!(crate::voices::name(0).contains("ストリングス"));
        assert_eq!(Lang::from_key("EN"), Some(Lang::En));
    }
}
