use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use eframe::App;
use egui::{
    Align, CollapsingHeader, Color32, FontFamily, Frame, Key, Layout, Margin, Modal, Modifiers,
    RichText, ScrollArea, Sense, Stroke, Ui,
};
use mech_comm_application::dto::{ConfigSaveState, KeyInputMode, PipelineEvent, SttEngineKind};

use crate::app_view_state::{ApplyJobState, PipelineStatus, SharedViewState, StageStatus};
use crate::controller::UiController;
use crate::model_picker::{silero_onnx_row, vosk_folder_row, ModelScanCache};
use crate::retro_theme::{self, IndicatorLight};

pub struct MechCommApp {
    controller: Arc<UiController>,
    state: Arc<SharedViewState>,
    first_frame: bool,
    model_scan: ModelScanCache,
    session_started_secs: f64,
}

impl MechCommApp {
    pub fn new(controller: Arc<UiController>) -> Self {
        let state = controller.view_state().clone();
        Self {
            controller,
            state,
            first_frame: true,
            model_scan: ModelScanCache::default(),
            session_started_secs: 0.0,
        }
    }
}

impl App for MechCommApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);

        if self.first_frame {
            self.first_frame = false;
            self.session_started_secs = now;
            retro_theme::init(ctx);
            self.controller.refresh_devices();
            self.controller.refresh_presets();
            self.controller.sync_view_from_persisted_settings(now);
            self.controller.begin_first_run_if_needed();
        }

        self.controller.refresh_metrics();
        self.controller.tick_settings_persist(now);
        self.controller.poll_apply_job();

        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.visuals_mut().panel_fill = retro_theme::SURFACE;
            retro_theme::panel_frame()
                .inner_margin(Margin::symmetric(16, 8))
                .show(ui, |ui| {
                    top_panel_controls(ui, &self.controller, &self.state);
                    retro_theme::top_bar_accent_strip(ui);
                });
        });

        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.visuals_mut().panel_fill = retro_theme::SURFACE;
            retro_theme::panel_frame()
                .inner_margin(Margin::symmetric(16, 4))
                .show(ui, |ui| {
                    bottom_status_bar(
                        ui,
                        &self.controller,
                        &self.state,
                        now - self.session_started_secs,
                    );
                });
        });

        egui::SidePanel::right("side_panel")
            .min_width(320.0)
            .max_width(320.0)
            .default_width(320.0)
            .resizable(false)
            .frame(retro_theme::panel_frame().inner_margin(Margin::same(8)))
            .show(ctx, |ui| {
                side_panel_settings(ui, &self.controller, &self.state, now);
                side_panel_metrics(ui, &self.state);
            });

        egui::CentralPanel::default()
            .frame(Frame::new().fill(retro_theme::PANEL_BG))
            .show(ctx, |ui| {
                central_panel_events(ui, &self.controller, &self.state, now);
            });

        let scan_models = {
            let s = self.state.read().unwrap();
            s.advanced_settings_open || s.first_run_wizard_open
        };
        let model_suggestions = self.model_scan.suggestions(now, scan_models);

        advanced_settings_window(
            ctx,
            &self.controller,
            &self.state,
            model_suggestions,
        );
        first_run_wizard_window(
            ctx,
            &self.controller,
            &self.state,
            now,
            model_suggestions,
        );

        ctx.request_repaint_after(Duration::from_millis(100));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.controller.on_stop_clicked();
    }
}

