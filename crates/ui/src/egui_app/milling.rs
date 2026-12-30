//! Desktop milling presentation and its user preferences. Original fork design, using the CamCraft theme and machine model.

use camcraft_app::machine::{self, Kind};
use camcraft_app::schema::{ColorVision, ThemeRef};
use egui::{Color32, Ui};

use super::{colorvision, theme::Tokens};
use crate::state::State;

mod browser;
mod button;
pub(crate) use button::button_sized;
pub(super) mod outline;
mod presentation;
pub(super) use presentation::{caption, editor, measured};
pub(crate) use presentation::{compact, measure};
pub(crate) mod glyphs;
pub(super) mod ribbon;
mod strip;
pub(crate) mod view;
pub(super) use browser::{assignment, setup_line};
pub(crate) use strip::{MillTab, strip};

/// Opt in the desktop front end only. A stored choice, including Off, wins.
/// App library, headless and embedded clients keep their original defaults.
pub(crate) fn desktop_defaults(state: &mut State) {
    state
        .session_prefs
        .library
        .tabbed_milling
        .get_or_insert(true);
}

pub(crate) fn enabled(state: &State) -> bool {
    state.session_prefs.library.tabbed_milling == Some(true)
        && machine::kind_of(&state.world) == Kind::Mill
        && machine::active_work_kind(&state.world) == Kind::Mill
}

pub(super) const BROWSER: &str = "camcraft.milling.browser";

pub(super) fn in_browser(ui: &Ui) -> bool {
    ui.stack().iter().any(|s| s.tags().contains(BROWSER))
}

pub(crate) fn tool_number(number: u32) -> String {
    format!("T{number:02}")
}

const LAYOUT: &str = "Tabbed milling workspace";
const SLATE: &str = "Slate colors for milling in Dark theme";

pub(super) fn settings(ui: &mut Ui, state: &mut State) {
    let mut on = state.session_prefs.library.tabbed_milling == Some(true);
    if solidcraft_ui_kit::checkbox(ui, LAYOUT, &mut on)
        .on_hover_text("Show setup and operation tabs, cutter details and a milling ribbon. Clear to restore the standard layout.")
        .changed()
    {
        state.session_prefs.library.tabbed_milling = Some(on);
        state.persist_prefs();
    }
    ui.add_enabled_ui(on, |ui| {
        let mut slate = !state.session_prefs.library.classic_mill_colors;
        if solidcraft_ui_kit::checkbox(ui, SLATE, &mut slate)
            .on_hover_text("Use slate panels and blue selections for mills. Light and custom themes keep their own colors.")
            .changed()
        {
            state.session_prefs.library.classic_mill_colors = !slate;
            state.persist_prefs();
        }
    });
}

pub(super) fn reset(state: &mut State) {
    // The desktop sets an explicit default at startup. A host that never
    // opted in must keep its own editor when resetting Appearance.
    let prefs = &mut state.session_prefs.library;
    let value = prefs.tabbed_milling.map(|_| !state.browser_build);
    if prefs.tabbed_milling != value || prefs.classic_mill_colors {
        prefs.tabbed_milling = value;
        prefs.classic_mill_colors = false;
        state.persist_prefs();
    }
}

/// A variant of the built-in Dark theme only. Never rewrite a theme file
/// or a saved theme name when changing setup, layout or machine.
pub(crate) fn slate_active(state: &State, theme: &ThemeRef) -> bool {
    *theme == ThemeRef::Dark && !state.session_prefs.library.classic_mill_colors && enabled(state)
}

/// The kit uses separate surfaces on docked panels, menus and windows.
/// The regular theme install resets these on leaving the milling palette.
pub(crate) fn panel_colors(pal: &Tokens) {
    let mut tokens = super::theme::kit_palette(pal);
    tokens.dialog_body = pal.ink_alt;
    tokens.dialog_bg = pal.ink_alt;
    tokens.dialog_footer = pal.ink_alt;
    tokens.dialog_label = pal.text;
    tokens.dialog_border = pal.border;
    tokens.dialog_rule = pal.border;
    tokens.accent_soft = pal.selection_bg;
    tokens.card_fill = pal.ink_alt;
    tokens.toolbar = pal.ink_alt;
    tokens.app_bar = pal.well;
    tokens.app_bar_tab_active = pal.ink_alt;
    solidcraft_theme::set_custom(Some(solidcraft_theme::Custom { dark: true, tokens }));
}

/// Existing checks own the diagnostic colors. Where a remap would lose
/// contrast, keep the original palette rather than weaken the remap.
pub(crate) fn slate_or_original(original: Tokens, mode: ColorVision) -> Tokens {
    let slate = Tokens {
        ink: Color32::from_rgb(50, 59, 73),
        ink_alt: Color32::from_rgb(58, 67, 82),
        well: Color32::from_rgb(35, 41, 51),
        border: Color32::from_rgb(82, 94, 109),
        text: Color32::from_rgb(242, 245, 250),
        text_dim: Color32::from_rgb(193, 204, 218),
        viewport: Color32::from_rgb(46, 52, 64),
        field_bg: Color32::from_rgb(44, 52, 65),
        field_hover: Color32::from_rgb(65, 80, 101),
        field_active: Color32::from_rgb(37, 87, 119),
        accent: Color32::from_rgb(91, 181, 240),
        accent_hover: Color32::from_rgb(128, 209, 255),
        selection_bg: Color32::from_rgb(62, 100, 128),
        selection_stroke: Color32::from_rgb(113, 203, 255),
        ribbon_ink: Color32::from_rgb(211, 231, 249),
        tool_ground: Color32::from_rgb(37, 43, 53),
        ..original
    };
    if colorvision::gate(mode, &slate).is_none() {
        slate
    } else {
        original
    }
}
