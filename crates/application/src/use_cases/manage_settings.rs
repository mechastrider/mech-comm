use std::sync::{Arc, Mutex};

use mech_comm_domain::{AppError, AppResult};

use crate::dto::{
    settings_policy, AppConfig, ConfigSaveState, SettingsApplyState, SettingsApplyStatus,
    UiPreferences,
};
use crate::ports::{ConfigRepository, RiskySettingsExecutor};

const SAVE_DEBOUNCE_SECS: f64 = 0.45;

pub struct SettingsUseCase {
    repo: Arc<dyn ConfigRepository>,
    risky: Arc<dyn RiskySettingsExecutor>,
    inner: Mutex<Inner>,
}

struct Inner {
    active: AppConfig,
    draft: AppConfig,
    config_dirty: bool,
    last_change_at_secs: f64,
    save_state: ConfigSaveState,
    apply_generation: u64,
    apply_state: SettingsApplyState,
}

impl SettingsUseCase {
    pub fn new(
        repo: Arc<dyn ConfigRepository>,
        risky: Arc<dyn RiskySettingsExecutor>,
        initial: AppConfig,
    ) -> Self {
        Self {
            repo,
            risky,
            inner: Mutex::new(Inner {
                active: initial.clone(),
                draft: initial,
                config_dirty: false,
                last_change_at_secs: 0.0,
                save_state: ConfigSaveState::Idle,
                apply_generation: 0,
                apply_state: SettingsApplyState::Idle,
            }),
        }
    }

    pub fn load_from_repo(&self) -> AppResult<()> {
        let loaded = self.repo.load()?;
        let mut g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        g.active = loaded.clone();
        g.draft = loaded;
        g.config_dirty = false;
        g.save_state = ConfigSaveState::Idle;
        Ok(())
    }

    pub fn active_snapshot(&self) -> AppResult<AppConfig> {
        let g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        Ok(g.active.clone())
    }

    pub fn draft_snapshot(&self) -> AppResult<AppConfig> {
        let g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        Ok(g.draft.clone())
    }

    pub fn set_draft(&self, draft: AppConfig) -> AppResult<()> {
        let mut g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        g.draft = draft;
        Ok(())
    }

    /// Store a risky draft and assign an id to the apply operation before its
    /// background worker starts. The id lets polling clients distinguish this
    /// operation from an earlier terminal state.
    pub fn queue_risky_draft(&self, draft: AppConfig) -> AppResult<u64> {
        let mut g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        g.apply_generation = g
            .apply_generation
            .checked_add(1)
            .ok_or_else(|| AppError::Other {
                message: "settings apply generation exhausted".into(),
            })?;
        g.draft = draft;
        g.apply_state = SettingsApplyState::Queued;
        Ok(g.apply_generation)
    }

    pub fn sync_draft_from_active(&self) -> AppResult<()> {
        let mut g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        g.draft = g.active.clone();
        Ok(())
    }

    pub fn discard_draft_risky(&self) -> AppResult<()> {
        let mut g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        let active = g.active.clone();
        settings_policy::reset_draft_risky_to_active(&active, &mut g.draft);
        Ok(())
    }

    /// Merge safe fields from `source` into active and mirror them into draft.
    pub fn apply_safe_from(&self, source: &AppConfig, now_secs: f64) -> AppResult<()> {
        let mut g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        settings_policy::merge_safe_into_active(source, &mut g.active);
        let active = g.active.clone();
        settings_policy::sync_draft_safe_from_active(&active, &mut g.draft);
        g.config_dirty = true;
        g.last_change_at_secs = now_secs;
        Ok(())
    }

    pub fn set_ui_preferences(&self, ui: UiPreferences, now_secs: f64) -> AppResult<()> {
        let mut g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        g.active.ui = ui.clone();
        g.draft.ui = ui;
        g.config_dirty = true;
        g.last_change_at_secs = now_secs;
        Ok(())
    }

