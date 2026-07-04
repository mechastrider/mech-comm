//! System locale detection for the first-run default language.

use mech_comm_application::dto::Language;

/// Best-effort detection of the user's OS language; falls back to English.
pub fn detect_system_language() -> Language {
    detect_impl().unwrap_or(Language::En)
}

#[cfg(target_os = "windows")]
fn detect_impl() -> Option<Language> {
    use windows::Win32::Globalization::GetUserDefaultLocaleName;
    use windows::Win32::System::SystemServices::LOCALE_NAME_MAX_LENGTH;

    let mut buf = [0u16; LOCALE_NAME_MAX_LENGTH as usize];
    let len = unsafe { GetUserDefaultLocaleName(&mut buf) };
    if len <= 0 {
        return None;
    }
    let name = String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)]);
    language_from_locale_tag(&name)
}

#[cfg(not(target_os = "windows"))]
fn detect_impl() -> Option<Language> {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(var) {
            if let Some(lang) = language_from_locale_tag(&value) {
                return Some(lang);
            }
        }
    }
    None
}

fn language_from_locale_tag(tag: &str) -> Option<Language> {
    let prefix: String = tag
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    Language::from_code(&prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_tags_map_to_languages() {
        assert_eq!(language_from_locale_tag("ru-RU"), Some(Language::Ru));
        assert_eq!(language_from_locale_tag("ru_RU.UTF-8"), Some(Language::Ru));
        assert_eq!(language_from_locale_tag("en-US"), Some(Language::En));
        assert_eq!(language_from_locale_tag("en"), Some(Language::En));
        assert_eq!(language_from_locale_tag("de-DE"), None);
        assert_eq!(language_from_locale_tag(""), None);
    }
}
