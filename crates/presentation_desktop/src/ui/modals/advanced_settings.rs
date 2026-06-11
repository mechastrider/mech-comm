use egui::{Frame, Margin, Modal, RichText, ScrollArea};

use mech_comm_application::dto::{KeyInputMode, SttEngineKind};

use crate::app_ui_command::AppUiCommand;
use crate::app_view_state::SharedViewState;
use crate::controller::UiController;
use crate::model_picker::{sherpa_folder_row, silero_onnx_row, vosk_folder_row, ModelSuggestions};
use crate::retro_theme;

use super::super::chrome::{modal_header, modal_section_heading, section_box};
use super::super::widgets::settings_rows::{
    sherpa_hotwords_mode_row, sherpa_mode_row, stt_engine_row,
};

pub(crate) fn advanced_settings_window(
    ctx: &egui::Context,
    controller: &UiController,
    state: &SharedViewState,
    models: &ModelSuggestions,
    open: bool,
) {
    if !open {
        return;
    }

    let modal_response = Modal::new(egui::Id::new("mech_comm_advanced_settings")).show(ctx, |ui| {
        ui.set_min_width(520.0);
        retro_theme::panel_frame()
            .show(ui, |ui| {
                let mut store_draft = true;

                Frame::new()
                    .fill(retro_theme::SURFACE)
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        modal_header(ui, "ADVANCED SETTINGS", "CLOSE", || {
                            store_draft = false;
                            controller.handle(AppUiCommand::CloseAdvancedSettings);
                        });
                        ui.label(
                            RichText::new(
                                "Risky parameters require Apply and stop the pipeline if it is running.",
                            )
                            .color(retro_theme::TEXT_DIM),
                        );
                    });

                retro_theme::top_bar_accent_strip(ui);

                Frame::new()
                    .fill(retro_theme::PANEL_BG)
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        let mut draft = {
                            let mut s = state.write().unwrap();
                            s.advanced_settings_draft.take().expect(
                                "advanced_settings_draft must exist while modal is open",
                            )
                        };

                        ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                            section_box(ui, |ui| {
                                modal_section_heading(ui, "STT");
                                stt_engine_row(ui, &mut draft.stt.engine, "adv_stt_engine");
                                match draft.stt.engine {
                                    SttEngineKind::Vosk => {
                                        vosk_folder_row(
                                            ui,
                                            &mut draft.stt.model_path,
                                            &models.vosk_folders,
                                            "adv_stt",
                                        );
                                    }
                                    SttEngineKind::Sherpa => {
                                        sherpa_mode_row(
                                            ui,
                                            &mut draft.stt.sherpa.mode,
                                            "adv_sherpa_mode",
                                        );
                                        sherpa_folder_row(
                                            ui,
                                            &mut draft.stt.sherpa.model_dir,
                                            &models.sherpa_folders,
                                            "adv_sherpa",
                                        );
                                    }
                                }
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Language").color(retro_theme::TEXT_DIM));
                                    match draft.stt.engine {
                                        SttEngineKind::Vosk => {
                                            ui.add(
                                                egui::TextEdit::singleline(&mut draft.stt.language)
                                                    .desired_width(140.0),
                                            );
                                        }
                                        SttEngineKind::Sherpa => {
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut draft.stt.sherpa.language,
                                                )
                                                .desired_width(140.0),
                                            );
                                        }
                                    }
                                });
                                if draft.stt.engine == SttEngineKind::Sherpa {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Threads")
                                                .color(retro_theme::TEXT_DIM),
                                        );
                                        ui.add(
                                            egui::DragValue::new(
                                                &mut draft.stt.sherpa.num_threads,
                                            )
                                            .range(1..=16),
                                        );
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Decoding")
                                                .color(retro_theme::TEXT_DIM),
                                        );
                                        ui.add(
                                            egui::TextEdit::singleline(
                                                &mut draft.stt.sherpa.decoding_method,
                                            )
                                            .desired_width(180.0),
                                        );
                                    });
                                    sherpa_hotwords_mode_row(
                                        ui,
                                        &mut draft.stt.sherpa.hotwords_mode,
                                        "adv_sherpa_hotwords_mode",
                                    );
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Hotwords score")
                                                .color(retro_theme::TEXT_DIM),
                                        );
                                        ui.add(
                                            egui::DragValue::new(
                                                &mut draft.stt.sherpa.hotwords_score,
                                            )
                                            .speed(0.05)
                                            .range(0.0..=20.0),
                                        );
                                    });
                                }
                            });

                            ui.add_space(8.0);
                            section_box(ui, |ui| {
                                modal_section_heading(ui, "VAD (SILERO)");
                                let mut vad_path = draft.vad.model_path.clone().unwrap_or_default();
                                silero_onnx_row(ui, &mut vad_path, &models.vad_onnx, "adv_vad");
                                draft.vad.model_path = if vad_path.trim().is_empty() {
                                    None
                                } else {
                                    Some(vad_path)
                                };
                                ui.add(
                                    egui::Slider::new(&mut draft.vad.threshold, 0.0_f32..=1.0_f32)
                                        .text("threshold"),
                                );
                                ui.add(
                                    egui::Slider::new(&mut draft.vad.pre_buffer_ms, 0..=2000)
                                        .text("pre-buffer ms"),
                                );
                                ui.add(
                                    egui::Slider::new(&mut draft.vad.min_speech_ms, 0..=2000)
                                        .text("min speech ms"),
                                );
                                ui.add(
                                    egui::Slider::new(&mut draft.vad.min_silence_ms, 0..=3000)
                                        .text("min silence ms"),
                                );
                            });

                            ui.add_space(8.0);
                            section_box(ui, |ui| {
                                modal_section_heading(ui, "AUDIO (RISKY)");
                                ui.add(
                                    egui::Slider::new(&mut draft.audio.sample_rate, 8000..=48000)
                                        .text("sample_rate"),
                                );
                                ui.add(egui::Slider::new(&mut draft.audio.channels, 1..=2).text("channels"));
                                ui.add(egui::Slider::new(&mut draft.audio.frame_ms, 10..=100).text("frame_ms"));
                            });

                            ui.add_space(8.0);
                            section_box(ui, |ui| {
                                modal_section_heading(ui, "KEYBOARD");
                                egui::ComboBox::from_id_salt("kbd_mode_adv")
                                    .selected_text(match draft.keyboard.mode {
                                        KeyInputMode::VK => "VK",
                                        KeyInputMode::ScanCode => "ScanCode",
                                        KeyInputMode::ScanCodeWithExtended => "ScanCode+Extended",
                                    })
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(
                                                draft.keyboard.mode == KeyInputMode::VK,
                                                "VK",
                                            )
                                            .clicked()
                                        {
                                            draft.keyboard.mode = KeyInputMode::VK;
                                        }
                                        if ui
                                            .selectable_label(
                                                draft.keyboard.mode == KeyInputMode::ScanCode,
                                                "ScanCode",
                                            )
                                            .clicked()
                                        {
                                            draft.keyboard.mode = KeyInputMode::ScanCode;
                                        }
                                        if ui
                                            .selectable_label(
                                                draft.keyboard.mode == KeyInputMode::ScanCodeWithExtended,
                                                "ScanCode+Extended",
                                            )
                                            .clicked()
                                        {
                                            draft.keyboard.mode = KeyInputMode::ScanCodeWithExtended;
                                        }
                                    });
                                ui.add(
                                    egui::Slider::new(&mut draft.keyboard.default_delay_ms, 0..=500)
                                        .text("delay ms"),
                                );
                            });
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if retro_theme::physical_button(
                                ui,
                                "APPLY",
                                Some(retro_theme::GREEN_OK),
                            )
                            .clicked()
                            {
                                controller.handle(AppUiCommand::ApplyRiskySettings {
                                    draft: draft.clone(),
                                });
                            }
                            if retro_theme::physical_button(
                                ui,
                                "CANCEL",
                                Some(retro_theme::RED_ALERT),
                            )
                            .clicked()
                            {
                                store_draft = false;
                                controller.handle(AppUiCommand::DiscardRiskySettings);
                                controller.handle(AppUiCommand::CloseAdvancedSettings);
                            }
                        });

                        if controller.draft_risky_differs_from_active(&draft) {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("Unsaved risky changes")
                                    .color(retro_theme::YELLOW_BRIGHT),
                            );
                        }

                        if store_draft {
                            state.write().unwrap().advanced_settings_draft = Some(draft);
                        }
                    });
            });
    });
    if modal_response.should_close() {
        controller.handle(AppUiCommand::CloseAdvancedSettings);
    }
}
