use std::sync::Arc;
use std::time::Duration;

use eframe::App;
use egui::{Frame, Margin, Stroke};

use crate::app_ui_command::AppUiCommand;
use crate::app_view_state::{PipelineStatus, SharedViewState, UiFrameSnapshot};
use crate::controller::UiController;
use crate::model_scan::ModelScanCache;
use crate::retro_theme;
use crate::ui::central_events::central_panel_events;
use crate::ui::chrome::window_resize_handles;
use crate::ui::modals::{advanced_settings_window, first_run_wizard_window};
use crate::ui::side_panel::{show_side_panel, SIDE_PANEL_COLLAPSED, SIDE_PANEL_EXPANDED};
use crate::ui::top_panel::{bottom_status_bar, error_banner, top_panel_controls, window_title_bar};

pub struct MechCommApp {
    controller: Arc<UiController>,
    state: Arc<SharedViewState>,
    first_frame: bool,
    model_scan: ModelScanCache,
    session_started_secs: f64,
    side_panel_width: f32,
}

impl MechCommApp {
    pub fn new(controller: Arc<UiController>) -> Self {
        let state = controller.view_state().clone();
        let collapsed = controller
            .settings()
            .active_snapshot()
            .map(|c| c.ui.side_panel.collapsed)
            .unwrap_or(false);
        Self {
            controller,
            state,
            first_frame: true,
            model_scan: ModelScanCache::default(),
            session_started_secs: 0.0,
            side_panel_width: if collapsed {
                SIDE_PANEL_COLLAPSED
            } else {
                SIDE_PANEL_EXPANDED
            },
        }
    }
}

fn apply_event_filter_change(
    controller: &UiController,
    filter: crate::app_view_state::EventFilter,
    now: f64,
) {
    controller.handle(AppUiCommand::PersistEventLogFilter {
        filter,
        now_secs: now,
    });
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
            self.controller.handle(AppUiCommand::BeginFirstRunIfNeeded);
        }

        self.controller.refresh_metrics();
        self.controller.tick_settings_persist(now);
        self.controller.poll_apply_job();

        let frame = UiFrameSnapshot::capture(&self.state);

        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::new()
                    .fill(retro_theme::SURFACE)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::ZERO)
                    .outer_margin(Margin::ZERO),
            )
            .show(ctx, |ui| {
                ui.visuals_mut().panel_fill = retro_theme::SURFACE;
                let top_panel = retro_theme::panel_frame_no_stroke()
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        window_title_bar(ui, ctx);
                        ui.add_space(6.0);
                        egui::Frame::new()
                            .inner_margin(Margin {
                                left: 8,
                                right: 8,
                                top: 0,
                                bottom: 8,
                            })
                            .show(ui, |ui| {
                                top_panel_controls(ui, &self.controller, &frame);
                            });
                    });
                retro_theme::paint_top_panel_edges(
                    &ui.painter_at(top_panel.response.rect),
                    top_panel.response.rect,
                );
            });

        if let Some(ref err) = frame.last_error {
            egui::TopBottomPanel::bottom("error_banner")
                .frame(
                    egui::Frame::new()
                        .fill(retro_theme::SURFACE_RAISED)
                        .stroke(Stroke::new(
                            1.0,
                            retro_theme::RED_ALERT.linear_multiply(0.6),
                        ))
                        .inner_margin(Margin::symmetric(8, 4))
                        .outer_margin(Margin::ZERO),
                )
                .show(ctx, |ui| {
                    error_banner(ui, &self.controller, err);
                });
        }

        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(retro_theme::SURFACE)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::ZERO)
                    .outer_margin(Margin::ZERO),
            )
            .show(ctx, |ui| {
                ui.visuals_mut().panel_fill = retro_theme::SURFACE;
                let status_bar = retro_theme::panel_frame_no_stroke()
                    .inner_margin(Margin {
                        left: 8,
                        right: 8,
                        top: 4,
                        bottom: 4,
                    })
                    .show(ui, |ui| {
                        bottom_status_bar(
                            ui,
                            &self.controller,
                            &frame,
                            now - self.session_started_secs,
                        );
                    });
                retro_theme::paint_bottom_panel_edges(
                    &ui.painter_at(status_bar.response.rect),
                    status_bar.response.rect,
                );
            });

        let collapsed = self
            .controller
            .settings()
            .active_snapshot()
            .map(|c| c.ui.side_panel.collapsed)
            .unwrap_or(false);
        let target_width = if collapsed {
            SIDE_PANEL_COLLAPSED
        } else {
            SIDE_PANEL_EXPANDED
        };
        let t = ctx.input(|i| i.stable_dt).min(0.1) * 12.0;
        self.side_panel_width = egui::lerp(self.side_panel_width..=target_width, t.clamp(0.0, 1.0));
        if (self.side_panel_width - target_width).abs() > 0.5 {
            ctx.request_repaint();
        } else {
            self.side_panel_width = target_width;
        }

        show_side_panel(
            ctx,
            &self.controller,
            &frame,
            now,
            self.side_panel_width,
            collapsed,
        );

        let filter_change = egui::CentralPanel::default()
            .frame(Frame::new().fill(retro_theme::PANEL_BG))
            .show(ctx, |ui| central_panel_events(ui, &frame))
            .inner;

        let scan_models = frame.advanced_settings_open || frame.first_run_wizard_open;
        let repaint_ms = if frame.status == PipelineStatus::Idle {
            100
        } else {
            33
        };

        if let Some(filter) = filter_change {
            apply_event_filter_change(&self.controller, filter, now);
        }

        let model_suggestions = self.model_scan.tick(now, scan_models, Some(ctx));

        advanced_settings_window(
            ctx,
            &self.controller,
            &self.state,
            model_suggestions,
            frame.advanced_settings_open,
        );
        first_run_wizard_window(
            ctx,
            &self.controller,
            &self.state,
            now,
            model_suggestions,
            &frame.devices,
            frame.selected_device,
            frame.first_run_wizard_open,
        );
        window_resize_handles(ctx);

        ctx.request_repaint_after(Duration::from_millis(repaint_ms));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.controller.handle(AppUiCommand::StopListening);
    }
}
