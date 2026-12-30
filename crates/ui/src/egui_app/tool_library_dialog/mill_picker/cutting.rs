//! Cutting-data inspector. Highlight the stock's matching row (or its
//! fallback) without changing stock, material, tool or operation settings.

use super::super::{list, recipes_fill};
use super::controls::{grid_line, line, place, slab, take, text};
use super::{Filter, action_button, mill_tool, table::length};
use crate::egui_app::{layout, theme};
use crate::state::{State, ToolRow, ToolSource, ToolUse};
use camcraft_app::{
    model, setup, stock_material,
    tool_cutting_rows::{self as data, CuttingRow},
    tools::{Tool, WorkMaterial},
    units::{self, Unit},
};
use egui::{Align, Id, Layout, Rect, RichText, ScrollArea, Ui, vec2};

const HEADS: [&str; 7] = [
    "Cutting data",
    "Spindle speed",
    "Surface speed",
    "Cutting feedrate",
    "Feed per tooth",
    "Stepdown",
    "Stepover",
];
pub(super) const EDIT: &str = "Edit cutting data";
pub(super) const COPY: &str = "Copy cutting data";

fn material(state: &State) -> Option<WorkMaterial> {
    let target = state.tool_library.as_ref().and_then(|v| v.target.as_ref());
    let world = &state.world;
    let name = match target {
        Some(ToolUse::Operation(name)) => model::find_by_name(world, name)
            .and_then(|e| model::operation_of(world, &e))
            .and_then(|op| state.drafted_operation(name, op).setup),
        _ => state
            .tool_list
            .shelf
            .filter
            .setup
            .clone()
            .or_else(|| setup::active(world)),
    };
    stock_material::in_force(world, name.as_deref())
}

/// Enumerate the same stored and implicitly defined records as the editor.
/// Do not invent lead or plunge rates for a tool that does not carry them.
fn entries(tool: &Tool) -> impl Iterator<Item = CuttingRow> + '_ {
    data::unknown_of(tool)
        .into_iter()
        .chain(
            tool.cutting
                .iter()
                .copied()
                .filter(|r| !r.is_unknown() && !r.is_recipe()),
        )
        .filter(|r| r.rpm > 0.0 || r.feed > 0.0 || r.stepdown.is_some() || r.stepover.is_some())
}

fn cells(tool: &Tool, row: CuttingRow, unit: Unit) -> [String; 7] {
    let dash = || "—".to_owned();
    let rotating = recipes_fill::rotating(tool.kind);
    let surface = recipes_fill::surface_speed(tool.diameter, row.rpm)
        .filter(|_| rotating)
        .map_or_else(dash, |speed| {
            let suffix = if unit == Unit::Inches { "sfm" } else { "m/min" };
            format!(
                "{:.2} {suffix}",
                units::cutting_speed_to_display(speed, unit)
            )
        });
    let chip = recipes_fill::feed_per_tooth(row.feed, row.rpm, tool.flutes)
        .filter(|v| rotating && *v > 0.0)
        .map_or_else(dash, |chip| {
            format!("{:.5} {}", units::to_display(chip, unit), unit.suffix())
        });
    [
        row.material.map_or("Default", |m| m.label()).to_owned(),
        if row.rpm > 0.0 {
            format!("{:.0} rpm", row.rpm)
        } else {
            dash()
        },
        surface,
        if row.feed > 0.0 {
            format!("{}/min", length(row.feed, unit))
        } else {
            dash()
        },
        chip,
        row.stepdown.map_or_else(dash, |v| length(v, unit)),
        row.stepover.map_or_else(dash, |v| length(v, unit)),
    ]
}

