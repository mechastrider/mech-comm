//! egui rows for picking Vosk/Sherpa model folders and Silero VAD ONNX paths.

pub use crate::model_scan::{ModelScanCache, ModelSuggestions};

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

    #[test]
    fn normalize_path_str_trims_and_slashes() {
        assert_eq!(normalize_path_str(r"  a\b  "), "a/b");
    }

    #[test]
    fn path_strings_equal_handles_backslash() {
        assert!(path_strings_equal("./x/y", r".\x/y"));
    }
}
