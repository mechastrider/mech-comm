pub fn native_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: viewport_builder(),
        ..Default::default()
    }
}

fn viewport_builder() -> egui::ViewportBuilder {
    let builder = egui::ViewportBuilder::default()
        .with_inner_size([900.0, 600.0])
        .with_decorations(false)
        .with_min_inner_size([600.0, 400.0]);

    match eframe::icon_data::from_png_bytes(include_bytes!(
        "../../../assets/icons/command-beacon.png"
    )) {
        Ok(icon) => builder.with_icon(icon),
        Err(error) => {
            tracing::warn!(%error, "failed to load application icon");
            builder
        }
    }
}
