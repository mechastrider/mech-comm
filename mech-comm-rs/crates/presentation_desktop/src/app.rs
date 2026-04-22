use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::App;
use egui::{
    CollapsingHeader, Color32, Frame, Key, Margin, Modal, Modifiers, RichText, ScrollArea, Stroke, Ui,
};
use mech_comm_application::dto::{ConfigSaveState, KeyInputMode, PipelineEvent, SttEngineKind};

use crate::app_view_state::{ApplyJobState, PipelineStatus, SharedViewState, StageStatus};
use crate::controller::UiController;
use crate::model_picker::{silero_onnx_row, vosk_folder_row, ModelScanCache};
use crate::retro_theme::{
    self, IndicatorLight, AMBER_DIM, BORDER, CONSOLE_BG, GREEN_BRIGHT, GREEN_OK, RED_ALERT,
    SURFACE, TEXT_DIM, YELLOW_BRIGHT,
};

pub struct MechCommApp {
    controller: Arc<UiController>,
    state: Arc<SharedViewState>,
    first_frame: bool,
    model_scan: ModelScanCache,
    app_started: Instant,
}

impl MechCommApp {
    pub fn new(controller: Arc<UiController>) -> Self {
        let state = controller.view_state().clone();
        Self {
            controller,
            state,
            first_frame: true,
            model_scan: ModelScanCache::default(),
            app_started: Instant::now(),
        }
    }
}

impl App for MechCommApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);

        if self.first_frame {
            self.first_frame = false;
            self.controller.refresh_devices();
            self.controller.refresh_presets();
            self.controller.sync_view_from_persisted_settings(now);
            self.controller.begin_first_run_if_needed();
        }

        self.controller.refresh_metrics();
        self.controller.tick_settings_persist(now);
        self.controller.poll_apply_job();

        egui::TopBottomPanel::top("top_panel")
            .frame(
                Frame::new()
                    .fill(SURFACE)
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        ui.add(egui::Label::new(retro_theme::title_text("Mech-Comm")));
                        top_panel_controls(ui, &self.controller, &self.state);
                    });
                    retro_theme::top_bar_accent_strip(ui);
                });
            });

        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                Frame::new()
                    .fill(SURFACE)
                    .inner_margin(Margin::symmetric(16, 6)),
            )
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    retro_theme::top_bar_accent_strip(ui);
                    bottom_status_bar(
                        ui,
                        &self.controller,
                        &self.state,
                        ctx,
                        self.app_started,
                    );
                });
            });

        egui::SidePanel::right("side_panel")
            .min_width(220.0)
            .default_width(280.0)
            .resizable(true)
            .frame(
                Frame::new()
                    .fill(SURFACE)
                    .inner_margin(Margin::same(8)),
            )
            .show(ctx, |ui| {
                side_panel_settings(ui, &self.controller, &self.state, now);
                side_panel_metrics(ui, &self.state);
            });

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(CONSOLE_BG)
                    .inner_margin(Margin::symmetric(12, 8)),
            )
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
    let is_idle = {
        let s = state.read().unwrap();
        s.status == PipelineStatus::Idle
    };

    let start_r = ui.add_enabled_ui(is_idle, |ui| {
        retro_theme::physical_button(ui, "▶ Start", Some(GREEN_OK))
    });
    if start_r.inner.clicked() {
        controller.on_start_clicked();
    }
    let stop_r = ui.add_enabled_ui(!is_idle, |ui| {
        retro_theme::physical_button(ui, "■ Stop", Some(RED_ALERT))
    });
    if stop_r.inner.clicked() {
        controller.on_stop_clicked();
    }

    let s = state.read().unwrap();

    let (pipe_label, pipe_light, pipe_tip) = match &s.status {
        PipelineStatus::Idle => (
            "Idle",
            IndicatorLight::Yellow,
            "Pipeline is stopped.",
        ),
        PipelineStatus::Running => (
            "Running",
            IndicatorLight::Green,
            "Pipeline is running.",
        ),
        PipelineStatus::Error(e) => ("Error", IndicatorLight::Red, e.as_str()),
    };
    retro_theme::cockpit_indicator(ui, pipe_label, pipe_light, pipe_tip);

    let voice_on = controller.voice_input_enabled().load(Ordering::Relaxed);
    let (mc_label, mc_light, mc_tip) = if voice_on {
        (
            "MC · On",
            IndicatorLight::Green,
            "Voice commands are sent to the game.",
        )
    } else {
        (
            "MC · Off",
            IndicatorLight::Yellow,
            "Voice commands are gated off (system command or toggle).",
        )
    };
    retro_theme::cockpit_indicator(ui, mc_label, mc_light, mc_tip);

    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        stage_cockpit_indicator(
            ui,
            "INP",
            &s.stages.input,
            "Command → keyboard / game input.\n\
            • Green: command recognized or keys sent.\n\
            • Yellow: no command handled yet.\n\
            • Red: keyboard / injection layer failed.",
        );
        stage_cockpit_indicator(
            ui,
            "STT",
            &s.stages.stt,
            "Speech-to-text (transcription).\n\
            • Green: recognition produced text.\n\
            • Yellow: no transcript yet (or after full pipeline reset).\n\
            • Red: STT engine failed.",
        );
        stage_cockpit_indicator(
            ui,
            "VAD",
            &s.stages.vad,
            "Voice activity detection (speech vs silence).\n\
            • Green: speech segment active.\n\
            • Yellow: silence or not speaking.\n\
            • Red: VAD engine failed.",
        );
        stage_cockpit_indicator(
            ui,
            "MIC",
            &s.stages.mic,
            "Microphone / audio capture.\n\
            • Green: capture started.\n\
            • Yellow: idle or pipeline stopped.\n\
            • Red: audio subsystem failed.",
        );
    });
}

