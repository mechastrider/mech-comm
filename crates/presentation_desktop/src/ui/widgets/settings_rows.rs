use egui::{Color32, FontFamily, RichText, Ui};

use mech_comm_application::dto::{SherpaHotwordsMode, SherpaMode, SttEngineKind};

use crate::retro_theme;

pub(crate) fn settings_value_row(ui: &mut Ui, label: &str, value: impl AsRef<str>) {
    settings_value_row_colored(ui, label, value, retro_theme::TEXT_PRIMARY);
}

pub(crate) fn settings_value_row_colored(
    ui: &mut Ui,
    label: &str,
    value: impl AsRef<str>,
    value_color: Color32,
) {
    const LABEL_WIDTH: f32 = 92.0;
    let value = value.as_ref();
    ui.horizontal(|ui| {
        ui.add_sized(
            egui::vec2(LABEL_WIDTH, 18.0),
            egui::Label::new(RichText::new(label).color(retro_theme::TEXT_DIM)),
        );
        let value_width = (ui.available_width() - 6.0).max(32.0);
        let response = ui.add_sized(
            egui::vec2(value_width, 18.0),
            egui::Label::new(
                RichText::new(value)
                    .color(value_color)
                    .family(FontFamily::Monospace),
            )
            .truncate(),
        );
        response.on_hover_text(value);
    });
}

pub(crate) fn stt_engine_row(ui: &mut Ui, engine: &mut SttEngineKind, id_salt: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Engine").color(retro_theme::TEXT_DIM));
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(match engine {
                SttEngineKind::Vosk => "vosk",
                SttEngineKind::Sherpa => "sherpa",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(engine, SttEngineKind::Vosk, "vosk");
                ui.selectable_value(engine, SttEngineKind::Sherpa, "sherpa");
            });
    });
}

pub(crate) fn sherpa_mode_row(ui: &mut Ui, mode: &mut SherpaMode, id_salt: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Mode").color(retro_theme::TEXT_DIM));
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(match mode {
                SherpaMode::StreamingTransducer => "streaming_transducer",
                SherpaMode::OfflineTransducer => "offline_transducer",
                SherpaMode::OfflineSenseVoice => "offline_sense_voice",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    mode,
                    SherpaMode::StreamingTransducer,
                    "streaming_transducer",
                );
                ui.selectable_value(mode, SherpaMode::OfflineTransducer, "offline_transducer");
                ui.selectable_value(mode, SherpaMode::OfflineSenseVoice, "offline_sense_voice");
            });
    });
}

pub(crate) fn sherpa_hotwords_mode_row(ui: &mut Ui, mode: &mut SherpaHotwordsMode, id_salt: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Hotwords").color(retro_theme::TEXT_DIM));
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(match mode {
                SherpaHotwordsMode::Phrases => "phrases",
                SherpaHotwordsMode::Words => "words",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(mode, SherpaHotwordsMode::Phrases, "phrases");
                ui.selectable_value(mode, SherpaHotwordsMode::Words, "words");
            });
    });
}

pub(crate) fn combo_selected_text_fit(ui: &Ui, text: &str, max_width: f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let font_id = egui::TextStyle::Button.resolve(ui.style());
    let color = ui.visuals().widgets.inactive.fg_stroke.color;
    let full = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font_id.clone(), color);
    if full.size().x <= max_width {
        return text.to_owned();
    }

    let chars: Vec<char> = text.chars().collect();
    for count in (0..chars.len()).rev() {
        let mut candidate: String = chars.iter().take(count).collect();
        candidate.push_str("...");
        let galley = ui
            .painter()
            .layout_no_wrap(candidate.clone(), font_id.clone(), color);
        if galley.size().x <= max_width {
            return candidate;
        }
    }
    "...".to_owned()
}
