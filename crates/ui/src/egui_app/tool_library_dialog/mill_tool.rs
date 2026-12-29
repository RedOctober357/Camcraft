//! Provenance: original cutter summary and comparison using CamCraft's document and catalog records.
//!
//! Both views read the open operation's draft. They never assign a tool, reserve
//! a number or take the place of the library's fit and same-name checks.

use camcraft_app::tools::Tool;
use camcraft_app::units::Unit;
use camcraft_app::{model, tool_numbers};
use egui::{Frame, Rect, RichText, Ui, Vec2, vec2};

use super::list::compact;
use crate::egui_app::browser_tree::kind_name;
use crate::egui_app::icons::IconSet;
use crate::egui_app::painted::UV_FULL;
use crate::egui_app::{layout, library_view, milling, theme, tool_icons};
use crate::state::{State, ToolRow, ToolUse};

pub(in crate::egui_app) fn on_page(state: &State) -> bool {
    crate::egui_app::op_page::tabbed_milling(state)
}

/// Read the tool's own number. An unnumbered tool must not borrow the
/// position of a row in the list or an unconfirmed library number.
fn current(state: &State) -> Option<(Tool, Option<u32>)> {
    let name = &state.op_ui.tool;
    if name.is_empty() {
        return None;
    }
    let e = model::find_by_name(&state.world, name)?;
    Some((
        model::tool_of(&state.world, &e)?,
        model::tool_number_of(&state.world, &e),
    ))
}

fn missing(name: &str) -> String {
    if name.is_empty() {
        "No tool assigned".to_owned()
    } else {
        format!("Missing tool · {name}")
    }
}

fn title(tool: &Tool, number: Option<u32>) -> String {
    let mut kind = kind_name(tool.kind).to_owned();
    if let Some(first) = kind.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    match number.filter(|&n| tool_numbers::valid(n)) {
        Some(n) => format!("{} · {kind}", milling::tool_number(n)),
        None => kind,
    }
}

fn specs(tool: &Tool, unit: Unit, exact: bool) -> String {
    let mut line = if tool.diameter.is_finite() && tool.diameter > 0.0 {
        let shown = compact(tool.diameter, unit);
        if exact || shown == "0" {
            format!("Ø {} mm", tool.diameter)
        } else {
            format!("Ø {shown} {}", unit.suffix())
        }
    } else {
        "Diameter unavailable".to_owned()
    };
    if let Some(n) = tool.flutes.filter(|&n| n > 0) {
        line.push_str(&format!(
            " · {n} {}",
            if n == 1 { "flute" } else { "flutes" }
        ));
    }
    if let Some(m) = tool.tool_material {
        line.push_str(" · ");
        line.push_str(m.label());
    }
    line
}

/// Reuse the library model, showing the cutter and shank without the
/// holder. Keep the ordinary type glyph for compact panes and empty meshes.
fn glyph(ui: &mut Ui, state: &State, tool: &Tool) {
    let width = ui.available_width();
    if width < 220.0 {
        return;
    }
    let size = if width >= 300.0 { 68.0 } else { 40.0 };
    let (_, rect) = ui.allocate_space(Vec2::splat(size));
    if !ui.is_rect_visible(rect) {
        return;
    }
    if width >= 300.0
        && let Some(model) = super::model::assigned(state, tool)
        && super::preview::thumbnail(ui, rect, &model)
    {
        return;
    }
    let Some(set) = IconSet::from_ctx(ui.ctx()) else {
        return;
    };
    let Some(tex) = set.texture(tool_icons::tool_icon(tool.kind)) else {
        return;
    };
    let rect = Rect::from_center_size(rect.center(), Vec2::splat(40.0));
    ui.painter()
        .image(tex.id(), rect, UV_FULL, theme::current().ribbon_ink);
}

