//! The milling library frame, shared item commands and the guarded footer.

use super::super::{item_actions, list, tool_card};
use super::controls::{button, hit, place, tab, take, text, wash};
use super::{Filter, Pane, Session, action_button};
use crate::egui_app::{icons, issues_card::tool_library_reasons, milling, theme, unread_file};
use crate::state::{ErrorScope, State, ToolRow, ToolSource};
use egui::{Align, Align2, FontId, Layout, Rect, RichText, Ui, Vec2, vec2};

pub(super) const TITLE: f32 = 30.0;

pub(super) fn title(ui: &mut Ui, room: Rect, title: &str, session: &mut Session) -> bool {
    let p = theme::current();
    let mut row = room;
    let bg = if p.ink_alt == egui::Color32::from_rgb(58, 67, 82) {
        egui::Color32::from_rgb(36, 31, 28)
    } else {
        p.well
    };
    ui.painter().rect_filled(
        room,
        egui::CornerRadius {
            nw: 5,
            ne: 5,
            ..Default::default()
        },
        bg,
    );
    let icon = Rect::from_center_size(take(&mut row, 30.0).center(), Vec2::splat(17.0));
    milling::glyphs::paint(ui, icon, "library");
    let mut buttons = row.with_min_x(row.right() - 120.0);
    text(
        ui,
        row.with_max_x(buttons.left()),
        RichText::new(title).color(p.text),
    );
    let mut control = |name: &str, symbol: &str| {
        let rect = take(&mut buttons, 40.0);
        let r = hit(
            ui,
            rect,
            ui.make_persistent_id(("title", name)),
            name,
            false,
        );
        wash(ui, &r, false);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            symbol,
            FontId::proportional(16.0),
            p.text,
        );
        r.on_hover_text(name).clicked()
    };
    if control(
        if session.folded { "Expand" } else { "Collapse" },
        if session.folded { "+" } else { "−" },
    ) {
        session.folded = !session.folded;
    }
    if control(
        if session.maximized {
            "Restore"
        } else {
            "Maximize"
        },
        "□",
    ) {
        session.maximized = !session.maximized;
        session.folded = false;
    }
    control("Close window", "×")
}

pub(super) fn switcher(ui: &mut Ui, rect: Rect, session: &mut Session) {
    let w = rect.width() / 3.0;
    let mut row = rect;
    for (pane, name) in [
        (Pane::Sources, "Libraries"),
        (Pane::Tools, "Tools"),
        (Pane::Details, "Details"),
    ] {
        if tab(ui, take(&mut row, w), name, pane == session.page) {
            session.page = pane;
        }
    }
}

pub(super) fn toolbar(ui: &mut Ui, state: &mut State, source: ToolSource) {
    icons::ensure_kit_icons();
    let room = ui.max_rect().shrink2(vec2(3.0, 3.0));
    let clear = room.with_min_x(room.right() - 92.0).shrink2(vec2(0.0, 2.0));
    if button(ui, clear, "Clear filters", "Clear filters", true, false).clicked() {
        state.tool_list.shelf.filter = Filter {
            unit: state.tool_list.shelf.filter.unit,
            ..Filter::default()
        };
        state.tool_search.clear();
        if let Some(v) = state.tool_library.as_mut() {
            v.shelf.of_mut(source).browse.show_all();
            v.shelf.fits = false;
        }
    }
    place(
        ui,
        "item-actions",
        room.with_max_x(clear.left() - 4.0),
        |ui| {
            let mut actions = |ui: &mut Ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    item_actions::draw(ui, state, source, false);
                    if source == ToolSource::Catalog {
                        ui.separator();
                        if action_button(ui, true, true, "Refresh")
                            .on_hover_text("Read the library files again")
                            .clicked()
                        {
                            state.reload_component_library();
                            state.reload_my_tools();
                        }
                    }
                });
            };
            if ui.available_width() < 200.0 {
                egui::ScrollArea::horizontal()
                    .id_salt("toolbar-scroll")
                    .show(ui, |ui| {
                        ui.set_min_width(200.0);
                        actions(ui);
                    });
            } else {
                actions(ui);
            }
        },
    );
}

pub(super) fn footer(
    ui: &mut Ui,
    state: &mut State,
    source: ToolSource,
    selected: Option<&ToolRow>,
    count: &str,
) -> bool {
    let room = ui.max_rect().shrink2(vec2(10.0, 7.0));
    let use_tool = state.tool_use().is_some();
    let close = if use_tool { "Cancel" } else { "Close" };
    let end = room.with_min_x(room.right() - 65.0);
    if button(ui, end, close, close, true, false).clicked() {
        return true;
    }
    let mut hint = room.with_max_x(end.left() - 12.0);
    let mut blocked = None;
    if source == ToolSource::Catalog || use_tool {
        let (name, why) = list::gate(state);
        let label = if use_tool { "Select" } else { list::ADD };
        let w = if use_tool { 68.0 } else { 127.0 };
        let primary = hint.with_min_x(hint.right() - w);
        hint.max.x = primary.left() - 10.0;
        if button(ui, primary, &name, label, why.is_none(), true)
            .on_hover_text(&name)
            .on_disabled_hover_text(why.as_deref().unwrap_or_default())
            .clicked()
            && why.is_none()
        {
            list::add(state);
        }
        blocked = why;
    }
    if hint.width() <= 1.0 {
        return false;
    }
    place(ui, "tool-status", hint, |ui| {
        if state.error_for(ErrorScope::Tool).is_some() {
            tool_library_reasons::refusal_word(ui, state);
        } else if let Some(note) = state
            .tool_library
            .as_ref()
            .and_then(|v| v.shelf.note.as_deref())
        {
            text(ui, hint, note);
        } else if let Some(why) = state
            .tool_list
            .mine
            .error
            .as_deref()
            .filter(|_| source == ToolSource::Catalog)
        {
            unread_file::line(ui, "My tools", state.tool_list.mine.file.as_deref(), why);
        } else {
            let mark = selected.and_then(|r| {
                if source == ToolSource::Catalog && r.name_taken() {
                    return Some(
                        "A different document tool has this name. Compare before choosing."
                            .to_owned(),
                    );
                }
                state
                    .tool_use_depth()
                    .filter(|d| *d > r.tool.flute_len + 1e-6)
                    .map(|d| tool_card::flute_line(r.tool.flute_len, d, state.units()))
            });
            let line = [Some(count), blocked.as_deref(), mark.as_deref()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("  ·  ");
            text(
                ui,
                hint,
                RichText::new(line).color(theme::current().text_dim),
            );
        }
    });
    false
}