fn top_panel_controls(ui: &mut Ui, controller: &UiController, state: &SharedViewState) {
    let (is_idle, pipeline_status, stages, voice_on) = {
        let s = state.read().unwrap();
        (
            s.status == PipelineStatus::Idle,
            s.status.clone(),
            s.stages.clone(),
            controller.voice_input_enabled().load(Ordering::Relaxed),
        )
    };

    let row_height = 36.0;
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), row_height),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            retro_theme::brand_lockup(ui, "MECH-COMM", "COMBAT VOICE LINK");

            if ui
                .add_enabled_ui(is_idle, |ui| {
                    retro_theme::physical_button(ui, "▶ START", Some(retro_theme::GREEN_OK))
                })
                .inner
                .clicked()
            {
                controller.on_start_clicked();
            }

            if ui
                .add_enabled_ui(!is_idle, |ui| {
                    retro_theme::physical_button(ui, "■ STOP", Some(retro_theme::RED_ALERT))
                })
                .inner
                .clicked()
            {
                controller.on_stop_clicked();
            }

            let (status_label, status_light, status_hover) = match &pipeline_status {
                PipelineStatus::Idle => (
                    "IDLE",
                    IndicatorLight::Yellow,
                    "Pipeline is stopped.".to_owned(),
                ),
                PipelineStatus::Running => (
                    "RUNNING",
                    IndicatorLight::Green,
                    "Pipeline is running.".to_owned(),
                ),
                PipelineStatus::Error(err) => ("ERROR", IndicatorLight::Red, err.clone()),
            };
            retro_theme::cockpit_indicator(ui, status_label, status_light, &status_hover);

            let mech_label = if voice_on {
                "COMMS OPEN"
            } else {
                "COMMS SILENT"
            };
            retro_theme::radio_signal_indicator(
                ui,
                mech_label,
                voice_on,
                "Combat voice channel state.",
            );

            let remaining_width = ui.available_width().max(0.0);
            ui.allocate_ui_with_layout(
                egui::vec2(remaining_width, row_height),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        stage_indicator(ui, "MIC", &stages.mic, "Microphone / audio capture.");
                        stage_indicator(ui, "VAD", &stages.vad, "Voice activity detection.");
                        stage_indicator(ui, "STT", &stages.stt, "Speech-to-text recognition.");
                        stage_indicator(
                            ui,
                            "INP",
                            &stages.input,
                            "Command to keyboard / game input.",
                        );
                    });
                },
            );
        },
    );
}

fn stage_indicator(ui: &mut Ui, label: &str, status: &StageStatus, summary: &'static str) {
    let light = stage_indicator_light(status);
    let hover = match status {
        StageStatus::Error(msg) => format!("{summary}\n\nError:\n{msg}"),
        StageStatus::Idle => format!("{summary}\n\nStatus: idle"),
        StageStatus::Ok => format!("{summary}\n\nStatus: active"),
    };
    retro_theme::cockpit_indicator(ui, label, light, &hover);
}

fn save_status_label(s: &crate::app_view_state::AppViewState) -> String {
    match &s.config_save_state {
        ConfigSaveState::Idle => String::new(),
        ConfigSaveState::Saving => "Config: saving…".into(),
        ConfigSaveState::Saved => "Config: saved".into(),
        ConfigSaveState::Failed(e) => format!("Config: save failed ({e})"),
    }
}

fn apply_status_label(controller: &UiController) -> String {
    match controller.apply_job().lock() {
        Ok(g) => match &*g {
            ApplyJobState::Idle => String::new(),
            ApplyJobState::Working => "Applying engine settings…".into(),
            ApplyJobState::Done(_) => String::new(),
        },
        Err(_) => String::new(),
    }
}

