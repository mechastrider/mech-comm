//! Render smoke test for the wgpu/egui rasterization pipeline.
//!
//! This test renders a synthetic, self-contained egui scene (a heading, a
//! button, and a status label) and diff-compares it against a baseline image.
//! Its purpose is to validate that the wgpu/egui rasterization pipeline works
//! and to catch gross rendering breakage. It does NOT render the production
//! `presentation_desktop` UI, so a passing result does NOT imply the
//! application UI is unchanged.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use egui::{Color32, FontFamily, FontId, RichText, Vec2};
use egui_kittest::Harness;
use image::{Rgba, RgbaImage};
use serde::Serialize;

const SNAPSHOT_NAME: &str = "main_ui";
const SNAPSHOT_DIR: &str = "tests/snapshots";
const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const PIXELS_PER_POINT: f32 = 1.0;
/// wgpu/font rasterization differs slightly across OS and GPU stacks.
const MAX_DIFF_PERCENT: f32 = 0.2;

#[derive(Debug, Clone, Serialize)]
struct DiffResult {
    diff_percent: f32,
    diff_pixels: u32,
    width: u32,
    height: u32,
}

fn render_ui_to_image() -> RgbaImage {
    let mut harness = Harness::builder()
        .wgpu()
        .with_size(Vec2::new(WIDTH as f32, HEIGHT as f32))
        .with_pixels_per_point(PIXELS_PER_POINT)
        .with_os(egui::os::OperatingSystem::Nix)
        .with_theme(egui::Theme::Dark)
        .build_ui(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
                ui.add_space(20.0);

                ui.heading(
                    RichText::new("Snapshot Test UI")
                        .font(FontId::new(36.0, FontFamily::Monospace))
                        .color(Color32::from_rgb(220, 220, 220)),
                );
                ui.add_space(16.0);
                let _ = ui.add(
                    egui::Button::new(
                        RichText::new("Run")
                            .font(FontId::new(24.0, FontFamily::Monospace))
                            .color(Color32::from_rgb(20, 20, 20)),
                    )
                    .fill(Color32::from_rgb(120, 200, 160))
                    .min_size(egui::vec2(140.0, 48.0)),
                );
                ui.add_space(16.0);
                ui.label(
                    RichText::new("Status: READY")
                        .font(FontId::new(22.0, FontFamily::Monospace))
                        .color(Color32::from_rgb(180, 180, 200)),
                );
            });
        });

    harness.run_ok();
    harness
        .render()
        .expect("failed to render egui UI for snapshot")
}

fn compare_images(actual: &RgbaImage, expected: &RgbaImage) -> DiffResult {
    let width = actual.width().max(expected.width());
    let height = actual.height().max(expected.height());
    let total_pixels = width.saturating_mul(height).max(1);
    let mut diff_pixels = 0_u32;

    for y in 0..height {
        for x in 0..width {
            let actual_pixel = pixel_or_none(actual, x, y);
            let expected_pixel = pixel_or_none(expected, x, y);
            if actual_pixel != expected_pixel {
                diff_pixels = diff_pixels.saturating_add(1);
            }
        }
    }

    DiffResult {
        diff_percent: (diff_pixels as f32 / total_pixels as f32) * 100.0,
        diff_pixels,
        width,
        height,
    }
}

fn create_diff_image(actual: &RgbaImage, expected: &RgbaImage) -> RgbaImage {
    let width = actual.width().max(expected.width());
    let height = actual.height().max(expected.height());
    let mut image = RgbaImage::new(width, height);

    for y in 0..height {
        for x in 0..width {
            let actual_pixel = pixel_or_none(actual, x, y);
            let expected_pixel = pixel_or_none(expected, x, y);
            let diff = actual_pixel != expected_pixel;

            let out = if diff {
                Rgba([255, 0, 0, 255])
            } else {
                let src = expected_pixel.unwrap_or(Rgba([0, 0, 0, 255]));
                let dimmed = [
                    dim_channel(src[0]),
                    dim_channel(src[1]),
                    dim_channel(src[2]),
                    255,
                ];
                Rgba(dimmed)
            };

            image.put_pixel(x, y, out);
        }
    }

    image
}

fn dim_channel(value: u8) -> u8 {
    ((value as f32) * 0.25).round() as u8
}

fn pixel_or_none(image: &RgbaImage, x: u32, y: u32) -> Option<Rgba<u8>> {
    if x < image.width() && y < image.height() {
        Some(*image.get_pixel(x, y))
    } else {
        None
    }
}

fn snapshot_paths(test_name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(SNAPSHOT_DIR);
    let baseline = root.join(format!("{test_name}.png"));
    let diff_image = root.join(format!("{test_name}.diff.png"));
    let diff_json = root.join(format!("{test_name}.diff.json"));
    (baseline, diff_image, diff_json)
}

fn update_snapshots_enabled() -> bool {
    matches!(
        env::var("UPDATE_SNAPSHOTS"),
        Ok(value) if value.eq_ignore_ascii_case("true")
    )
}

#[test]
fn egui_wgpu_render_smoke_matches_baseline() {
    let actual = render_ui_to_image();
    let (baseline_path, diff_image_path, diff_json_path) = snapshot_paths(SNAPSHOT_NAME);

    if let Some(parent) = baseline_path.parent() {
        fs::create_dir_all(parent).expect("failed to create snapshot directory");
    }

    if update_snapshots_enabled() {
        actual
            .save(&baseline_path)
            .expect("failed to update baseline snapshot");
        return;
    }

    if !baseline_path.exists() {
        actual
            .save(&baseline_path)
            .expect("failed to write initial baseline snapshot");
        return;
    }

    let expected = image::open(&baseline_path)
        .expect("failed to read baseline snapshot")
        .to_rgba8();
    let diff = compare_images(&actual, &expected);

    if diff.diff_percent <= MAX_DIFF_PERCENT {
        return;
    }

    let diff_image = create_diff_image(&actual, &expected);
    diff_image
        .save(&diff_image_path)
        .expect("failed to write diff image");

    let report = serde_json::to_string_pretty(&diff).expect("failed to serialize diff report");
    fs::write(&diff_json_path, report).expect("failed to write diff report");

    panic!(
        "UI snapshot mismatch: {:.4}% ({} pixels), expected <= {:.4}%. See '{}' and '{}'",
        diff.diff_percent,
        diff.diff_pixels,
        MAX_DIFF_PERCENT,
        diff_image_path.display(),
        diff_json_path.display()
    );
}