/// The document dropdown and library action stay in the same card. The
/// operation owns both controls and the cutting data immediately below.
pub(in crate::egui_app) fn card(
    ui: &mut Ui,
    state: &mut State,
    controls: impl FnOnce(&mut Ui, &mut State),
) {
    let _span = crate::frame_cost::span("ui/properties.op.cutter");
    let pal = theme::current();
    Frame::new()
        .fill(pal.ink_alt)
        .stroke((1.0, pal.border))
        .corner_radius(5)
        .inner_margin(8)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if let Some((tool, number)) = current(state) {
                ui.horizontal(|ui| {
                    glyph(ui, state, &tool);
                    ui.vertical(|ui| {
                        layout::list_row_wrapped(
                            ui,
                            RichText::new(title(&tool, number)).strong().color(pal.text),
                        );
                        layout::list_row_wrapped(
                            ui,
                            RichText::new(specs(&tool, state.units(), false)).color(pal.text_dim),
                        );
                    });
                });
            } else {
                layout::list_row_wrapped(ui, RichText::new(missing(&state.op_ui.tool)).strong());
            }
            ui.add_space(4.0);
            controls(ui, state);
        });
    ui.add_space(6.0);
    layout::list_row(ui, RichText::new("Speeds, feeds and coolant").strong());
}

const SIDE_BY_SIDE: f32 = 720.0;

/// Reserve the same space before and after the first selection, so choosing
/// a row never moves the table. Read the choice only after the table runs.
pub(super) fn comparison_room(ui: &mut Ui, state: &State) -> Option<Rect> {
    let ToolUse::Operation(name) = state.tool_library.as_ref()?.target.as_ref()? else {
        return None;
    };
    if state.open_operation() != Some(name.as_str()) || !on_page(state) {
        return None;
    }
    let width = ui.available_width();
    let lines = if width >= SIDE_BY_SIDE { 1.0 } else { 2.0 };
    let height = ui
        .spacing()
        .interact_size
        .y
        .max(ui.text_style_height(&egui::TextStyle::Body));
    Some(ui.allocate_space(vec2(width, lines * height)).1)
}

fn selected(row: &ToolRow, unit: Unit, exact: bool) -> String {
    // A library tool may have the same name as a different project tool.
    // That tool's number belongs only to the project copy.
    let number = row.number.filter(|_| row.same);
    format!(
        "{} · {}",
        title(&row.tool, number),
        specs(&row.tool, unit, exact)
    )
}

/// Side-by-side facts, also when the selected tool is incompatible. The
/// existing verdict and the disabled action explain that case.
pub(super) fn compare(ui: &mut Ui, area: Rect, state: &State, choice: Option<&ToolRow>) {
    let _span = crate::frame_cost::span("ui/tool_library.compare");
    let unit = state.units();
    let draft = current(state);
    // As in the library's detailed comparison, do not round away a real
    // difference. Show both stored metric values in that case.
    let exact = draft.as_ref().zip(choice).is_some_and(|((t, _), r)| {
        t.diameter != r.tool.diameter && compact(t.diameter, unit) == compact(r.tool.diameter, unit)
    });
    let now = draft.map_or_else(
        || missing(&state.op_ui.tool),
        |(t, n)| format!("{} · {}", title(&t, n), specs(&t, unit, exact)),
    );
    let next = choice.map_or_else(|| "Choose a row".to_owned(), |r| selected(r, unit, exact));
    let mut left = area;
    let mut right = area;
    if area.width() >= SIDE_BY_SIDE {
        left.max.x = area.center().x - 4.0;
        right.min.x = area.center().x + 4.0;
    } else {
        left.max.y = area.center().y;
        right.min.y = area.center().y;
    }
    let pal = theme::current();
    let cells = [
        ("Current", left, now, state.op_ui.tool.as_str()),
        (
            "Selected",
            right,
            next,
            choice.map_or("", |r| r.name.as_str()),
        ),
    ];
    for (label, rect, value, name) in cells {
        library_view::place(ui, label, rect, |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(rect));
            ui.horizontal(|ui| {
                layout::list_row(ui, RichText::new(label).color(pal.text_dim));
                let tip = if name.is_empty() {
                    value.clone()
                } else {
                    format!("{name}\n{value}")
                };
                layout::list_row_truncated(ui, RichText::new(value).strong().color(pal.text))
                    .on_hover_text(tip);
            });
        });
    }
}