fn side_panel_settings(
    ui: &mut Ui,
    controller: &UiController,
    state: &SharedViewState,
    now_secs: f64,
) {
    ui.label(retro_theme::panel_heading("SETTINGS"));
    retro_theme::top_bar_accent_strip(ui);
    ui.add_space(4.0);

    {
        let s = state.read().unwrap();
        let t = save_status_label(&s);
        if !t.is_empty() {
            ui.label(RichText::new(t).color(retro_theme::TEXT_DIM));
        }
    }
    let a = apply_status_label(controller);
    if !a.is_empty() {
        ui.label(RichText::new(a).color(retro_theme::YELLOW_BRIGHT));
    }

    {
        let avail = ui.available_width();
        let btn_width = avail.max(72.0);
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(btn_width, 26.0),
            Sense::click(),
        );
        let inner_resp = ui.put(rect, |ui: &mut Ui| {
            ui.set_min_size(rect.size());
            retro_theme::physical_button(ui, "ADVANCED...", None)
        });
        if inner_resp.clicked() {
            controller.open_advanced_settings();
        }
    }

    ui.add_space(8.0);

    section_box(ui, |ui| {
        CollapsingHeader::new("Audio").default_open(true).show(ui, |ui| {
            let (devices, selected_device) = {
                let s = state.read().unwrap();
                (s.devices.clone(), s.selected_device)
            };

            ui.label(RichText::new("Device").color(retro_theme::TEXT_DIM));
            let mut local_sel = selected_device.unwrap_or(0);
            let combo = egui::ComboBox::from_id_salt("device_select")
                .selected_text(
                    devices
                        .get(local_sel)
                        .cloned()
                        .unwrap_or_else(|| "No device".into()),
                )
                .show_index(ui, &mut local_sel, devices.len().max(1), |i| {
                    devices.get(i).cloned().unwrap_or_default()
                });
            if combo.changed() && !devices.is_empty() {
                controller.on_device_changed(local_sel, now_secs);
            }
        });
    });

    section_box(ui, |ui| {
        CollapsingHeader::new("Presets")
            .default_open(true)
            .show(ui, |ui| {
                let (presets, selected_preset) = {
                    let s = state.read().unwrap();
                    (s.presets.clone(), s.selected_preset.clone())
                };

                let current_text = selected_preset.as_deref().unwrap_or("(none)");
                egui::ComboBox::from_id_salt("preset_select")
                    .selected_text(current_text)
                    .show_ui(ui, |ui| {
                        for name in &presets {
                            let sel = selected_preset.as_deref() == Some(name.as_str());
                            if ui.selectable_label(sel, name).clicked() {
                                controller.on_preset_changed(name, now_secs);
                            }
                        }
                    });
            });
    });

    if let Ok(active) = controller.settings().active_snapshot() {
        section_box(ui, |ui| {
            CollapsingHeader::new("VAD").default_open(true).show(ui, |ui| {
                settings_value_row(ui, "Threshold", format!("{:.2}", active.vad.threshold));
                settings_value_row(ui, "Pre-buffer", format!("{} ms", active.vad.pre_buffer_ms));
                settings_value_row(ui, "Min speech", format!("{} ms", active.vad.min_speech_ms));
                settings_value_row(ui, "Min silence", format!("{} ms", active.vad.min_silence_ms));
            });
        });

        section_box(ui, |ui| {
            CollapsingHeader::new("STT").default_open(true).show(ui, |ui| {
                let engine = match active.stt.engine {
                    SttEngineKind::Vosk => "vosk",
                };
                settings_value_row(ui, "Engine", engine);
                settings_value_row(ui, "Language", active.stt.language.as_str());
                if active.stt.model_path.is_empty() {
                    settings_value_row_colored(
                        ui,
                        "Vosk folder",
                        "(not set)",
                        retro_theme::YELLOW_BRIGHT,
                    );
                } else {
                    settings_value_row(ui, "Vosk folder", active.stt.model_path.as_str());
                }
            });
        });

        section_box(ui, |ui| {
            CollapsingHeader::new("Keyboard")
                .default_open(true)
                .show(ui, |ui| {
                    let mode = match active.keyboard.mode {
                        KeyInputMode::VK => "VK",
                        KeyInputMode::ScanCode => "ScanCode",
                        KeyInputMode::ScanCodeWithExtended => "ScanCode+Extended",
                    };
                    settings_value_row(ui, "Mode", mode);
                    settings_value_row(ui, "Delay", format!("{} ms", active.keyboard.default_delay_ms));
                });
        });
    }
}

