//! Integration checks for settings persistence and YAML lazy save.

use std::sync::Arc;

use mech_comm_application::dto::AppConfig;
use mech_comm_application::ports::{ConfigRepository, NoopRiskySettingsExecutor};
use mech_comm_application::use_cases::SettingsUseCase;
use mech_comm_infrastructure::config::{MemoryConfigRepository, YamlConfigRepository};
use tempfile::TempDir;

#[test]
fn memory_repo_roundtrip_via_settings_use_case() {
    let repo = Arc::new(MemoryConfigRepository::new(AppConfig::default()));
    let uc = SettingsUseCase::new(
        repo.clone(),
        Arc::new(NoopRiskySettingsExecutor),
        AppConfig::default(),
    );

    let mut patch = uc.active_snapshot().unwrap();
    patch.keyboard.default_delay_ms = 77;
    uc.apply_safe_from(&patch, 0.0).unwrap();
    uc.persist_now().unwrap();

    let loaded = repo.load().unwrap();
    assert_eq!(loaded.keyboard.default_delay_ms, 77);
}

#[test]
fn yaml_repo_lazy_save_creates_file() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("user-config.yaml");
    let repo: Arc<dyn ConfigRepository> = Arc::new(YamlConfigRepository::new(Some(path.clone())));
    let uc = SettingsUseCase::new(
        repo.clone(),
        Arc::new(NoopRiskySettingsExecutor),
        AppConfig::default(),
    );

    assert!(!path.exists());
    let mut patch = uc.active_snapshot().unwrap();
    patch.keyboard.default_delay_ms = 99;
    uc.apply_safe_from(&patch, 0.0).unwrap();
    uc.persist_now().unwrap();

    assert!(path.exists());
    let body = std::fs::read_to_string(&path).unwrap();
    assert!(body.contains("default_delay_ms: 99"), "yaml: {body}");
}
