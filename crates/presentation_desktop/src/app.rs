use std::sync::Arc;
use std::time::Duration;

use eframe::App;
use egui::{Frame, Margin, Stroke};

use crate::app_view_state::{PipelineStatus, SharedViewState};
use crate::controller::UiController;
use crate::model_picker::ModelScanCache;
use crate::retro_theme;
use crate::ui::central_events::central_panel_events;
use crate::ui::chrome::window_resize_handles;
use crate::ui::modals::{advanced_settings_window, first_run_wizard_window};
use crate::ui::side_panel::{show_side_panel, SIDE_PANEL_COLLAPSED, SIDE_PANEL_EXPANDED};
use crate::ui::top_panel::{bottom_status_bar, top_panel_controls, window_title_bar};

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
                                top_panel_controls(ui, &self.controller, &self.state);
                            });
                    });
                retro_theme::paint_top_panel_edges(
                    &ui.painter_at(top_panel.response.rect),
                    top_panel.response.rect,
                );
            });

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
                            &self.state,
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
            &self.state,
            now,
            self.side_panel_width,
            collapsed,
        );

        egui::CentralPanel::default()
            .frame(Frame::new().fill(retro_theme::PANEL_BG))
            .show(ctx, |ui| {
                central_panel_events(ui, &self.controller, &self.state, now);
            });

        let scan_models = {
            let s = self.state.read().unwrap();
            s.advanced_settings_open || s.first_run_wizard_open
        };
        self.model_scan.tick(now, scan_models);
        let model_suggestions = self.model_scan.suggestions();

        advanced_settings_window(ctx, &self.controller, &self.state, model_suggestions);
        first_run_wizard_window(ctx, &self.controller, &self.state, now, model_suggestions);
        window_resize_handles(ctx);

        let repaint_ms = {
            let s = self.state.read().unwrap();
            if s.status == PipelineStatus::Idle {
                100
            } else {
                33
            }
        };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.controller.on_stop_clicked();
    }
}
