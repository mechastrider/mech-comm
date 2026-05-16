use std::path::{Path, PathBuf};

use mech_comm_application::dto::AppConfig;
use mech_comm_application::ports::ConfigRepository;
use mech_comm_domain::{AppError, AppResult};
use tracing;

pub struct YamlConfigRepository {
    cli_path: Option<PathBuf>,
}

impl YamlConfigRepository {
    pub fn new(cli_path: Option<PathBuf>) -> Self {
        Self { cli_path }
    }

    fn resolve_path(&self) -> Option<PathBuf> {
        if let Some(ref p) = self.cli_path {
            return Some(p.clone());
        }
        let cwd = std::env::current_dir().ok()?;
        let p = cwd.join("config.yaml");
        if p.exists() {
            return Some(p);
        }
        if let Some(dir) = platform_config_dir() {
            let p = dir.join("config.yaml");
            if p.exists() {
                return Some(p);
            }
        }
        None
    }

    fn load_from_file(path: &Path) -> AppResult<AppConfig> {
        let contents = std::fs::read_to_string(path).map_err(|e| AppError::Config {
            msg: format!("failed to read {}: {e}", path.display()),
        })?;
        let defaults = serde_json::to_value(AppConfig::default())
            .map_err(|e| AppError::Config { msg: e.to_string() })?;
        let file_value: serde_yaml::Value =
            serde_yaml::from_str(&contents).map_err(|e| AppError::Config {
                msg: format!("invalid YAML in {}: {e}", path.display()),
            })?;
        let file_json = serde_json::to_value(file_value)
            .map_err(|e| AppError::Config { msg: e.to_string() })?;
        let merged = deep_merge(defaults, file_json);
        let config: AppConfig = serde_json::from_value(merged).map_err(|e| AppError::Config {
            msg: format!("invalid config structure in {}: {e}", path.display()),
        })?;
        Ok(config)
    }
}

impl ConfigRepository for YamlConfigRepository {
    fn load(&self) -> AppResult<AppConfig> {
        match self.resolve_path() {
            Some(path) if path.exists() => {
                tracing::debug!(path = %path.display(), "loading config from file");
                Self::load_from_file(&path)
            }
            _ => {
                tracing::debug!("no config file found, using defaults");
                Ok(AppConfig::default())
            }
        }
    }

    fn save(&self, config: &AppConfig) -> AppResult<()> {
        let path = match self.resolve_path() {
            Some(p) => p,
            None => {
                let dir = platform_config_dir().unwrap_or_else(|| {
                    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                });
                dir.join("config.yaml")
            }
        };

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| AppError::Config {
                msg: format!(
                    "failed to create config directory {}: {e}",
                    parent.display()
                ),
            })?;
        }

        let yaml_str = serde_yaml::to_string(config).map_err(|e| AppError::Config {
            msg: format!("failed to serialize config: {e}"),
        })?;

        let tmp_path = path.with_extension("yaml.tmp");
        std::fs::write(&tmp_path, &yaml_str).map_err(|e| AppError::Config {
            msg: format!("failed to write tmp config {}: {e}", tmp_path.display()),
        })?;

        std::fs::rename(&tmp_path, &path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            AppError::Config {
                msg: format!(
                    "failed to rename {} -> {}: {e}",
                    tmp_path.display(),
                    path.display()
                ),
            }
        })?;

        tracing::debug!(path = %path.display(), "config saved");
        Ok(())
    }
}

fn platform_config_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var("APPDATA").ok().map(|p| {
            let base = PathBuf::from(p);
            base.join("mech-comm")
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        let base = std::env::var("XDG_CONFIG_HOME")
            .ok()
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var("HOME").unwrap_or_default();
                PathBuf::from(home).join(".config")
            });
        Some(base.join("mech-comm"))
    }
}

