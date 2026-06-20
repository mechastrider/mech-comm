use egui::{Frame, Key, Margin, Modal, Modifiers, RichText};

use mech_comm_application::dto::SttEngineKind;
use mech_comm_domain::AudioDevice;

use crate::app_ui_command::AppUiCommand;
use crate::app_view_state::SharedViewState;
use crate::controller::UiController;
use crate::model_picker::{sherpa_folder_row, silero_onnx_row, vosk_folder_row, ModelSuggestions};
use crate::retro_theme::{self, ButtonAccent};

use super::super::chrome::{modal_header, modal_section_heading, section_box};
use super::super::widgets::device_combo::device_combo_box;
use super::super::widgets::settings_rows::{settings_value_row, sherpa_mode_row, stt_engine_row};

pub(crate) struct FirstRunWizardParams<'a> {
    pub(crate) now_secs: f64,
    pub(crate) models: &'a ModelSuggestions,
    pub(crate) devices: &'a [AudioDevice],
    pub(crate) selected_device_id: Option<&'a str>,
    pub(crate) open: bool,
}

pub(crate) fn first_run_wizard_window(
    ctx: &egui::Context,
    controller: &UiController,
    state: &SharedViewState,
    params: FirstRunWizardParams<'_>,
) {
    if !params.open {
        return;
    }

    let modal_response = Modal::new(egui::Id::new("mech_comm_first_run")).show(ctx, |ui| {
        ui.set_min_width(520.0);
        retro_theme::panel_frame().show(ui, |ui| {
            let mut store_draft = true;

            Frame::new()
                .fill(retro_theme::SURFACE)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    modal_header(ui, "WELCOME TO MECH-COMM", "CLOSE", || {
                        store_draft = false;
                        controller.handle(AppUiCommand::CloseFirstRun {
                            now_secs: params.now_secs,
                        });
                    });
                    ui.label(
                        RichText::new("Quick setup: microphone, STT folder, and Silero VAD ONNX.")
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
                        s.first_run_draft
                            .take()
                            .expect("first_run_draft must exist while wizard is open")
                    };
                    let mut finish_clicked = false;
                    let mut skip_clicked = false;

                    section_box(ui, |ui| {
                        modal_section_heading(ui, "MICROPHONE");
                        let combo_width = (ui.available_width() - 6.0).max(80.0);
                        if let Some(device_id) = device_combo_box(
                            ui,
                            "first_run_mic",
                            params.devices,
                            params.selected_device_id,
                            combo_width,
                        ) {
                            controller.handle(AppUiCommand::DeviceChanged {
                                device_id,
                                now_secs: params.now_secs,
                            });
                        }
                    });

                    ui.add_space(8.0);
                    section_box(ui, |ui| {
                        modal_section_heading(ui, "MODEL PATHS");
                        stt_engine_row(ui, &mut draft.stt.engine, "first_stt_engine");
                        match draft.stt.engine {
                            SttEngineKind::Vosk => {
                                vosk_folder_row(
                                    ui,
                                    &mut draft.stt.model_path,
                                    &params.models.vosk_folders,
                                    "first_stt",
                                );
                            }
                            SttEngineKind::Sherpa => {
                                sherpa_mode_row(
                                    ui,
                                    &mut draft.stt.sherpa.mode,
                                    "first_sherpa_mode",
                                );
                                sherpa_folder_row(
                                    ui,
                                    &mut draft.stt.sherpa.model_dir,
                                    &params.models.sherpa_folders,
                                    "first_sherpa",
                                );
                            }
                        }
                        let mut vad_path = draft.vad.model_path.clone().unwrap_or_default();
                        silero_onnx_row(ui, &mut vad_path, &params.models.vad_onnx, "first_vad");
                        draft.vad.model_path = if vad_path.trim().is_empty() {
                            None
                        } else {
                            Some(vad_path)
                        };
                    });

                    let status = controller.refresh_stt_model_status_for(&draft.stt);
                    ui.add_space(8.0);
                    section_box(ui, |ui| {
                        modal_section_heading(ui, "STATUS");
                        settings_value_row(ui, "Model status", format!("{status:?}"));
                    });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if retro_theme::physical_button(ui, "FINISH", Some(ButtonAccent::Green))
                            .clicked()
                        {
                            finish_clicked = true;
                        }
                        if retro_theme::physical_button(ui, "SKIP", None).clicked() {
                            skip_clicked = true;
                        }
                    });

                    if finish_clicked {
                        store_draft = false;
                        controller.handle(AppUiCommand::CompleteFirstRun {
                            draft,
                            now_secs: params.now_secs,
                        });
                    } else if skip_clicked {
                        store_draft = false;
                        controller.handle(AppUiCommand::CloseFirstRun {
                            now_secs: params.now_secs,
                        });
                    } else if store_draft {
                        state.write().unwrap().first_run_draft = Some(draft);
                    }
                });
        });
    });
    if modal_response.is_top_modal
        && !modal_response.any_popup_open
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        controller.handle(AppUiCommand::CloseFirstRun {
            now_secs: params.now_secs,
        });
    }
}