fn advanced_settings_window(
    ctx: &egui::Context,
    controller: &UiController,
    state: &SharedViewState,
    models: &crate::model_picker::ModelSuggestions,
) {
    if !state.read().unwrap().advanced_settings_open {
        return;
    }

    let modal_response = Modal::new(egui::Id::new("mech_comm_advanced_settings")).show(ctx, |ui| {
        ui.set_min_width(520.0);
        retro_theme::panel_frame()
            .show(ui, |ui| {
                Frame::new()
                    .fill(retro_theme::SURFACE)
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        modal_header(ui, "ADVANCED SETTINGS", "CLOSE", || {
                            controller.close_advanced_settings();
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
                        let mut draft = state.read().unwrap().settings_draft.clone();

                        ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                            section_box(ui, |ui| {
                                modal_section_heading(ui, "STT (VOSK)");
                                vosk_folder_row(
                                    ui,
                                    &mut draft.stt.model_path,
                                    &models.vosk_folders,
                                    "adv_stt",
                                );
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Language").color(retro_theme::TEXT_DIM));
                                    ui.add(
                                        egui::TextEdit::singleline(&mut draft.stt.language)
                                            .desired_width(140.0),
                                    );
                                });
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

                        state.write().unwrap().settings_draft = draft.clone();

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if retro_theme::physical_button(
                                ui,
                                "APPLY",
                                Some(retro_theme::GREEN_OK),
                            )
                            .clicked()
                            {
                                controller.on_apply_risky_clicked();
                            }
                            if retro_theme::physical_button(
                                ui,
                                "CANCEL",
                                Some(retro_theme::RED_ALERT),
                            )
                            .clicked()
                            {
                                controller.on_discard_risky_clicked();
                                controller.close_advanced_settings();
                            }
                        });

                        if let Ok(true) = controller.settings().draft_risky_differs_from_active() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("Unsaved risky changes")
                                    .color(retro_theme::YELLOW_BRIGHT),
                            );
                        }
                    });
            });
    });
    if modal_response.should_close() {
        controller.close_advanced_settings();
    }
}

fn first_run_wizard_window(
    ctx: &egui::Context,
    controller: &UiController,
    state: &SharedViewState,
    now_secs: f64,
    models: &crate::model_picker::ModelSuggestions,
) {
    if !state.read().unwrap().first_run_wizard_open {
        return;
    }

    let modal_response = Modal::new(egui::Id::new("mech_comm_first_run")).show(ctx, |ui| {
        ui.set_min_width(520.0);
        retro_theme::panel_frame()
            .show(ui, |ui| {
                Frame::new()
                    .fill(retro_theme::SURFACE)
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        modal_header(ui, "WELCOME TO MECH-COMM", "CLOSE", || {
                            controller.dismiss_first_run(now_secs);
                        });
                        ui.label(
                            RichText::new(
                                "Quick setup: microphone, Vosk STT folder, and Silero VAD ONNX.",
                            )
                            .color(retro_theme::TEXT_DIM),
                        );
                    });

                retro_theme::top_bar_accent_strip(ui);

                Frame::new()
                    .fill(retro_theme::PANEL_BG)
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        let (devices, selected_device) = {
                            let s = state.read().unwrap();
                            (s.devices.clone(), s.selected_device)
                        };

                        let mut draft = state.read().unwrap().settings_draft.clone();

                        section_box(ui, |ui| {
                            modal_section_heading(ui, "MICROPHONE");
                            let mut local_sel = selected_device.unwrap_or(0);
                            let combo = egui::ComboBox::from_id_salt("first_run_mic")
                                .selected_text(
                                    devices
                                        .get(local_sel)
                                        .cloned()
                                        .unwrap_or_else(|| "No device".into()),
                                )
                                .show_index(ui, &mut local_sel, devices.len().max(1), |i| {
                                    devices.get(i).cloned().unwrap_or_default()
                                });
                            if combo.changed() && !devices.is_empty() {
                                controller.on_device_changed(local_sel, now_secs);
                            }
                        });

                        ui.add_space(8.0);
                        section_box(ui, |ui| {
                            modal_section_heading(ui, "MODEL PATHS");
                            vosk_folder_row(
                                ui,
                                &mut draft.stt.model_path,
                                &models.vosk_folders,
                                "first_stt",
                            );
                            let mut vad_path = draft.vad.model_path.clone().unwrap_or_default();
                            silero_onnx_row(ui, &mut vad_path, &models.vad_onnx, "first_vad");
                            draft.vad.model_path = if vad_path.trim().is_empty() {
                                None
                            } else {
                                Some(vad_path)
                            };
                        });

                        state.write().unwrap().settings_draft = draft.clone();
                        controller.refresh_stt_model_status();
                        let status = state.read().unwrap().stt_model_status;
                        ui.add_space(8.0);
                        section_box(ui, |ui| {
                            modal_section_heading(ui, "STATUS");
                            settings_value_row(ui, "Model status", format!("{status:?}"));
                        });

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if retro_theme::physical_button(
                                ui,
                                "FINISH",
                                Some(retro_theme::GREEN_OK),
                            )
                            .clicked()
                            {
                                let d = state.read().unwrap().settings_draft.clone();
                                let _ = controller.settings().set_draft(d);
                                controller.on_apply_risky_clicked();
                                controller.finish_first_run(now_secs);
                            }
                            if retro_theme::physical_button(ui, "SKIP", None).clicked() {
                                controller.dismiss_first_run(now_secs);
                            }
                        });
                    });
            });
    });
    // Block main window; do not dismiss on backdrop click (avoid accidental skip).
    if modal_response.is_top_modal
        && !modal_response.any_popup_open
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        controller.dismiss_first_run(now_secs);
    }
}

