use std::sync::Arc;

use eframe::NativeOptions;

use mech_comm_presentation_desktop::app::MechCommApp;
use mech_comm_presentation_desktop::app_view_state::SharedViewState;

fn main() -> eframe::Result<()> {
    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 600.0])
            .with_min_inner_size([600.0, 400.0]),
        ..Default::default()
    };

    let state = Arc::new(SharedViewState::default());

    eframe::run_native(
        "Mech-Comm",
        options,
        Box::new(move |_cc| Ok(Box::new(MechCommApp::new(state)))),
    )
}