    pub fn save_state_snapshot(&self) -> AppResult<ConfigSaveState> {
        let g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        Ok(g.save_state.clone())
    }

    pub fn apply_state_snapshot(&self) -> AppResult<SettingsApplyState> {
        let g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        Ok(g.apply_state.clone())
    }

    pub fn apply_status_snapshot(&self) -> AppResult<SettingsApplyStatus> {
        let g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        Ok(SettingsApplyStatus {
            generation: g.apply_generation,
            state: g.apply_state.clone(),
        })
    }

    pub fn draft_risky_differs_from_active(&self) -> AppResult<bool> {
        let g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        Ok(settings_policy::risky_parts_differ(&g.active, &g.draft))
    }

    /// Debounced persist: call each frame with monotonic `now_secs`.
    pub fn tick_persist(&self, now_secs: f64) -> AppResult<()> {
        let mut g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        if !g.config_dirty {
            return Ok(());
        }
        if now_secs - g.last_change_at_secs < SAVE_DEBOUNCE_SECS {
            return Ok(());
        }
        g.save_state = ConfigSaveState::Saving;
        let to_save = g.active.clone();
        drop(g);

        let res = self.repo.save(&to_save);

        let mut g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        match res {
            Ok(()) => {
                g.save_state = ConfigSaveState::Saved;
                g.config_dirty = false;
            }
            Err(e) => {
                g.save_state = ConfigSaveState::Failed(e.to_string());
            }
        }
        Ok(())
    }

    /// Force immediate save (e.g. after successful risky apply).
    pub fn persist_now(&self) -> AppResult<()> {
        let to_save = {
            let mut g = self.inner.lock().map_err(|e| AppError::Other {
                message: format!("settings lock poisoned: {e}"),
            })?;
            g.save_state = ConfigSaveState::Saving;
            g.active.clone()
        };
        let res = self.repo.save(&to_save);
        let mut g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        match res {
            Ok(()) => {
                g.save_state = ConfigSaveState::Saved;
                g.config_dirty = false;
                Ok(())
            }
            Err(e) => {
                g.save_state = ConfigSaveState::Failed(e.to_string());
                Err(e)
            }
        }
    }

    /// Phased risky apply: caller should stop pipeline first. Updates apply_state for UI polling.
    pub fn apply_risky_draft_sync(&self, now_secs: f64) -> AppResult<()> {
        {
            let mut g = self.inner.lock().map_err(|e| AppError::Other {
                message: format!("settings lock poisoned: {e}"),
            })?;
            if !settings_policy::risky_parts_differ(&g.active, &g.draft) {
                g.apply_state = SettingsApplyState::Applied;
                return Ok(());
            }
            g.apply_state = SettingsApplyState::Preflighting;
        }

        let draft = self.draft_snapshot()?;

        if let Err(e) = self.risky.preflight_stt(&draft.stt) {
            self.set_apply_failed(e.to_string());
            return Err(e);
        }
        if let Err(e) = self.risky.preflight_vad(&draft.vad) {
            self.set_apply_failed(e.to_string());
            return Err(e);
        }

        self.set_apply_state(SettingsApplyState::WarmingUp);
        if let Err(e) = self.risky.replace_vad_engine(&draft.vad) {
            self.set_apply_failed(e.to_string());
            return Err(e);
        }

        self.set_apply_state(SettingsApplyState::Switching);
        self.risky.apply_language(draft.command_language());
        if let Err(e) = self.risky.replace_stt_engine(&draft.stt) {
            self.set_apply_failed(e.to_string());
            return Err(e);
        }

        {
            let mut g = self.inner.lock().map_err(|e| AppError::Other {
                message: format!("settings lock poisoned: {e}"),
            })?;
            settings_policy::copy_risky_from(&draft, &mut g.active);
            g.draft = g.active.clone();
            g.apply_state = SettingsApplyState::Applied;
            g.config_dirty = true;
            g.last_change_at_secs = now_secs;
        }

        self.persist_now()?;
        Ok(())
    }

