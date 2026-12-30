//! Original CamCraft milling miniatures, rendered at native pixel size by the kit.
//! The palette belongs only to these drawings. The application icon set stays installed.

use egui::{Color32, ColorImage, Id, Rect, TextureHandle, TextureOptions, Ui};
use solidcraft_ui_kit::icons::{IconData, IconSet, Look, render};

// The kit resolves dashed strokes to its guide ink. Select's green marquee
// carries an active accent so it stays distinct from the grey cutting guides.
const ROLES: &[&str] = &[
    "shadow",
    "outline",
    "metal",
    "bright",
    "pale",
    "blue",
    "cut",
    "paper",
    "ink",
    "deep",
    "guide",
    "axis-z",
    "green",
    "axis-y",
    "ruby",
    "axis-x",
    "cut-line",
    "delete",
    "paper-line",
    "bronze",
    "gold",
    "gold-light",
    "tool-tip",
    "marquee",
    "active-1",
    "plane",
    "stock-top",
    "stock-front",
    "stock-side",
    "stock-edge",
    "stylus",
    "stylus-light",
];

const HEX: &[&str] = &[
    "#a7acb4", "#263447", "#d9dbdc", "#f3f4f3", "#bde5ff", "#84c7f1", "#519ad0", "#e9eae9",
    "#435369", "#737f90", "#c6cbd2", "#77b9ec", "#79c491", "#9cde9e", "#ee8779", "#f09987",
    "#315f84", "#e36e64", "#687486", "#9c732b", "#f3be55", "#ffec9b", "#ffdf97", "#354f53",
    "#8cdac2", "#edc3aa", "#f3e4ad", "#e4bc65", "#ba9050", "#fff3cc", "#cd4d60", "#ffb9be",
];
const COLORS: &[[u8; 3]] = &[
    [167, 172, 180],
    [38, 52, 71],
    [217, 219, 220],
    [243, 244, 243],
    [189, 229, 255],
    [132, 199, 241],
    [81, 154, 208],
    [233, 234, 233],
    [67, 83, 105],
    [115, 127, 144],
    [198, 203, 210],
    [119, 185, 236],
    [121, 196, 145],
    [156, 222, 158],
    [238, 135, 121],
    [240, 153, 135],
    [49, 95, 132],
    [227, 110, 100],
    [104, 116, 134],
    [156, 115, 43],
    [243, 190, 85],
    [255, 236, 155],
    [255, 223, 151],
    [53, 79, 83],
    [140, 218, 194],
    [237, 195, 170],
    [243, 228, 173],
    [228, 188, 101],
    [186, 144, 80],
    [255, 243, 204],
    [205, 77, 96],
    [255, 185, 190],
];

macro_rules! masters {
    ($($name:literal),+ $(,)?) => {
        &[$(($name, "milling", include_str!(concat!("glyphs/", $name, ".svg")))),+]
    };
}

const ART: &[(&str, &str, &str)] = masters!(
    "setup",
    "ncprogram",
    "origin",
    "face",
    "pocket",
    "contour",
    "adaptive",
    "pocket3d",
    "parallel",
    "scallop",
    "steep",
    "horizontal",
    "flow",
    "drill",
    "bore",
    "thread",
    "chamfer",
    "rotary",
    "swarf",
    "trim",
    "mirror",
    "pattern",
    "duplicate",
    "delete",
    "simulate",
    "sheet",
    "post",
    "library",
    "templates",
    "machine",
    "manage",
    "measure",
    "select",
    "tool",
    "coolant",
    "axis",
    "geometry",
    "heights",
    "passes",
    "linking",
    "stock",
    "wcs",
    "fixture",
    "probe",
    "tap",
    "slot",
    "move",
    "rotate",
    "generate",
    "undo",
    "redo",
    "paste",
    "frame",
    "deviate",
);

static SET: IconSet = IconSet::new(IconData {
    role_names: ROLES,
    role_source_hex: HEX,
    palette: [COLORS, COLORS],
    masters: ART,
    ..IconData::EMPTY
});

#[cfg(test)]
thread_local! {
    static RASTERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn texture(ui: &Ui, name: &str, px: u32) -> Option<TextureHandle> {
    let key = Id::unique(("milling-glyph", name, px));
    if let Some(t) = ui.ctx().data(|d| d.get_temp::<TextureHandle>(key)) {
        return Some(t);
    }
    let look = Look {
        dark: true,
        accent: None,
        vision: Default::default(),
        palette: None,
    };
    let pixmap = render(SET.doc_for(name, px)?, look, px)?;
    #[cfg(test)]
    RASTERS.with(|n| n.set(n.get() + 1));
    let image = ColorImage::from_rgba_premultiplied([px as usize; 2], pixmap.data());
    let tex = ui
        .ctx()
        .load_texture(format!("mill-{name}-{px}"), image, TextureOptions::LINEAR);
    ui.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
    Some(tex)
}

/// Paint an original miniature, sharing each raster across the ribbon, tree and tabs.
pub(crate) fn paint(ui: &Ui, rect: Rect, name: &str) {
    paint_enabled(ui, rect, name, true);
}

/// Snap the textured quad to device pixels, including at fractional OS scale.
/// Dimming the ink leaves the hover background visible through the image.
pub(in crate::egui_app) fn paint_enabled(ui: &Ui, rect: Rect, name: &str, enabled: bool) {
    if !ui.is_rect_visible(rect) || !rect.is_positive() {
        return;
    }
    let name = match name {
        "2d" => "pocket",
        "3d" => "pocket3d",
        other => other,
    };
    let density = ui.ctx().pixels_per_point();
    let px = (rect.width().min(rect.height()) * density)
        .round()
        .clamp(1.0, 256.0) as u32;
    if let Some(t) = texture(ui, name, px) {
        let uv = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        let side = egui::Vec2::splat(px as f32 / density);
        let corner = rect.center() - side * 0.5;
        let snap = |v: f32| (v * density).round() / density;
        let rect = Rect::from_min_size(egui::pos2(snap(corner.x), snap(corner.y)), side);
        let tint = Color32::from_white_alpha(if enabled { 255 } else { 128 });
        ui.painter().image(t.id(), rect, uv, tint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_frames_share_a_texture_until_the_size_or_master_changes() {
        use crate::egui_app::test_harness::Harness;
        RASTERS.with(|n| n.set(0));
        let mut h = Harness::builder().build_ui_state(
            |ui: &mut Ui, key: &mut (&'static str, u32)| {
                assert!(texture(ui, key.0, key.1).is_some());
            },
            ("tool", 17),
        );
        h.run_steps(3);
        RASTERS.with(|n| assert_eq!(n.get(), 1));
        *h.state_mut() = ("tool", 32);
        h.run_steps(2);
        *h.state_mut() = ("probe", 32);
        h.run_steps(2);
        RASTERS.with(|n| assert_eq!(n.get(), 3));
    }

    #[test]
    fn every_master_renders_at_menu_and_ribbon_sizes() {
        assert_eq!(ROLES.len(), HEX.len());
        assert_eq!(ROLES.len(), COLORS.len());
        for &(name, _, svg) in ART {
            let parsed = SET.parse(svg);
            assert!(parsed.is_ok(), "{name}: {parsed:?}");
            for px in [17, 32] {
                let look = Look {
                    dark: true,
                    accent: None,
                    vision: Default::default(),
                    palette: None,
                };
                let pixmap = SET.doc_for(name, px).and_then(|doc| render(doc, look, px));
                assert!(
                    pixmap.is_some_and(|p| p.data().iter().any(|&c| c != 0)),
                    "{name} {px}"
                );
            }
        }
    }
}
