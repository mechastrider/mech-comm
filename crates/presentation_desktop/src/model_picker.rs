//! Scan `./models` for Vosk/Sherpa STT folders and Silero-style VAD `.onnx` files.
//! Paths are shown/stored as relative to cwd when possible so config stays portable.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Default)]
pub struct ModelSuggestions {
    pub vosk_folders: Vec<String>,
    pub sherpa_folders: Vec<String>,
    pub vad_onnx: Vec<String>,
}

/// Background model-directory scan lifecycle (idle → running → done).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelScanStatus {
    Idle,
    Running,
    Done,
}

#[derive(Debug)]
enum ModelScanJobState {
    Idle,
    Running,
    Done(ModelSuggestions),
}

#[derive(Debug)]
pub struct ModelScanCache {
    last_scan_s: f64,
    suggestions: ModelSuggestions,
    job: Arc<Mutex<ModelScanJobState>>,
}

impl Default for ModelScanCache {
    fn default() -> Self {
        Self {
            last_scan_s: 0.0,
            suggestions: ModelSuggestions::default(),
            job: Arc::new(Mutex::new(ModelScanJobState::Idle)),
        }
    }
}

impl ModelScanCache {
    pub fn status(&self) -> ModelScanStatus {
        match self.job.lock() {
            Ok(g) => match &*g {
                ModelScanJobState::Idle => ModelScanStatus::Idle,
                ModelScanJobState::Running => ModelScanStatus::Running,
                ModelScanJobState::Done(_) => ModelScanStatus::Done,
            },
            Err(_) => ModelScanStatus::Idle,
        }
    }

    pub fn suggestions(&self) -> &ModelSuggestions {
        &self.suggestions
    }

    /// Poll worker completion and, when `active`, schedule scans at most every 2s.
    pub fn tick(&mut self, now_secs: f64, active: bool) {
        self.poll();
        if !active {
            return;
        }
        let due = self.last_scan_s == 0.0 || now_secs - self.last_scan_s >= 2.0;
        if !due {
            return;
        }
        let mut j = match self.job.lock() {
            Ok(x) => x,
            Err(_) => return,
        };
        if matches!(*j, ModelScanJobState::Running) {
            return;
        }
        *j = ModelScanJobState::Running;
        drop(j);

        self.last_scan_s = now_secs;
        let job = Arc::clone(&self.job);
        std::thread::spawn(move || {
            let suggestions = scan_model_suggestions();
            if let Ok(mut j) = job.lock() {
                *j = ModelScanJobState::Done(suggestions);
            }
        });
    }

    fn poll(&mut self) {
        let done = {
            let mut g = match self.job.lock() {
                Ok(x) => x,
                Err(_) => return,
            };
            match std::mem::replace(&mut *g, ModelScanJobState::Idle) {
                ModelScanJobState::Done(suggestions) => Some(suggestions),
                other => {
                    *g = other;
                    None
                }
            }
        };
        if let Some(suggestions) = done {
            self.suggestions = suggestions;
        }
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

pub fn normalize_path_str(s: &str) -> String {
    s.trim().replace('\\', "/")
}

pub fn path_strings_equal(a: &str, b: &str) -> bool {
    normalize_path_str(a) == normalize_path_str(b)
}

/// Vosk model folder: quick-pick from `candidates` plus manual `path` edit.
pub fn vosk_folder_row(ui: &mut egui::Ui, path: &mut String, candidates: &[String], id_salt: &str) {
    ui.label("Vosk STT — model folder:");
    let match_idx = candidates.iter().position(|c| path_strings_equal(c, path));
    let selected_label = match match_idx {
        Some(i) => candidates[i].clone(),
        None if path.trim().is_empty() => "(not set — pick or type below)".to_string(),
        None => format!("(custom) {}", path.trim()),
    };
    egui::ComboBox::from_id_salt(format!("{id_salt}_vosk_pick"))
        .selected_text(selected_label)
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (i, c) in candidates.iter().enumerate() {
                if ui
                    .selectable_label(match_idx == Some(i), c.as_str())
                    .clicked()
                {
                    *path = c.clone();
                }
            }
        });
    ui.add(
        egui::TextEdit::singleline(path)
            .hint_text("./models/vosk-… or absolute path")
            .desired_width(ui.available_width()),
    );
    ui.small("Absolute or relative to the app working directory.");
}