pub(super) fn draw(ui: &mut Ui, state: &mut State, source: ToolSource, selected: Option<&ToolRow>) {
    let _cost = crate::frame_cost::span("ui/tool_library.mill.cutting");
    let unit = Filter::unit(state);
    let room = ui.max_rect();
    let top = room.with_max_y(room.top() + if room.width() >= 795.0 { 35.0 } else { 41.0 });
    let mut actions = top.shrink2(vec2(4.0, 1.0));
    let mut buttons = take(&mut actions, 72.0);
    buttons.max.x -= 4.0;
    place(ui, "data-tools", buttons, |ui| {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if action_button(
                ui,
                true,
                source == ToolSource::Document && selected.is_some(),
                EDIT,
            )
            .on_disabled_hover_text("Select a document tool to edit its cutting data")
            .clicked()
                && let Some(row) = selected
            {
                list::open_row(state, &row.name);
                ui.ctx().data_mut(|d| {
                    d.insert_temp(Id::unique(("mill-open-cutting", &row.name)), true)
                });
            }
            let available = selected.is_some_and(|r| entries(&r.tool).next().is_some());
            if action_button(ui, true, available, COPY).clicked()
                && let Some(row) = selected
            {
                let mut lines = vec![HEADS.join("\t")];
                lines.extend(entries(&row.tool).map(|r| cells(&row.tool, r, unit).join("\t")));
                ui.ctx().copy_text(lines.join("\n"));
            }
        });
    });
    place(ui, "compare", actions.shrink2(vec2(0.0, 1.0)), |ui| {
        ui.spacing_mut().interact_size.y = 17.0;
        if let Some(mut rect) = mill_tool::comparison_room(ui, state) {
            rect = rect.translate(vec2(
                0.0,
                (ui.max_rect().height() - rect.height()).max(0.0) * 0.5,
            ));
            mill_tool::compare(ui, rect, state, selected);
        } else {
            let words = stock_material::in_force_line(
                &state.world,
                state.tool_list.shelf.filter.setup.as_deref(),
            );
            text(
                ui,
                actions,
                RichText::new(format!("Stock material · {words}")).color(theme::current().text_dim),
            );
        }
    });
    let grid = room.with_min_y(top.bottom());
    slab(ui, grid);
    place(ui, "presets", grid.shrink(1.0), |ui| {
        let width = (ui.available_width() - 9.0).max(830.0);
        let h = (ui.available_height() - 46.0).max(22.0);
        let active = selected.and_then(|r| data::row_in_tool(&r.tool, material(state)));
        ScrollArea::horizontal()
            .id_salt("cutting-across")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(width + 9.0);
                let head = line(ui, 46.0);
                grid_line(ui, head, true);
                show(ui, head, width, HEADS, true);
                ScrollArea::vertical()
                    .id_salt("cutting-down")
                    .min_scrolled_height(20.0)
                    .max_height(h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(width);
                        let Some(selected) = selected else {
                            layout::note(ui, "Select a tool to inspect its cutting data.");
                            return;
                        };
                        let mut any = false;
                        for entry in entries(&selected.tool) {
                            any = true;
                            let row = line(ui, 28.0);
                            if !ui.is_rect_visible(row) {
                                continue;
                            }
                            if Some(entry) == active {
                                ui.painter()
                                    .rect_filled(row, 0.0, theme::current().selection_bg);
                            }
                            grid_line(ui, row, false);
                            show(
                                ui,
                                row,
                                width,
                                cells(&selected.tool, entry, unit)
                                    .each_ref()
                                    .map(String::as_str),
                                false,
                            );
                        }
                        if !any {
                            layout::note(ui, "No spindle or feed data stated for this tool.");
                        }
                    });
            });
    });
}

fn show(ui: &mut Ui, mut row: Rect, width: f32, words: [&str; 7], head: bool) {
    let name = width * 0.237;
    for (i, label) in words.iter().enumerate() {
        let mut cell = take(&mut row, if i == 0 { name } else { (width - name) / 6.0 });
        cell.min.x += if i == 0 {
            if head { 13.0 } else { 26.0 }
        } else {
            3.0
        };
        if head && cell.width() < 114.0 && label.contains(' ') {
            let (first, last) = label.split_once(' ').unwrap_or((label, ""));
            text(
                ui,
                cell.with_max_y(cell.center().y + 3.0),
                super::controls::heading(first),
            );
            text(
                ui,
                cell.with_min_y(cell.center().y - 3.0),
                super::controls::heading(last),
            );
        } else {
            let words = RichText::new(*label);
            text(
                ui,
                cell,
                if head {
                    super::controls::heading(words)
                } else {
                    words
                },
            );
        }
    }
}
