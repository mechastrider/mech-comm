//! Retro cockpit theme: palette, widgets, and custom painting.

mod paint;
mod theme;
mod widgets;

pub use paint::{
    paint_bottom_panel_edges, paint_main_console_edges, paint_right_outer_edge,
    paint_top_panel_edges, scanline_overlay,
};
pub use theme::{
    init, panel_heading, retro_visuals, title_text, IndicatorLight, AMBER, AMBER_DIM, BEZEL_GRAY,
    BORDER, CONSOLE_BG, GREEN_BRIGHT, GREEN_OK, PANEL_BG, PHYSICAL_BTN_FILL, RED_ALERT, RED_BRIGHT,
    SURFACE, SURFACE_RAISED, TEXT_DIM, TEXT_PRIMARY, YELLOW_BRIGHT,
};
pub use widgets::{
    brand_lockup, channel_gate_toggle, cockpit_indicator, metric_gauge, panel_frame,
    panel_frame_no_stroke, physical_button, physical_button_sized, radio_signal_indicator,
    raised_frame, top_bar_accent_strip, voice_carrier_scope,
};
