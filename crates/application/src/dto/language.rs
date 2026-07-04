use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

/// Application language: drives UI texts, command profiles, and STT defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    #[default]
    Ru,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::En, Language::Ru];

    pub fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Ru => "ru",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" => Some(Language::En),
            "ru" => Some(Language::Ru),
            _ => None,
        }
    }
}

/// Shared mutable language cell injected into infrastructure components,
/// so port trait signatures stay language-agnostic.
#[derive(Debug, Clone, Default)]
pub struct LanguageHandle(Arc<RwLock<Language>>);

impl LanguageHandle {
    pub fn new(language: Language) -> Self {
        Self(Arc::new(RwLock::new(language)))
    }

    pub fn get(&self) -> Language {
        self.0.read().map(|l| *l).unwrap_or_default()
    }

    pub fn set(&self, language: Language) {
        if let Ok(mut slot) = self.0.write() {
            *slot = language;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serde_roundtrip_codes() {
        assert_eq!(serde_json::to_string(&Language::En).unwrap(), "\"en\"");
        assert_eq!(serde_json::to_string(&Language::Ru).unwrap(), "\"ru\"");
        assert_eq!(
            serde_json::from_str::<Language>("\"en\"").unwrap(),
            Language::En
        );
        assert_eq!(
            serde_json::from_str::<Language>("\"ru\"").unwrap(),
            Language::Ru
        );
    }

    #[test]
    fn from_code_matches_code() {
        for lang in Language::ALL {
            assert_eq!(Language::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Language::from_code("EN"), Some(Language::En));
        assert_eq!(Language::from_code("de"), None);
    }

    #[test]
    fn handle_get_set() {
        let handle = LanguageHandle::new(Language::Ru);
        assert_eq!(handle.get(), Language::Ru);
        let clone = handle.clone();
        clone.set(Language::En);
        assert_eq!(handle.get(), Language::En);
    }
}
