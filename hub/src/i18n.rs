//! Tiny ja/en translator over the generated tables. Missing keys fall back to English, then to the key itself.
use crate::i18n_data::{EN, JA};
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ja,
    En,
}

static EN_MAP: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| EN.iter().copied().collect());
static JA_MAP: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| JA.iter().copied().collect());

impl Lang {
    /// `auto` follows the OS UI language.
    pub fn resolve(setting: &str) -> Lang {
        match setting {
            "ja" => Lang::Ja,
            "en" => Lang::En,
            _ => {
                if sys_locale::get_locale().is_some_and(|l| l.to_lowercase().starts_with("ja")) {
                    Lang::Ja
                } else {
                    Lang::En
                }
            }
        }
    }

    pub fn lookup(self, key: &str) -> Option<&'static str> {
        let primary = if self == Lang::Ja { &*JA_MAP } else { &*EN_MAP };
        primary.get(key).or_else(|| EN_MAP.get(key)).copied()
    }

    /// Translate `key`; unknown keys come back unchanged.
    pub fn t(self, key: &str) -> String {
        self.lookup(key).map(str::to_string).unwrap_or_else(|| key.to_string())
    }

    /// Translate and substitute `{name}` placeholders.
    pub fn tf(self, key: &str, args: &[(&str, &str)]) -> String {
        let mut s = self.t(key);
        for (k, v) in args {
            s = s.replace(&format!("{{{k}}}"), v);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_have_the_same_keys() {
        for (k, _) in EN {
            assert!(JA_MAP.contains_key(k), "ja missing {k}");
        }
        for (k, _) in JA {
            assert!(EN_MAP.contains_key(k), "en missing {k}");
        }
    }

    #[test]
    fn placeholders_and_fallback() {
        assert_eq!(Lang::En.tf("backups.started", &[("name", "X")]), "Backing up “X”…");
        assert_eq!(Lang::En.t("no.such.key"), "no.such.key");
        assert!(Lang::Ja.t("nav.projects").contains("プロジェクト"));
    }
}
