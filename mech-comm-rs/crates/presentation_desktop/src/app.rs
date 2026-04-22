use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use eframe::App;
use egui::{
    CollapsingHeader, Color32, Frame, Key, Margin, Modal, Modifiers, RichText, ScrollArea, Ui,
};
use mech_comm_application::dto::{ConfigSaveState, KeyInputMode, PipelineEvent, SttEngineKind};

use crate::app_view_state::{ApplyJobState, PipelineStatus, SharedViewState, StageStatus};
use crate::controller::UiController;
use crate::model_picker::{silero_onnx_row, vosk_folder_row, ModelScanCache};

pub struct MechCommApp {
    controller: Arc<UiController>,
    state: Arc<SharedViewState>,
    first_frame: bool,
    model_scan: ModelScanCache,
}

impl MechCommApp {
    pub fn new(controller: Arc<UiController>) -> Self {
        let state = controller.view_state().clone();
        Self {
            controller,
            state,
            first_frame: true,
            model_scan: ModelScanCache::default(),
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

        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Mech-Comm");
                ui.separator();
                top_panel_controls(ui, &self.controller, &self.state);
            });
        });

        egui::SidePanel::right("side_panel")
            .min_width(200.0)
            .default_width(260.0)
            .resizable(true)
            .show(ctx, |ui| {
                side_panel_settings(ui, &self.controller, &self.state, now);
                side_panel_metrics(ui, &self.state);
            });

        egui::CentralPanel::default().show(ctx, |ui| {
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

    if ui
        .add_enabled(is_idle, egui::Button::new("Start"))
        .clicked()
    {
        controller.on_start_clicked();
    }
    if ui
        .add_enabled(!is_idle, egui::Button::new("Stop"))
        .clicked()
    {
        controller.on_stop_clicked();
    }

    ui.separator();

    let s = state.read().unwrap();
    let (status_caption, status_bg, status_fg, status_hover): (&str, Color32, Color32, String) =
        match &s.status {
            PipelineStatus::Idle => (
                "Idle",
                Color32::from_rgb(58, 58, 62),
                Color32::from_rgb(210, 210, 215),
                "Pipeline is stopped.".into(),
            ),
            PipelineStatus::Running => (
                "Running",
                Color32::from_rgb(28, 110, 58),
                Color32::WHITE,
                "Pipeline is running.".into(),
            ),
            PipelineStatus::Error(e) => (
                "Error",
                Color32::from_rgb(150, 36, 40),
                Color32::WHITE,
                e.clone(),
            ),
        };
    compact_badge(
        ui,
        status_caption,
        status_bg,
        status_fg,
        status_hover.as_str(),
    );

    ui.separator();

    let voice_on = controller.voice_input_enabled().load(Ordering::Relaxed);
    let (mech_caption, mech_bg, mech_fg, mech_hover) = if voice_on {
        (
            "MechComm · on",
            Color32::from_rgb(28, 110, 58),
            Color32::WHITE,
            "Voice commands are sent to the game.",
        )
    } else {
        (
            "MechComm · off",
            Color32::from_rgb(120, 90, 28),
            Color32::from_rgb(24, 22, 14),
            "Voice commands are gated off (system command or toggle).",
        )
    };
    compact_badge(ui, mech_caption, mech_bg, mech_fg, mech_hover);

    ui.separator();

    stage_indicator(
        ui,
        "mic",
        &s.stages.mic,
        "Microphone / audio capture.\n\
        • Green: capture started.\n\
        • Yellow: idle or pipeline stopped.\n\
        • Red: audio subsystem failed.",
    );
    stage_indicator(
        ui,
        "vad",
        &s.stages.vad,
        "Voice activity detection (speech vs silence).\n\
        • Green: speech segment active.\n\
        • Yellow: silence or not speaking.\n\
        • Red: VAD engine failed.",
    );
    stage_indicator(
        ui,
        "stt",
        &s.stages.stt,
        "Speech-to-text (transcription).\n\
        • Green: recognition produced text.\n\
        • Yellow: no transcript yet (or after full pipeline reset).\n\
        • Red: STT engine failed.",
    );
    stage_indicator(
        ui,
        "input",
        &s.stages.input,
        "Command → keyboard / game input.\n\
        • Green: command recognized or keys sent.\n\
        • Yellow: no command handled yet.\n\
        • Red: keyboard / injection layer failed.",
    );
}

fn compact_badge(ui: &mut Ui, caption: &str, bg: Color32, fg: Color32, hover: &str) {
    let inner = Frame::new()
        .fill(bg)
        .corner_radius(6.0)
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(caption).color(fg).strong());
        });
    if !hover.is_empty() {
        inner.response.on_hover_text(hover);
    }
}