fn stage_cockpit_indicator(ui: &mut Ui, label: &str, status: &StageStatus, summary: &'static str) {
    let light = match status {
        StageStatus::Ok => IndicatorLight::Green,
        StageStatus::Idle => IndicatorLight::Yellow,
        StageStatus::Error(_) => IndicatorLight::Red,
    };
    let hover = match status {
        StageStatus::Error(msg) => format!("{summary}\n\nError:\n{msg}"),
        _ => summary.to_string(),
    };
    retro_theme::cockpit_indicator(ui, label, light, hover.as_str());
}

fn format_uptime(elapsed: Duration) -> String {
    let secs = elapsed.as_secs();
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn bottom_status_bar(
    ui: &mut Ui,
    controller: &UiController,
    state: &SharedViewState,
    ctx: &egui::Context,
    app_started: Instant,
) {
    let s = state.read().unwrap();
    let avg = s.metrics.avg_latency_ms();
    let frame_ms = ctx.input(|i| i.stable_dt) * 1000.0;
    let (sample_hz, frame_cfg_ms) = match controller.settings().active_snapshot() {
        Ok(c) => (c.audio.sample_rate, c.audio.frame_ms),
        Err(_) => (0, 0),
    };

    let pipeline_active = matches!(s.status, PipelineStatus::Running);
    let pipeline_color = if pipeline_active {
        GREEN_BRIGHT
    } else {
        TEXT_DIM
    };
    let pipeline_word = if pipeline_active { "ACTIVE" } else { "IDLE" };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        status_bar_tag(ui, &format!("VER {}", env!("CARGO_PKG_VERSION")));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(
                RichText::new("Pipeline: ")
                    .color(TEXT_DIM)
                    .small()
                    .family(egui::FontFamily::Monospace),
            );
            ui.label(
                RichText::new(pipeline_word)
                    .color(pipeline_color)
                    .small()
                    .strong()
                    .family(egui::FontFamily::Monospace),
            );
        });
        ui.label(
            RichText::new(format!("Uptime: {}", format_uptime(app_started.elapsed())))
                .small()
                .color(TEXT_DIM)
                .monospace(),
        );
        let row_h = ui.spacing().interact_size.y;
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), row_h),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.label(
                    RichText::new(format!("Latency: {avg:.0} ms"))
                        .small()
                        .color(TEXT_DIM)
                        .monospace(),
                );
                ui.label(RichText::new("|").small().color(BORDER));
                ui.label(
                    RichText::new(format!("Frame: {frame_ms:.0} ms"))
                        .small()
                        .color(TEXT_DIM)
                        .monospace(),
                );
                ui.label(RichText::new("|").small().color(BORDER));
                ui.label(
                    RichText::new(format!("Sample: {sample_hz} Hz / {frame_cfg_ms} ms frame"))
                        .small()
                        .color(TEXT_DIM)
                        .monospace(),
                );
            },
        );
    });
}