fn side_panel_metrics(ui: &mut Ui, state: &SharedViewState) {
    ui.add_space(8.0);
    ui.label(retro_theme::panel_heading("METRICS"));
    ui.add_space(4.0);

    let s = state.read().unwrap();
    let avg_latency = s.metrics.avg_latency_ms();
    retro_theme::metric_gauge(
        ui,
        "Avg latency",
        (avg_latency as f32 / 1000.0).clamp(0.0, 1.0),
        &format!("{avg_latency:.0} ms"),
        retro_theme::AMBER_DIM,
    );
    retro_theme::metric_gauge(
        ui,
        "Commands",
        (s.metrics.command_count as f32 / 25.0).clamp(0.0, 1.0),
        &s.metrics.command_count.to_string(),
        retro_theme::AMBER_DIM,
    );
    retro_theme::metric_gauge(
        ui,
        "Errors",
        (s.metrics.error_count as f32 / 10.0).clamp(0.0, 1.0),
        &s.metrics.error_count.to_string(),
        retro_theme::RED_ALERT,
    );
    retro_theme::metric_gauge(
        ui,
        "Dropped",
        (s.metrics.dropped_chunks as f32 / 10.0).clamp(0.0, 1.0),
        &s.metrics.dropped_chunks.to_string(),
        retro_theme::AMBER_DIM,
    );
}

fn central_panel_events(
    ui: &mut Ui,
    controller: &UiController,
    state: &SharedViewState,
    now_secs: f64,
) {
    let filter = state.read().unwrap().event_filter.clone();
    let mut local = filter.clone();
    let mut do_copy = false;
    let panel_size = ui.available_size();

    retro_theme::panel_frame()
        .show(ui, |ui| {
            ui.set_min_size(panel_size);
            Frame::new()
                .fill(retro_theme::SURFACE)
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(retro_theme::panel_heading("EVENT LOG"));
                        filter_toggle(ui, "Audio", &mut local.audio);
                        filter_toggle(ui, "Speech", &mut local.speech);
                        filter_toggle(ui, "STT", &mut local.stt);
                        filter_toggle(ui, "Cmd", &mut local.command);
                        filter_toggle(ui, "Err", &mut local.error);

                        let remaining = ui.available_width().max(0.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(remaining, 22.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                if retro_theme::physical_button(ui, "COPY", None).clicked() {
                                    do_copy = true;
                                }
                            },
                        );
                    });
                });

            retro_theme::top_bar_accent_strip(ui);

            let body_size = ui.available_size();
            Frame::new()
                .fill(retro_theme::CONSOLE_BG)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_min_size(body_size);
                    if local != filter {
                        {
                            let mut s = state.write().unwrap();
                            s.event_filter = local.clone();
                        }
                        controller.persist_event_log_filter(&local, now_secs);
                    }

                    if do_copy {
                        let s = state.read().unwrap();
                        let text: String = s
                            .events
                            .iter()
                            .filter(|e| s.event_filter.matches(e))
                            .map(format_event)
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.ctx().copy_text(text);
                    }

                    let s = state.read().unwrap();
                    let space = ui.available_size();
                    ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .auto_shrink([false, true])
                        .max_width(space.x)
                        .max_height(space.y)
                        .show(ui, |ui| {
                            for event in &s.events {
                                if !s.event_filter.matches(event) {
                                    continue;
                                }
                                let text = format_event(event);
                                let line = RichText::new(text)
                                    .family(FontFamily::Monospace)
                                    .size(12.0)
                                    .color(event_color(event).unwrap_or(retro_theme::TEXT_PRIMARY));
                                ui.label(line);
                            }
                        });
                });
    });
}