fn stage_indicator(ui: &mut Ui, label: &str, status: &StageStatus, summary: &'static str) {
    let (bg, fg) = match status {
        StageStatus::Ok => (Color32::from_rgb(28, 110, 58), Color32::WHITE),
        StageStatus::Idle => (Color32::from_rgb(120, 90, 28), Color32::from_rgb(24, 22, 14)),
        StageStatus::Error(_) => (Color32::from_rgb(150, 36, 40), Color32::WHITE),
    };
    let hover = match status {
        StageStatus::Error(msg) => format!("{summary}\n\nError:\n{msg}"),
        _ => summary.to_string(),
    };
    compact_badge(ui, label, bg, fg, hover.as_str());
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
    ui.heading("Settings");
    ui.separator();

    {
        let s = state.read().unwrap();
        let t = save_status_label(&s);
        if !t.is_empty() {
            ui.label(RichText::new(t).color(Color32::LIGHT_GRAY));
        }
    }
    let a = apply_status_label(controller);
    if !a.is_empty() {
        ui.label(RichText::new(a).color(Color32::from_rgb(255, 200, 40)));
    }

    if ui.button("Advanced settings…").clicked() {
        controller.open_advanced_settings();
    }

    ui.separator();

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
                    ui.label(RichText::new("Vosk folder: (not set)").color(Color32::YELLOW));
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
                if ui.button("Close").clicked() {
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
                if ui.button("Apply").clicked() {
                    controller.on_apply_risky_clicked();
                }
                if ui.button("Cancel").clicked() {
                    controller.on_discard_risky_clicked();
                    controller.close_advanced_settings();
                }
            });

            if let Ok(true) = controller.settings().draft_risky_differs_from_active() {
                ui.label(RichText::new("Unsaved risky changes").color(Color32::YELLOW));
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
            if ui.button("Close").clicked() {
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
            if ui.button("Finish").clicked() {
                let d = state.read().unwrap().settings_draft.clone();
                let _ = controller.settings().set_draft(d);
                controller.on_apply_risky_clicked();
                controller.finish_first_run(now_secs);
            }
            if ui.button("Skip for now").clicked() {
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
    ui.separator();
    CollapsingHeader::new("Metrics")
        .default_open(true)
        .show(ui, |ui| {
            let s = state.read().unwrap();
            let avg = s.metrics.avg_latency_ms();
            ui.label(format!("Avg latency: {avg:.1} ms"));
            ui.label(format!("Commands: {}", s.metrics.command_count));
            ui.label(format!("Errors: {}", s.metrics.error_count));
            ui.label(format!("Dropped chunks: {}", s.metrics.dropped_chunks));
        });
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
        ui.heading("Event Log");
        ui.separator();
        ui.checkbox(&mut local.audio, "Audio");
        ui.checkbox(&mut local.speech, "Speech");
        ui.checkbox(&mut local.stt, "STT");
        ui.checkbox(&mut local.command, "Cmd");
        ui.checkbox(&mut local.error, "Err");
        if ui.button("Copy").clicked() {
            do_copy = true;
        }
    });

    if local != filter {
        {
            let mut s = state.write().unwrap();
            s.event_filter = local.clone();
        }
        controller.persist_event_log_filter(&local, now_secs);
    }

    ui.separator();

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
                match event_color(event) {
                    Some(color) => {
                        ui.label(RichText::new(&text).color(color));
                    }
                    None => {
                        ui.label(&text);
                    }
                }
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

fn event_color(event: &PipelineEvent) -> Option<Color32> {
    match event {
        PipelineEvent::Error { .. } => Some(Color32::from_rgb(255, 120, 120)),
        PipelineEvent::CommandRecognized { .. } | PipelineEvent::CommandExecuted { .. } => {
            Some(Color32::from_rgb(120, 255, 120))
        }
        PipelineEvent::PartialText { .. } => Some(Color32::GRAY),
        _ => None,
    }
}
