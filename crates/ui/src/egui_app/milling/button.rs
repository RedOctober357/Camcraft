//! Small outlined actions for the floating milling editor. Original egui
//! presentation over the existing form button and application palette.

use egui::{Color32, CornerRadius, Response, Stroke, TextStyle, Ui, vec2};

use crate::egui_app::{layout, theme};

/// Preserve the label, native focus and disabled behavior of a form button.
/// The requested size is a floor, so long labels can use the space they need.
pub(crate) fn button_sized(ui: &mut Ui, enabled: bool, label: &str, min_width: f32) -> Response {
    let pal = theme::current();
    let font = TextStyle::Button.resolve(ui.style());
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, pal.text);
    let width = min_width.max(text.size().x.ceil() + 20.0);
    ui.add_enabled_ui(enabled, |ui| {
        let height = 24.0;
        ui.spacing_mut().interact_size.y = height;
        ui.spacing_mut().button_padding = vec2(7.0, 1.0);
        let visuals = ui.visuals_mut();
        visuals.button_frame = true;
        let widgets = &mut visuals.widgets;
        widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        widgets.inactive.bg_stroke = Stroke::new(1.0, pal.text_dim.gamma_multiply(0.7));
        widgets.inactive.fg_stroke.color = pal.text;
        widgets.hovered.weak_bg_fill = pal.field_hover;
        widgets.hovered.bg_stroke = Stroke::new(1.0, pal.selection_stroke);
        for style in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
        ] {
            style.corner_radius = CornerRadius::same(2);
            style.expansion = 0.0;
        }
        layout::button_sized(ui, vec2(width, height), label)
    })
    .inner
}