fn format_event(event: &PipelineEvent) -> String {
    match event {
        PipelineEvent::AudioStarted { device } => {
            format!("[AudioStarted] device={device}")
        }
        PipelineEvent::AudioStopped => "[AudioStopped]".into(),
        PipelineEvent::SpeechStart { at_ms } => {
            format!("[SpeechStart] at={at_ms}ms")
        }
        PipelineEvent::SpeechEnd { at_ms } => {
            format!("[SpeechEnd] at={at_ms}ms")
        }
        PipelineEvent::PartialText { text } => {
            format!("[Partial] {text}")
        }
        PipelineEvent::FinalText { text, latency_ms } => {
            format!("[Final] {text}  ({latency_ms}ms)")
        }
        PipelineEvent::CommandRecognized {
            schema_id,
            confidence,
        } => {
            format!("[Command] {schema_id} (conf={confidence:.2})")
        }
        PipelineEvent::CommandExecuted { schema_id, action } => {
            format!("[Executed] {schema_id} \u{2192} {action}")
        }
        PipelineEvent::Error { source, context } => {
            format!("[Error] {source}: {context}")
        }
    }
}

fn event_color(event: &PipelineEvent) -> Option<Color32> {
    match event {
        PipelineEvent::Error { .. } => Some(Color32::from_rgb(255, 120, 120)),
        PipelineEvent::CommandRecognized { .. } | PipelineEvent::CommandExecuted { .. } => {
            Some(retro_theme::GREEN_BRIGHT)
        }
        PipelineEvent::PartialText { .. } => Some(retro_theme::TEXT_DIM),
        PipelineEvent::FinalText { .. } => Some(retro_theme::AMBER),
        PipelineEvent::AudioStarted { .. }
        | PipelineEvent::AudioStopped
        | PipelineEvent::SpeechStart { .. }
        | PipelineEvent::SpeechEnd { .. } => Some(Color32::from_rgb(0x99, 0x99, 0x99)),
    }
}

fn filter_toggle(ui: &mut Ui, label: &str, value: &mut bool) {
    let fill = if *value {
        retro_theme::SURFACE
    } else {
        retro_theme::SURFACE_RAISED
    };
    let stroke = if *value {
        retro_theme::GREEN_OK
    } else {
        retro_theme::BORDER
    };
    let text = if *value {
        retro_theme::GREEN_BRIGHT
    } else {
        retro_theme::TEXT_DIM
    };
    if ui
        .add(
            egui::Button::new(
                RichText::new(label)
                    .small()
                    .color(text)
                    .family(FontFamily::Monospace),
            )
            .fill(fill)
            .stroke(Stroke::new(1.0, stroke)),
        )
        .clicked()
    {
        *value = !*value;
    }
}

fn settings_value_row(ui: &mut Ui, label: &str, value: impl AsRef<str>) {
    settings_value_row_colored(ui, label, value, retro_theme::TEXT_PRIMARY);
}