    fn set_apply_state(&self, state: SettingsApplyState) {
        if let Ok(mut g) = self.inner.lock() {
            g.apply_state = state;
        }
    }

    fn set_apply_failed(&self, msg: String) {
        if let Ok(mut g) = self.inner.lock() {
            g.apply_state = SettingsApplyState::Failed(msg);
        }
    }

    pub fn fail_current_apply(&self, message: String) -> AppResult<()> {
        let mut g = self.inner.lock().map_err(|e| AppError::Other {
            message: format!("settings lock poisoned: {e}"),
        })?;
        g.apply_state = SettingsApplyState::Failed(message);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::{KeyInputMode, SttEngineKind};
    use crate::ports::NoopRiskySettingsExecutor;

    struct MemRepo {
        cell: Mutex<Option<AppConfig>>,
    }

    impl MemRepo {
        fn new() -> Self {
            Self {
                cell: Mutex::new(None),
            }
        }
    }

    impl ConfigRepository for MemRepo {
        fn load(&self) -> AppResult<AppConfig> {
            Ok(self
                .cell
                .lock()
                .map_err(|e| AppError::Other {
                    message: e.to_string(),
                })?
                .clone()
                .unwrap_or_default())
        }

        fn save(&self, config: &AppConfig) -> AppResult<()> {
            *self.cell.lock().unwrap() = Some(config.clone());
            Ok(())
        }
    }

    #[test]
    fn debounce_skips_immediate_second_tick() {
        let repo = Arc::new(MemRepo::new());
        let uc = SettingsUseCase::new(
            repo.clone(),
            Arc::new(NoopRiskySettingsExecutor),
            AppConfig::default(),
        );
        uc.apply_safe_from(
            &AppConfig {
                keyboard: crate::dto::KeyboardConfig {
                    mode: KeyInputMode::VK,
                    default_delay_ms: 10,
                    profile: None,
                },
                ..AppConfig::default()
            },
            1.0,
        )
        .unwrap();
        uc.tick_persist(1.1).unwrap();
        assert!(repo.cell.lock().unwrap().is_none());

        uc.tick_persist(2.0).unwrap();
        assert!(repo.cell.lock().unwrap().is_some());
    }

    #[test]
    fn risky_apply_updates_active() {
        let repo = Arc::new(MemRepo::new());
        let uc = SettingsUseCase::new(
            repo.clone(),
            Arc::new(NoopRiskySettingsExecutor),
            AppConfig::default(),
        );
        let mut d = uc.draft_snapshot().unwrap();
        d.stt.model_path = "x".into();
        d.stt.engine = SttEngineKind::Vosk;
        uc.set_draft(d).unwrap();
        uc.apply_risky_draft_sync(0.0).unwrap();
        let a = uc.active_snapshot().unwrap();
        assert_eq!(a.stt.model_path, "x");
    }

    #[test]
    fn queued_applies_get_distinct_generations_and_keep_terminal_state() {
        let repo = Arc::new(MemRepo::new());
        let uc = SettingsUseCase::new(
            repo,
            Arc::new(NoopRiskySettingsExecutor),
            AppConfig::default(),
        );

        let first = uc.queue_risky_draft(AppConfig::default()).unwrap();
        assert_eq!(
            uc.apply_state_snapshot().unwrap(),
            SettingsApplyState::Queued
        );
        uc.apply_risky_draft_sync(0.0).unwrap();
        assert_eq!(
            uc.apply_state_snapshot().unwrap(),
            SettingsApplyState::Applied
        );

        let second = uc.queue_risky_draft(AppConfig::default()).unwrap();
        assert_eq!(second, first + 1);
        assert_eq!(
            uc.apply_status_snapshot().unwrap(),
            SettingsApplyStatus {
                generation: second,
                state: SettingsApplyState::Queued,
            }
        );
    }
}
