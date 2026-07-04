//! Rust-side UI string localization. Machine tags in the event log stay
//! language-neutral; only human-readable fragments are translated here.
//! Exhaustive `match Language` keeps the tables complete at compile time.

use mech_comm_application::dto::Language;

pub(crate) fn channel_muted_suffix(lang: Language) -> &'static str {
    match lang {
        Language::En => "channel muted",
        Language::Ru => "связь заглушена",
    }
}

pub(crate) fn default_category(lang: Language) -> &'static str {
    match lang {
        Language::En => "PROFILE COMMANDS",
        Language::Ru => "КОМАНДЫ ПРОФИЛЯ",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_languages_have_nonempty_strings() {
        for lang in Language::ALL {
            assert!(!channel_muted_suffix(lang).is_empty());
            assert!(!default_category(lang).is_empty());
        }
    }
}
