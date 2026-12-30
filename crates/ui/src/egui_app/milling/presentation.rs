//! Desktop milling editor chrome, scoped to the pane. Original fork layout over egui and the public kit token API.

use super::Tokens;
use crate::egui_app::{op_page, pages};
use crate::state::{State, UiTarget};
use egui::{FontId, Id, TextStyle, Ui, UiBuilder, UiStackInfo};

const EDITOR: &str = "camcraft.milling.editor";
const WANTED: &str = "camcraft.milling.height";

pub(in crate::egui_app) fn caption(state: &State) -> Option<String> {
    if !super::enabled(state) {
        return None;
    }
    let title = match state.pane_target() {
        UiTarget::Operation(name) => {
            if !op_page::mill_target(state, &name) {
                return None;
            }
            op_page::mill_title(state, &name)
        }
        UiTarget::SetupNode(ref name, _)
            if !name.is_empty()
                && Some(name.as_str()) != camcraft_app::setup::active(&state.world).as_deref() =>
        {
            return None;
        }
        UiTarget::Tool(name) => format!("TOOL : {name}").to_uppercase(),
        UiTarget::Model(name) => format!("MODEL : {name}").to_uppercase(),
        UiTarget::ModelGroup(_) => "MODEL GROUP".into(),
        _ => format!("SETUP : {}", pages::page_id::label(state)).to_uppercase(),
    };
    Some(title)
}

/// Popups and windows outside this stack retain their own control sizes.
pub(crate) fn compact(ui: &Ui) -> bool {
    ui.stack().iter().any(|s| s.tags().contains(EDITOR))
}

/// The page knows its natural (unclipped) height, including its stationary
/// controls. The floating host clamps that height to the current display.
pub(crate) fn measure(ui: &Ui, wanted_height: f32) {
    if !compact(ui) || !wanted_height.is_finite() {
        return;
    }
    let key = Id::unique(WANTED);
    let want = wanted_height.ceil().clamp(90.0, 5000.0);
    let changed = ui.ctx().data_mut(|d| {
        let old = d.get_temp::<f32>(key);
        let changed = old.is_none_or(|v| (v - want).abs() > 1.0);
        if changed {
            d.insert_temp(key, want);
        }
        changed
    });
    if changed {
        ui.ctx().request_repaint();
    }
}

pub(in crate::egui_app) fn measured(ui: &Ui) -> f32 {
    ui.ctx()
        .data(|d| d.get_temp::<f32>(Id::unique(WANTED)))
        .unwrap_or(603.0)
}

/// Native controls keep their own accessibility, focus rings and undo path.
pub(in crate::egui_app) fn editor<R>(
    ui: &mut Ui,
    pal: &Tokens,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let mut t = solidcraft_theme::Tokens::get();
    t.control_height = 26.0;
    t.control_radius = 1;
    t.font_label = 13.0;
    t.font_button = 12.5;
    t.font_body = 13.0;
    t.font_small = 12.0;
    t.font_section_tracking = 0.0;
    t.dialog_label = pal.text;
    t.field = pal.field_bg;
    t.control_fill = pal.field_bg;
    t.control_border = pal.field_bg;
    t.dialog_bg = pal.ink_alt;
    t.dialog_body = pal.ink_alt;
    t.dialog_footer = pal.ink_alt;
    t.card_fill = pal.ink_alt;
    t.dialog_rule = pal.border;
    let _tokens = solidcraft_theme::scoped_panel_tokens(t);
    let info = UiStackInfo::default().with_tag(EDITOR);
    ui.scope_builder(UiBuilder::new().ui_stack_info(info), |ui| {
        let spacing = ui.spacing_mut();
        spacing.item_spacing = egui::vec2(5.0, 4.0);
        spacing.interact_size.y = 26.0;
        spacing.button_padding = egui::vec2(7.0, 2.0);
        spacing.indent = 14.0;
        spacing.slider_width = 100.0;
        spacing.scroll = egui::style::ScrollStyle {
            bar_width: 7.0,
            foreground_color: true,
            ..egui::style::ScrollStyle::solid()
        };
        let style = ui.style_mut();
        for (key, size) in [
            (TextStyle::Body, 13.0),
            (TextStyle::Button, 12.5),
            (TextStyle::Small, 12.0),
        ] {
            style.text_styles.insert(key, FontId::proportional(size));
        }
        style.visuals.extreme_bg_color = pal.field_bg;
        style.visuals.panel_fill = pal.ink_alt;
        style.visuals.widgets.noninteractive.fg_stroke.color = pal.text;
        style.visuals.widgets.inactive.fg_stroke.color = pal.text;
        style.visuals.widgets.inactive.weak_bg_fill = pal.field_bg;
        style.visuals.widgets.inactive.bg_fill = pal.field_bg;
        style.visuals.widgets.hovered.bg_fill = pal.field_hover;
        style.visuals.widgets.hovered.weak_bg_fill = pal.field_hover;
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(1);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(1);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(1);
        add(ui)
    })
    .inner
}
