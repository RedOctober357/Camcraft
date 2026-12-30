//! Toolbar adapters for the existing, guarded item actions. Only the
//! button face changes. Both the menus and their commands are shared.

use super::super::item_actions::{DUPLICATE, EDIT, IMPORT, MORE, NEW, OPEN};
use super::controls::{hit, wash};
use crate::egui_app::{layout, theme};
use egui::{Popup, Rect, Response, StrokeKind, Ui, Vec2, vec2};

pub(in crate::egui_app::tool_library_dialog) fn action_menu(
    ui: &mut Ui,
    compact: bool,
    id: &str,
    words: &str,
    rows: impl FnOnce(&mut Ui),
) -> Response {
    if !compact {
        return layout::kit_menu(ui, id, words, 0.0, rows);
    }
    let r = action_button(ui, true, true, words);
    Popup::menu(&r).show(rows);
    r
}

pub(in crate::egui_app::tool_library_dialog) fn action_button(
    ui: &mut Ui,
    compact: bool,
    enabled: bool,
    name: &str,
) -> Response {
    if !compact {
        return layout::button_enabled(ui, enabled, name);
    }
    let (_, rect) = ui.allocate_space(vec2(28.0, 26.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if !enabled {
        child.disable();
    }
    let r = hit(
        &child,
        rect,
        ui.make_persistent_id(("tool-action", name)),
        name,
        false,
    );
    wash(&child, &r, false);
    let p = theme::current();
    let ink = if enabled { p.accent } else { p.text_faint };
    let art = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
    let painter = child.painter();
    let c = art.center();
    let line = |a: Vec2, b: Vec2| painter.line_segment([c + a, c + b], (1.45, ink));
    match name {
        EDIT | super::cutting::EDIT => {
            line(vec2(-6.0, 2.0), vec2(3.5, -7.5));
            line(vec2(-2.0, 6.0), vec2(7.5, -3.5));
            line(vec2(3.5, -7.5), vec2(7.5, -3.5));
            line(vec2(1.5, -5.5), vec2(5.5, -1.5));
            line(vec2(-6.0, 2.0), vec2(-7.5, 7.5));
            line(vec2(-2.0, 6.0), vec2(-7.5, 7.5));
        }
        IMPORT => {
            line(vec2(0.0, -8.0), vec2(0.0, 3.0));
            line(vec2(0.0, 3.0), vec2(-4.0, -1.0));
            line(vec2(0.0, 3.0), vec2(4.0, -1.0));
            line(vec2(-7.0, 3.0), vec2(-7.0, 7.0));
            line(vec2(7.0, 3.0), vec2(7.0, 7.0));
            line(vec2(-7.0, 7.0), vec2(7.0, 7.0));
        }
        OPEN => {
            painter.circle_stroke(c - Vec2::splat(2.0), 5.3, (1.4, ink));
            line(vec2(2.0, 2.0), vec2(7.0, 7.0));
        }
        _ => {
            let icon = match name {
                NEW => "plus",
                DUPLICATE | super::cutting::COPY => "copy",
                MORE => "dots",
                "Refresh" => "refresh",
                _ => "edit",
            };
            solidcraft_ui_kit::icons::paint_ink(painter, art, icon, ink);
        }
    }
    if r.has_focus() {
        painter.rect_stroke(rect, 1.0, (1.0, p.selection_stroke), StrokeKind::Inside);
    }
    r.on_hover_text(name)
}