fn deep_merge(base: serde_json::Value, override_val: serde_json::Value) -> serde_json::Value {
    match (base, override_val) {
        (serde_json::Value::Object(mut base_map), serde_json::Value::Object(over_map)) => {
            for (key, over_v) in over_map {
                let merged = if let Some(base_v) = base_map.remove(&key) {
                    deep_merge(base_v, over_v)
                } else {
                    over_v
                };
                base_map.insert(key, merged);
            }
            serde_json::Value::Object(base_map)
        }
        (_, over) => over,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_application::dto::*;
    use tempfile::TempDir;

    fn repo_in(dir: &TempDir) -> YamlConfigRepository {
        let path = dir.path().join("config.yaml");
        YamlConfigRepository::new(Some(path))
    }

    #[test]
    fn missing_file_returns_defaults() {
        let dir = TempDir::new().unwrap();
        let repo = repo_in(&dir);
        let config = repo.load().unwrap();
        assert_eq!(config, AppConfig::default());
    }

    #[test]
    fn partial_yaml_overrides_only_specified_fields() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.yaml");
        let yaml = r#"
audio:
  sample_rate: 48000
"#;
        std::fs::write(&path, yaml).unwrap();

        let repo = YamlConfigRepository::new(Some(path));
        let config = repo.load().unwrap();

        assert_eq!(config.audio.sample_rate, 48000);
        assert_eq!(config.audio.channels, 1);
        assert_eq!(config.vad.threshold, 0.5);
        assert_eq!(config.keyboard.mode, KeyInputMode::ScanCodeWithExtended);
    }

    #[test]
    fn legacy_command_analyzer_version_field_is_ignored() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.yaml");
        let yaml = r#"
command_analyzer:
  version: v2
  min_confidence: 0.75
"#;
        std::fs::write(&path, yaml).unwrap();

        let repo = YamlConfigRepository::new(Some(path));
        let config = repo.load().unwrap();

        assert_eq!(config.command_analyzer.min_confidence, 0.75);
        assert_eq!(config.command_analyzer.max_ngram_length, 8);
    }

    #[test]
    fn invalid_yaml_returns_config_error() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.yaml");
        std::fs::write(&path, "audio: [broken\n  invalid").unwrap();

        let repo = YamlConfigRepository::new(Some(path));
        let err = repo.load().unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("invalid YAML"), "unexpected error: {msg}");
    }

    #[test]
    fn save_and_reload_roundtrip() {
        let dir = TempDir::new().unwrap();
        let repo = repo_in(&dir);
        let mut config = AppConfig::default();
        config.audio.sample_rate = 44100;
        config.keyboard.default_delay_ms = 100;

        repo.save(&config).unwrap();
        let loaded = repo.load().unwrap();

        assert_eq!(loaded.audio.sample_rate, 44100);
        assert_eq!(loaded.keyboard.default_delay_ms, 100);
        assert_eq!(loaded, config);
    }

    #[test]
    fn atomic_save_does_not_corrupt_on_failure() {
        let dir = TempDir::new().unwrap();
        let config_path = dir.path().join("config.yaml");
        let original_yaml = "audio:\n  sample_rate: 16000\n";
        std::fs::write(&config_path, original_yaml).unwrap();

        let repo = YamlConfigRepository::new(Some(config_path.clone()));
        let config = repo.load().unwrap();

        let parent_as_file = dir.path().join("blocked");
        std::fs::write(&parent_as_file, "not a directory").unwrap();

        let bad_path = parent_as_file.join("sub").join("config.yaml");
        let bad_repo = YamlConfigRepository::new(Some(bad_path));

        let result = bad_repo.save(&config);
        assert!(result.is_err(), "save should fail when parent is a file");

        let still_valid = repo.load().unwrap();
        assert_eq!(still_valid.audio.sample_rate, 16000);
    }

    #[test]
    fn deep_merge_merges_nested_objects() {
        let base = serde_json::json!({
            "audio": {"sample_rate": 16000, "channels": 1},
            "vad": {"threshold": 0.5}
        });
        let over = serde_json::json!({
            "audio": {"sample_rate": 48000}
        });
        let merged = deep_merge(base, over);
        assert_eq!(merged["audio"]["sample_rate"], 48000);
        assert_eq!(merged["audio"]["channels"], 1);
        assert_eq!(merged["vad"]["threshold"], 0.5);
    }

    #[test]
    fn deep_merge_override_replaces_non_object() {
        let base = serde_json::json!({"key": "old"});
        let over = serde_json::json!({"key": "new"});
        let merged = deep_merge(base, over);
        assert_eq!(merged["key"], "new");
    }
}