fn status_bar_tag(ui: &mut Ui, text: &str) {
    Frame::new()
        .fill(retro_theme::SURFACE_RAISED)
        .stroke(Stroke::new(1.0, BORDER))
        .inner_margin(Margin::symmetric(8, 2))
        .corner_radius(egui::CornerRadius::from(2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .small()
                    .color(TEXT_DIM)
                    .family(egui::FontFamily::Monospace),
            );
        });
}

fn filter_toggle(ui: &mut Ui, on: &mut bool, label: &str) {
    let text_color = if *on {
        GREEN_BRIGHT
    } else {
        TEXT_DIM
    };
    let stroke_color = if *on { GREEN_OK } else { BORDER };
    Frame::new()
        .fill(retro_theme::SURFACE_RAISED)
        .stroke(Stroke::new(1.0, stroke_color))
        .inner_margin(Margin::symmetric(8, 2))
        .corner_radius(egui::CornerRadius::from(2))
        .show(ui, |ui| {
            let _ = ui.checkbox(
                on,
                RichText::new(label)
                    .small()
                    .color(text_color)
                    .family(egui::FontFamily::Monospace),
            );
        });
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
    ui.label(retro_theme::panel_heading("Settings"));
    ui.add_space(4.0);

    {
        let s = state.read().unwrap();
        let t = save_status_label(&s);
        if !t.is_empty() {
            ui.label(RichText::new(t).color(TEXT_DIM).small());
        }
    }
    let a = apply_status_label(controller);
    if !a.is_empty() {
        ui.label(RichText::new(a).color(YELLOW_BRIGHT).small());
    }

    if retro_theme::physical_button(ui, "⚙ Advanced…", None).clicked() {
        controller.open_advanced_settings();
    }

    ui.add_space(6.0);

    CollapsingHeader::new("Audio")
        .default_open(true)
        .show(ui, |ui| {
            let (devices, selected_device) = {
                let s = state.read().unwrap();
                (s.devices.clone(), s.selected_device)
            };

            ui.label("Device:");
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

    if let Ok(active) = controller.settings().active_snapshot() {
        CollapsingHeader::new("VAD")
            .default_open(true)
            .show(ui, |ui| {
                ui.label(format!("Threshold: {:.2}", active.vad.threshold));
                ui.label(format!("Pre-buffer: {} ms", active.vad.pre_buffer_ms));
                ui.label(format!("Min speech: {} ms", active.vad.min_speech_ms));
                ui.label(format!("Min silence: {} ms", active.vad.min_silence_ms));
            });

        CollapsingHeader::new("STT")
            .default_open(true)
            .show(ui, |ui| {
                let engine = match active.stt.engine {
                    SttEngineKind::Vosk => "vosk",
                };
                ui.label(format!("Engine: {engine}"));
                ui.label(format!("Language: {}", active.stt.language));
                if active.stt.model_path.is_empty() {
                    ui.label(RichText::new("Vosk folder: (not set)").color(YELLOW_BRIGHT));
                } else {
                    ui.label(format!("Vosk folder: {}", active.stt.model_path));
                }
            });

        CollapsingHeader::new("Keyboard")
            .default_open(true)
            .show(ui, |ui| {
                let mode = match active.keyboard.mode {
                    KeyInputMode::VK => "VK",
                    KeyInputMode::ScanCode => "ScanCode",
                    KeyInputMode::ScanCodeWithExtended => "ScanCode+Extended",
                };
                ui.label(format!("Mode: {mode}"));
                ui.label(format!("Delay: {} ms", active.keyboard.default_delay_ms));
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

    let modal_response = Modal::new(egui::Id::new("mech_comm_advanced_settings")).show(
        ctx,
        |ui| {
            ui.set_min_width(420.0);
            ui.heading("Advanced settings");
            ui.horizontal(|ui| {
                if retro_theme::physical_button(ui, "Close", None).clicked() {
                    controller.close_advanced_settings();
                }
            });
            ui.label("Risky parameters require Apply and stop the pipeline if it is running.");
            ui.separator();

            let mut draft = state.read().unwrap().settings_draft.clone();

            ui.heading("STT (Vosk)");
            vosk_folder_row(
                ui,
                &mut draft.stt.model_path,
                &models.vosk_folders,
                "adv_stt",
            );
            ui.horizontal(|ui| {
                ui.label("Language:");
                ui.add(egui::TextEdit::singleline(&mut draft.stt.language).desired_width(120.0));
            });

            ui.heading("VAD (Silero)");
            let mut vad_path = draft.vad.model_path.clone().unwrap_or_default();
            silero_onnx_row(ui, &mut vad_path, &models.vad_onnx, "adv_vad");
            draft.vad.model_path = if vad_path.trim().is_empty() {
                None
            } else {
                Some(vad_path)
            };
            ui.add(
                egui::Slider::new(&mut draft.vad.threshold, 0.0_f32..=1.0_f32).text("threshold"),
            );
            ui.add(egui::Slider::new(&mut draft.vad.pre_buffer_ms, 0..=2000).text("pre-buffer ms"));
            ui.add(egui::Slider::new(&mut draft.vad.min_speech_ms, 0..=2000).text("min speech ms"));
            ui.add(
                egui::Slider::new(&mut draft.vad.min_silence_ms, 0..=3000).text("min silence ms"),
            );

            ui.heading("Audio (risky)");
            ui.add(
                egui::Slider::new(&mut draft.audio.sample_rate, 8000..=48000).text("sample_rate"),
            );
            ui.add(egui::Slider::new(&mut draft.audio.channels, 1..=2).text("channels"));
            ui.add(egui::Slider::new(&mut draft.audio.frame_ms, 10..=100).text("frame_ms"));

            ui.heading("Keyboard");
            egui::ComboBox::from_id_salt("kbd_mode_adv")
                .selected_text(match draft.keyboard.mode {
                    KeyInputMode::VK => "VK",
                    KeyInputMode::ScanCode => "ScanCode",
                    KeyInputMode::ScanCodeWithExtended => "ScanCode+Extended",
                })
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(draft.keyboard.mode == KeyInputMode::VK, "VK")
                        .clicked()
                    {
                        draft.keyboard.mode = KeyInputMode::VK;
                    }
                    if ui
                        .selectable_label(draft.keyboard.mode == KeyInputMode::ScanCode, "ScanCode")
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
                egui::Slider::new(&mut draft.keyboard.default_delay_ms, 0..=500).text("delay ms"),
            );

            state.write().unwrap().settings_draft = draft.clone();

            ui.separator();
            ui.horizontal(|ui| {
                if retro_theme::physical_button(ui, "Apply", None).clicked() {
                    controller.on_apply_risky_clicked();
                }
                if retro_theme::physical_button(ui, "Cancel", None).clicked() {
                    controller.on_discard_risky_clicked();
                    controller.close_advanced_settings();
                }
            });

            if let Ok(true) = controller.settings().draft_risky_differs_from_active() {
                ui.label(RichText::new("Unsaved risky changes").color(YELLOW_BRIGHT));
            }
        },
    );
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
        ui.set_min_width(440.0);
        ui.heading("Welcome to Mech-Comm");
        ui.horizontal(|ui| {
            if retro_theme::physical_button(ui, "Close", None).clicked() {
                controller.dismiss_first_run(now_secs);
            }
        });
        ui.label("Quick setup: microphone, Vosk STT folder, and Silero VAD ONNX (paths can be typed).");
        ui.separator();

        let (devices, selected_device) = {
            let s = state.read().unwrap();
            (s.devices.clone(), s.selected_device)
        };

        ui.label("Microphone:");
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

        let mut draft = state.read().unwrap().settings_draft.clone();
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

        state.write().unwrap().settings_draft = draft.clone();
        controller.refresh_stt_model_status();
        let status = state.read().unwrap().stt_model_status;
        ui.label(format!("Model status: {status:?}"));

        ui.separator();
        ui.horizontal(|ui| {
            if retro_theme::physical_button(ui, "Finish", Some(GREEN_OK)).clicked() {
                let d = state.read().unwrap().settings_draft.clone();
                let _ = controller.settings().set_draft(d);
                controller.on_apply_risky_clicked();
                controller.finish_first_run(now_secs);
            }
            if retro_theme::physical_button(ui, "Skip for now", None).clicked() {
                controller.dismiss_first_run(now_secs);
            }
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
    ui.label(retro_theme::panel_heading("Metrics"));
    ui.add_space(4.0);
    let s = state.read().unwrap();
    let avg = s.metrics.avg_latency_ms();
    retro_theme::metric_gauge(
        ui,
        "Avg latency",
        (avg / 800.0).clamp(0.0, 1.0) as f32,
        &format!("{avg:.0} ms"),
        AMBER_DIM,
    );
    retro_theme::metric_gauge(
        ui,
        "Commands",
        (s.metrics.command_count as f32 / 25.0).clamp(0.0, 1.0),
        &format!("{}", s.metrics.command_count),
        AMBER_DIM,
    );
    retro_theme::metric_gauge(
        ui,
        "Errors",
        (s.metrics.error_count as f32 / 12.0).clamp(0.0, 1.0),
        &format!("{}", s.metrics.error_count),
        retro_theme::RED_ALERT,
    );
    retro_theme::metric_gauge(
        ui,
        "Dropped",
        (s.metrics.dropped_chunks as f32 / 40.0).clamp(0.0, 1.0),
        &format!("{}", s.metrics.dropped_chunks),
        AMBER_DIM,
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

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(retro_theme::panel_heading("Event Log"));
        filter_toggle(ui, &mut local.audio, "Audio");
        filter_toggle(ui, &mut local.speech, "Speech");
        filter_toggle(ui, &mut local.stt, "STT");
        filter_toggle(ui, &mut local.command, "Cmd");
        filter_toggle(ui, &mut local.error, "Err");
        let row_h = ui.spacing().interact_size.y;
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), row_h),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                if retro_theme::physical_button(ui, "Copy", None).clicked() {
                    do_copy = true;
                }
            },
        );
    });

    if local != filter {
        {
            let mut s = state.write().unwrap();
            s.event_filter = local.clone();
        }
        controller.persist_event_log_filter(&local, now_secs);
    }

    ui.add_space(6.0);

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
        // Fill width up to the side panel so the vertical scrollbar sits on the settings edge,
        // not hugging the longest log line.
        .auto_shrink([false, true])
        .max_width(space.x)
        .max_height(space.y)
        .show(ui, |ui| {
            for event in &s.events {
                if !s.event_filter.matches(event) {
                    continue;
                }
                let text = format_event(event);
                let color = event_log_color(event);
                ui.label(
                    RichText::new(&text)
                        .color(color)
                        .family(egui::FontFamily::Monospace),
                );
            }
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

fn event_log_color(event: &PipelineEvent) -> Color32 {
    match event {
        PipelineEvent::Error { .. } => Color32::from_rgb(255, 120, 120),
        PipelineEvent::CommandRecognized { .. } | PipelineEvent::CommandExecuted { .. } => {
            Color32::from_rgb(120, 255, 120)
        }
        PipelineEvent::PartialText { .. } => Color32::from_rgb(0x66, 0x66, 0x66),
        PipelineEvent::FinalText { .. } => retro_theme::AMBER,
        PipelineEvent::AudioStarted { .. }
        | PipelineEvent::AudioStopped
        | PipelineEvent::SpeechStart { .. }
        | PipelineEvent::SpeechEnd { .. } => Color32::from_rgb(0x99, 0x99, 0x99),
    }
}
