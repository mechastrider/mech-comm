//! Background scan of `./models` for STT/VAD picker suggestions.

use std::fs;
use std::path::{Path, PathBuf};

use crate::background_job::BackgroundJob;

#[derive(Debug, Clone, Default)]
pub struct ModelSuggestions {
    pub vosk_folders: Vec<String>,
    pub sherpa_folders: Vec<String>,
    pub vad_onnx: Vec<String>,
}

#[derive(Debug)]
pub struct ModelScanCache {
    /// Timestamp of the last scheduled scan (throttle anchor at job start, not completion).
    last_scan_s: f64,
    suggestions: ModelSuggestions,
    job: BackgroundJob<ModelSuggestions>,
}

impl Default for ModelScanCache {
    fn default() -> Self {
        Self {
            last_scan_s: 0.0,
            suggestions: ModelSuggestions::default(),
            job: BackgroundJob::new(),
        }
    }
}

impl ModelScanCache {
    /// Poll worker completion; when `active`, schedule scans at most every 2s.
    pub fn tick(
        &mut self,
        now_secs: f64,
        active: bool,
        ctx: Option<&egui::Context>,
    ) -> &ModelSuggestions {
        if let Some(suggestions) = self.job.poll_done() {
            self.suggestions = suggestions;
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        }
        if active {
            let due = self.last_scan_s == 0.0 || now_secs - self.last_scan_s >= 2.0;
            if due && self.job.try_spawn(scan_model_suggestions) {
                self.last_scan_s = now_secs;
            }
        }
        &self.suggestions
    }

    #[cfg(test)]
    pub(crate) fn job(&self) -> &BackgroundJob<ModelSuggestions> {
        &self.job
    }

    #[cfg(test)]
    pub(crate) fn last_scan_s_for_test(&self) -> f64 {
        self.last_scan_s
    }

    #[cfg(test)]
    pub(crate) fn set_last_scan_s_for_test(&mut self, t: f64) {
        self.last_scan_s = t;
    }
}

pub fn scan_model_suggestions() -> ModelSuggestions {
    let mut out = ModelSuggestions::default();
    let Some(models_root) = default_models_root() else {
        return out;
    };
    if !models_root.is_dir() {
        return out;
    }
    out.vosk_folders = discover_vosk_dirs(&models_root);
    out.sherpa_folders = discover_sherpa_dirs(&models_root);
    out.vad_onnx = discover_onnx_files(&models_root);
    out
}

fn default_models_root() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    Some(cwd.join("models"))
}

fn looks_like_vosk_model_dir(path: &Path) -> bool {
    path.join("am").is_dir() || path.join("conf").join("model.conf").is_file()
}

fn looks_like_sherpa_model_dir(path: &Path) -> bool {
    path.join("tokens.txt").is_file()
        && ((has_prefixed_onnx(path, "encoder")
            && has_prefixed_onnx(path, "decoder")
            && has_prefixed_onnx(path, "joiner"))
            || has_prefixed_onnx(path, "model"))
}

fn has_prefixed_onnx(path: &Path, prefix: &str) -> bool {
    let Ok(rd) = fs::read_dir(path) else {
        return false;
    };
    rd.flatten().any(|entry| {
        let p = entry.path();
        p.is_file()
            && p.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with(prefix))
            && p.extension()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case("onnx"))
    })
}

fn discover_vosk_dirs(models_root: &Path) -> Vec<String> {
    discover_model_dirs(models_root, looks_like_vosk_model_dir)
}

fn discover_sherpa_dirs(models_root: &Path) -> Vec<String> {
    discover_model_dirs(models_root, looks_like_sherpa_model_dir)
}

fn discover_model_dirs(models_root: &Path, looks_like: impl Fn(&Path) -> bool) -> Vec<String> {
    let mut dirs = Vec::new();
    if let Ok(rd) = fs::read_dir(models_root) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && looks_like(&p) {
                dirs.push(path_for_config(&p));
            }
        }
    }
    dirs.sort();
    dirs.dedup();
    dirs
}

