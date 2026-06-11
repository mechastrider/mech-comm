use egui::Ui;
use mech_comm_domain::AudioDevice;

use super::settings_rows::combo_selected_text_fit;

/// Device picker with stable `push_id` per domain id. Returns a newly selected id when changed.
pub(crate) fn device_combo_box(
    ui: &mut Ui,
    id_salt: &str,
    devices: &[AudioDevice],
    selected_device_id: Option<&str>,
    combo_width: f32,
) -> Option<String> {
    let effective_selected = selected_device_id.or_else(|| devices.first().map(|d| d.id.as_str()));
    let selected_name = devices
        .iter()
        .find(|d| Some(d.id.as_str()) == effective_selected)
        .map(|d| d.name.as_str())
        .unwrap_or("No device");
    let selected_text = combo_selected_text_fit(ui, selected_name, combo_width - 26.0);
    let mut new_selection: Option<String> = None;

    egui::ComboBox::from_id_salt(id_salt)
        .width(combo_width)
        .selected_text(selected_text)
        .show_ui(ui, |ui| {
            for device in devices {
                let sel = effective_selected == Some(device.id.as_str());
                let response = ui
                    .push_id(device.id.as_str(), |ui| {
                        ui.selectable_label(sel, &device.name)
                    })
                    .inner
                    .on_hover_text(&device.name);
                if response.clicked() && effective_selected != Some(device.id.as_str()) {
                    new_selection = Some(device.id.clone());
                }
            }
        });

    new_selection
}
