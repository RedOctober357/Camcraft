//! Desktop milling presentation and its user preferences. Original fork design, using the CamCraft theme and machine model.

use camcraft_app::machine::{self, Kind};
use camcraft_app::schema::{ColorVision, ThemeRef};
use egui::Ui;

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

const SLATE_FILE: &str = include_str!("milling/slate.json");

/// Use the theme loader's normal palette, state and contrast validation.
/// A color-vision remap must still read correctly on the resulting panels.
pub(crate) fn slate_or_original(original: Tokens, mode: ColorVision) -> Tokens {
    static TABLE: std::sync::LazyLock<Option<Tokens>> = std::sync::LazyLock::new(|| {
        super::theme_files::parse_text(SLATE_FILE, "Milling Slate")
            .ok()
            .map(|theme| theme.tokens)
    });
    TABLE
        .filter(|tokens| colorvision::gate(mode, tokens).is_none())
        .unwrap_or(original)
}

#[test]
fn slate_uses_the_native_theme_schema() {
    let theme =
        super::theme_files::parse_text(SLATE_FILE, "Milling Slate").expect("readable theme");
    assert!(theme.notes.is_empty(), "{:?}", theme.notes);
    assert_ne!(theme.tokens, Tokens::DARK);
    assert_eq!(
        slate_or_original(Tokens::DARK, ColorVision::Off),
        theme.tokens
    );
}