pub fn sherpa_folder_row(
    ui: &mut egui::Ui,
    path: &mut String,
    candidates: &[String],
    id_salt: &str,
) {
    ui.label("Sherpa STT — model folder:");
    let match_idx = candidates.iter().position(|c| path_strings_equal(c, path));
    let selected_label = match match_idx {
        Some(i) => candidates[i].clone(),
        None if path.trim().is_empty() => "(not set — pick or type below)".to_string(),
        None => format!("(custom) {}", path.trim()),
    };
    egui::ComboBox::from_id_salt(format!("{id_salt}_sherpa_pick"))
        .selected_text(selected_label)
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (i, c) in candidates.iter().enumerate() {
                if ui
                    .selectable_label(match_idx == Some(i), c.as_str())
                    .clicked()
                {
                    *path = c.clone();
                }
            }
        });
    ui.add(
        egui::TextEdit::singleline(path)
            .hint_text("./models/sherpa-… or absolute path")
            .desired_width(ui.available_width()),
    );
    ui.small("Folder with tokens.txt plus streaming encoder/decoder/joiner or SenseVoice model.");
}

/// Silero VAD ONNX: quick-pick from `candidates` plus manual path.
pub fn silero_onnx_row(
    ui: &mut egui::Ui,
    vad_path: &mut String,
    candidates: &[String],
    id_salt: &str,
) {
    ui.label("Silero VAD — ONNX file:");
    let match_idx = candidates
        .iter()
        .position(|c| path_strings_equal(c, vad_path));
    let selected_label = match match_idx {
        Some(i) => candidates[i].clone(),
        None if vad_path.trim().is_empty() => "(not set — pick or type below)".to_string(),
        None => format!("(custom) {}", vad_path.trim()),
    };
    egui::ComboBox::from_id_salt(format!("{id_salt}_vad_pick"))
        .selected_text(selected_label)
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (i, c) in candidates.iter().enumerate() {
                if ui
                    .selectable_label(match_idx == Some(i), c.as_str())
                    .clicked()
                {
                    *vad_path = c.clone();
                }
            }
        });
    ui.add(
        egui::TextEdit::singleline(vad_path)
            .hint_text("./models/silero_vad.onnx or absolute path")
            .desired_width(ui.available_width()),
    );
    ui.small("Only .onnx from ./models (one level deep) are listed; any path can be typed.");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inject_done(cache: &mut ModelScanCache, suggestions: ModelSuggestions) {
        let mut g = cache.job.lock().unwrap();
        *g = ModelScanJobState::Done(suggestions);
    }

    #[test]
    fn normalize_path_str_trims_and_slashes() {
        assert_eq!(normalize_path_str(r"  a\b  "), "a/b");
    }

    #[test]
    fn path_strings_equal_handles_backslash() {
        assert!(path_strings_equal("./x/y", r".\x/y"));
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

    #[test]
    fn poll_applies_done_suggestions_and_returns_idle() {
        let mut cache = ModelScanCache::default();
        let expected = ModelSuggestions {
            vosk_folders: vec!["./models/vosk".into()],
            ..ModelSuggestions::default()
        };
        inject_done(&mut cache, expected.clone());
        assert_eq!(cache.status(), ModelScanStatus::Done);

        cache.tick(1.0, false);

        assert_eq!(cache.status(), ModelScanStatus::Idle);
        assert_eq!(cache.suggestions().vosk_folders, expected.vosk_folders);
    }

    #[test]
    fn tick_starts_background_scan_when_active_and_due() {
        let mut cache = ModelScanCache::default();
        cache.tick(1.0, true);
        assert_eq!(cache.status(), ModelScanStatus::Running);
    }

    #[test]
    fn tick_skips_new_scan_while_running() {
        let mut cache = ModelScanCache::default();
        cache.tick(1.0, true);
        cache.tick(3.0, true);
        assert_eq!(cache.status(), ModelScanStatus::Running);
    }

    #[test]
    fn tick_does_not_schedule_when_inactive() {
        let mut cache = ModelScanCache::default();
        cache.tick(1.0, false);
        assert_eq!(cache.status(), ModelScanStatus::Idle);
    }

    #[test]
    fn tick_respects_two_second_interval() {
        let mut cache = ModelScanCache::default();
        cache.tick(1.0, true);
        inject_done(&mut cache, ModelSuggestions::default());
        cache.tick(2.0, true);
        assert_eq!(cache.status(), ModelScanStatus::Idle);
        cache.tick(2.5, true);
        assert_eq!(cache.status(), ModelScanStatus::Idle);
        cache.tick(3.0, true);
        assert_eq!(cache.status(), ModelScanStatus::Running);
    }
}
