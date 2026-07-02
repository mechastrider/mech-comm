use super::AppConfig;

/// Fields that can be changed without restarting STT/VAD engines.
pub fn merge_safe_into_active(source: &AppConfig, active: &mut AppConfig) {
    active.keyboard = source.keyboard.clone();
    active.active_profile_id = source.active_profile_id.clone();
    active.audio.device_id = source.audio.device_id.clone();
    active.ui = source.ui.clone();
    active.obs_overlay = source.obs_overlay.clone();
}

/// Copy safe fields from `active` into `draft` so draft does not carry stale quick settings.
pub fn sync_draft_safe_from_active(active: &AppConfig, draft: &mut AppConfig) {
    draft.keyboard = active.keyboard.clone();
    draft.active_profile_id = active.active_profile_id.clone();
    draft.audio.device_id = active.audio.device_id.clone();
    draft.ui = active.ui.clone();
    draft.obs_overlay = active.obs_overlay.clone();
}

pub fn copy_risky_from(from: &AppConfig, to: &mut AppConfig) {
    to.language = from.language;
    to.audio.sample_rate = from.audio.sample_rate;
    to.audio.channels = from.audio.channels;
    to.audio.frame_ms = from.audio.frame_ms;
    to.vad = from.vad.clone();
    to.stt = from.stt.clone();
}

pub fn reset_draft_risky_to_active(active: &AppConfig, draft: &mut AppConfig) {
    draft.language = active.language;
    draft.audio.sample_rate = active.audio.sample_rate;
    draft.audio.channels = active.audio.channels;
    draft.audio.frame_ms = active.audio.frame_ms;
    draft.vad = active.vad.clone();
    draft.stt = active.stt.clone();
}

pub fn risky_parts_differ(a: &AppConfig, b: &AppConfig) -> bool {
    a.language != b.language || audio_risky(a) != audio_risky(b) || a.vad != b.vad || a.stt != b.stt
}

fn audio_risky(a: &AppConfig) -> (u32, u16, u32) {
    (a.audio.sample_rate, a.audio.channels, a.audio.frame_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::{KeyInputMode, SttEngineKind};

    #[test]
    fn merge_safe_preserves_risky() {
        let mut active = AppConfig::default();
        active.stt.model_path = "models/a".into();
        active.audio.sample_rate = 48000;

        let mut source = active.clone();
        source.keyboard.default_delay_ms = 99;
        source.active_profile_id = Some("p1".into());
        source.audio.device_id = Some("dev1".into());
        source.stt.model_path = "models/b".into();

        merge_safe_into_active(&source, &mut active);
        assert_eq!(active.keyboard.default_delay_ms, 99);
        assert_eq!(active.active_profile_id, Some("p1".into()));
        assert_eq!(active.audio.device_id, Some("dev1".into()));
        assert_eq!(active.stt.model_path, "models/a");
        assert_eq!(active.audio.sample_rate, 48000);
    }

    #[test]
    fn copy_risky_does_not_touch_keyboard() {
        let mut active = AppConfig::default();
        active.keyboard.mode = KeyInputMode::VK;
        let mut from = AppConfig::default();
        from.audio.sample_rate = 44100;
        from.stt.engine = SttEngineKind::Vosk;
        from.stt.model_path = "m".into();
        from.vad.threshold = 0.9;

        copy_risky_from(&from, &mut active);
        assert_eq!(active.audio.sample_rate, 44100);
        assert_eq!(active.stt.model_path, "m");
        assert_eq!(active.vad.threshold, 0.9);
        assert_eq!(active.keyboard.mode, KeyInputMode::VK);
    }

    #[test]
    fn language_change_is_risky() {
        use crate::dto::Language;
        let a = AppConfig::default();
        let mut b = AppConfig::default();
        assert!(!risky_parts_differ(&a, &b));
        b.language = Language::En;
        assert!(risky_parts_differ(&a, &b));

        let mut active = AppConfig::default();
        copy_risky_from(&b, &mut active);
        assert_eq!(active.language, Language::En);
    }

    #[test]
    fn reset_draft_risky_keeps_safe_draft_intact() {
        let active = AppConfig::default();
        let mut draft = AppConfig::default();
        draft.keyboard.default_delay_ms = 123;
        draft.audio.sample_rate = 8000;
        draft.stt.language = "en".into();

        reset_draft_risky_to_active(&active, &mut draft);
        assert_eq!(draft.keyboard.default_delay_ms, 123);
        assert_eq!(draft.audio.sample_rate, active.audio.sample_rate);
        assert_eq!(draft.stt.language, active.stt.language);
    }
}