fn discover_onnx_files(models_root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    collect_onnx_files_in_dir(models_root, &mut files);
    if let Ok(rd) = fs::read_dir(models_root) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                collect_onnx_files_in_dir(&p, &mut files);
            }
        }
    }
    files.sort();
    files.dedup();
    files
}

fn collect_onnx_files_in_dir(dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_file()
            && p.extension()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case("onnx"))
        {
            out.push(path_for_config(&p));
        }
    }
}

pub fn path_for_config(path: &Path) -> String {
    let fallback = path.to_string_lossy().replace('\\', "/");
    let Ok(cwd) = std::env::current_dir() else {
        return fallback;
    };
    if let Ok(rel) = path.strip_prefix(&cwd) {
        return relative_display(rel);
    }
    if let (Ok(can_path), Ok(can_cwd)) = (path.canonicalize(), cwd.canonicalize()) {
        if let Ok(rel) = can_path.strip_prefix(&can_cwd) {
            return relative_display(rel);
        }
    }
    fallback
}

fn relative_display(rel: &Path) -> String {
    let s = rel.to_string_lossy().replace('\\', "/");
    if s.starts_with("./") || s.starts_with("../") {
        s
    } else {
        format!("./{}", s.trim_start_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poll_applies_done_suggestions() {
        let mut cache = ModelScanCache::default();
        let expected = ModelSuggestions {
            vosk_folders: vec!["./models/vosk".into()],
            ..ModelSuggestions::default()
        };
        cache.job().inject_done_for_test(expected.clone());

        let got = cache.tick(1.0, false, None);

        assert_eq!(got.vosk_folders, expected.vosk_folders);
        assert!(!cache.job().is_running());
    }

    #[test]
    fn tick_starts_background_scan_when_active_and_due() {
        let mut cache = ModelScanCache::default();
        cache.tick(1.0, true, None);
        assert_eq!(cache.last_scan_s_for_test(), 1.0);
    }

    #[test]
    fn tick_skips_new_scan_while_running() {
        let mut cache = ModelScanCache::default();
        let (release_tx, release_rx) = std::sync::mpsc::sync_channel(0);
        assert!(cache.job().try_spawn(move || {
            let _ = release_rx.recv();
            ModelSuggestions::default()
        }));
        cache.set_last_scan_s_for_test(1.0);

        cache.tick(3.0, true, None);

        assert!(cache.job().is_running());
        assert_eq!(cache.last_scan_s_for_test(), 1.0);
        release_tx.send(()).unwrap();
    }

    #[test]
    fn tick_does_not_schedule_when_inactive() {
        let mut cache = ModelScanCache::default();
        cache.tick(1.0, false, None);
        assert_eq!(cache.last_scan_s_for_test(), 0.0);
    }

    #[test]
    fn tick_respects_two_second_interval() {
        let mut cache = ModelScanCache::default();
        cache.tick(1.0, true, None);
        assert_eq!(cache.last_scan_s_for_test(), 1.0);
        cache
            .job()
            .inject_done_for_test(ModelSuggestions::default());
        cache.tick(2.0, true, None);
        assert_eq!(cache.last_scan_s_for_test(), 1.0);
        cache.tick(2.5, true, None);
        assert_eq!(cache.last_scan_s_for_test(), 1.0);
        cache.tick(3.0, true, None);
        assert_eq!(cache.last_scan_s_for_test(), 3.0);
    }

    #[test]
    fn sherpa_dir_requires_tokens_and_model_files() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("sherpa");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("tokens.txt"), []).unwrap();
        fs::write(dir.join("encoder.onnx"), []).unwrap();
        fs::write(dir.join("decoder.onnx"), []).unwrap();
        fs::write(dir.join("joiner.onnx"), []).unwrap();

        assert!(looks_like_sherpa_model_dir(&dir));
    }
}