fn settings_value_row_colored(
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

fn stage_indicator_light(status: &StageStatus) -> IndicatorLight {
    match status {
        StageStatus::Ok => IndicatorLight::Green,
        StageStatus::Idle => IndicatorLight::Yellow,
        StageStatus::Error(_) => IndicatorLight::Red,
    }
}

fn bottom_status_bar(
    ui: &mut Ui,
    controller: &UiController,
    state: &SharedViewState,
    uptime_secs: f64,
) {
    let state_guard = state.read().unwrap();
    let status = state_guard.status.clone();
    let avg_latency = state_guard.metrics.avg_latency_ms();
    let active = controller.settings().active_snapshot().ok();
    let (sample_rate, frame_ms) = match active {
        Some(cfg) => (cfg.audio.sample_rate, cfg.audio.frame_ms),
        None => (16_000, 30),
    };

    ui.horizontal(|ui| {
        status_tag(ui, &format!("VER {}", env!("CARGO_PKG_VERSION")));
        ui.label(
            RichText::new(format!("Pipeline: {}", pipeline_caption(&status)))
                .color(match &status {
                    PipelineStatus::Running => retro_theme::GREEN_BRIGHT,
                    PipelineStatus::Error(_) => retro_theme::RED_BRIGHT,
                    PipelineStatus::Idle => retro_theme::TEXT_DIM,
                })
                .family(FontFamily::Monospace),
        );
        ui.label(
            RichText::new(format!("Uptime: {}", format_uptime(uptime_secs)))
                .color(retro_theme::TEXT_DIM)
                .family(FontFamily::Monospace),
        );

        let remaining = ui.available_width().max(0.0);
        ui.allocate_ui_with_layout(
            egui::vec2(remaining, 18.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(format!("Latency: {:.0} ms", avg_latency))
                        .color(retro_theme::TEXT_DIM)
                        .family(FontFamily::Monospace),
                );
                ui.label(RichText::new("|").color(retro_theme::TEXT_DIM));
                ui.label(
                    RichText::new(format!("Frame: {frame_ms} ms"))
                        .color(retro_theme::TEXT_DIM)
                        .family(FontFamily::Monospace),
                );
                ui.label(RichText::new("|").color(retro_theme::TEXT_DIM));
                ui.label(
                    RichText::new(format!("Sample: {sample_rate} Hz"))
                        .color(retro_theme::TEXT_DIM)
                        .family(FontFamily::Monospace),
                );
            },
        );
    });
}

fn modal_header(ui: &mut Ui, title: &str, action_label: &str, mut action: impl FnMut()) {
    ui.horizontal(|ui| {
        ui.label(retro_theme::title_text(title));
        let remaining_width = ui.available_width().max(0.0);
        ui.allocate_ui_with_layout(
            egui::vec2(remaining_width, 24.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                if retro_theme::physical_button(ui, action_label, None).clicked() {
                    action();
                }
            },
        );
    });
}

fn modal_section_heading(ui: &mut Ui, title: &str) {
    ui.label(retro_theme::panel_heading(title));
    retro_theme::top_bar_accent_strip(ui);
    ui.add_space(2.0);
}

fn section_box(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    retro_theme::raised_frame().show(ui, |ui| add_contents(ui));
}

fn status_tag(ui: &mut Ui, text: &str) {
    Frame::new()
        .fill(retro_theme::SURFACE_RAISED)
        .stroke(Stroke::new(1.0, retro_theme::BORDER))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .color(retro_theme::TEXT_DIM)
                    .family(FontFamily::Monospace),
            );
        });
}

fn pipeline_caption(status: &PipelineStatus) -> &'static str {
    match status {
        PipelineStatus::Idle => "IDLE",
        PipelineStatus::Running => "ACTIVE",
        PipelineStatus::Error(_) => "FAULT",
    }
}

fn format_uptime(secs: f64) -> String {
    let secs = secs.max(0.0) as u64;
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}
