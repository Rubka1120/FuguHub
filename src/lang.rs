use serde::{Deserialize, Serialize};
use std::{
    env,
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    System,
    Russian,
    English,
}
impl Language {
    pub fn apply(self) {
        let russian = match self {
            Self::System => *SYSTEM_RUSSIAN,
            Self::Russian => true,
            Self::English => false,
        };
        RUSSIAN.store(russian, Ordering::Relaxed);
    }
}

fn detect(mut get: impl FnMut(&str) -> Option<String>) -> bool {
    for name in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        let Some(value) = get(name) else { continue };
        if value.trim().is_empty() {
            continue;
        }
        for locale in value.split(':') {
            let code = locale
                .trim()
                .split(['_', '-', '.', '@'])
                .next()
                .unwrap_or_default();
            if code.eq_ignore_ascii_case("ru") {
                return true;
            }
            if code.eq_ignore_ascii_case("en") {
                return false;
            }
        }
        if name != "LANGUAGE" {
            return false;
        }
    }
    false
}
static RUSSIAN: LazyLock<AtomicBool> = LazyLock::new(|| AtomicBool::new(*SYSTEM_RUSSIAN));
static SYSTEM_RUSSIAN: LazyLock<bool> = LazyLock::new(|| detect(|name| env::var(name).ok()));
pub fn tr(ru: &'static str, en: &'static str) -> &'static str {
    if russian() { ru } else { en }
}
pub fn russian() -> bool {
    RUSSIAN.load(Ordering::Relaxed)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detect_message_locale() {
        let ru = |vars: &[(&str, &str)]| {
            detect(|k| {
                vars.iter()
                    .find(|(key, _)| *key == k)
                    .map(|(_, v)| v.to_string())
            })
        };
        assert!(ru(&[("LANG", "ru_RU.UTF-8")]));
        assert!(ru(&[
            ("LC_ALL", ""),
            ("LC_MESSAGES", "ru-RU"),
            ("LANG", "en_US")
        ]));
        assert!(!ru(&[("LC_ALL", "en_GB.UTF-8"), ("LC_MESSAGES", "ru_RU")]));
        assert!(!ru(&[("LC_MESSAGES", "en_US"), ("LANG", "ru_RU")]));
        assert!(ru(&[("LANGUAGE", "de:ru:en")]));
        assert!(!ru(&[("LANG", "C.UTF-8")]));
        assert!(!ru(&[]));
    }
}
