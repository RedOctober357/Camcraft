//! A grouped, sortable list over the library's cached rows. Star clicks,
//! double-clicks and Enter keep their existing library semantics.

use super::super::{list, my_tools};
use super::controls::{chevron, cutter, grid_line, hit, line, take, text, wash};
use super::{
    Filter,
    filters::kind_label,
    project,
    rows::{self, View},
};
use crate::egui_app::{
    library_view::{self, list::ListRow, sort::Order},
    theme,
};
use crate::state::{State, ToolHits, ToolRow, ToolSource};
use camcraft_app::units::Unit;
use egui::{Align, Key, Rect, ScrollArea, Ui, vec2};
use solidcraft_ui_kit::Sort;

const HEAD: f32 = 49.0;
const ROW: f32 = 28.0;
const MIN_WIDTH: f32 = 685.0;

#[derive(Default)]
struct Hit {
    pick: Option<String>,
    assign: Option<String>,
    star: Option<String>,
}

pub(super) fn length(mm: f64, unit: Unit) -> String {
    if mm <= 0.0 || !mm.is_finite() {
        return "—".to_owned();
    }
    let value = list::compact(mm, unit);
    if value == "0" {
        return format!("{mm} mm");
    }
    format!("{value} {}", unit.suffix())
}

pub(super) fn title(r: &ToolRow, unit: Unit) -> String {
    let number = r
        .number
        .filter(|_| r.same)
        .map_or_else(String::new, |n| format!("{n} - "));
    format!("{number}{}", description(r, unit))
}

fn description(r: &ToolRow, unit: Unit) -> String {
    let dia = if r.tool.diameter > 0.0 {
        format!("Ø{} ", length(r.tool.diameter, unit))
    } else {
        String::new()
    };
    format!("{dia}({})", r.name)
}

/// Compress the name first. On small displays the full table (header and
/// records together) scrolls horizontally, preserving every measurement.
fn widths(w: f32) -> [f32; 6] {
    let tail = if w >= 785.0 {
        [104.0, 100.0, 106.0, 160.0]
    } else {
        [90.0, 92.0, 96.0, 120.0]
    };
    let left = 73.0;
    [
        left,
        w - left - tail.iter().sum::<f32>(),
        tail[0],
        tail[1],
        tail[2],
        tail[3],
    ]
}

pub(super) fn draw(
    ui: &mut Ui,
    state: &mut State,
    source: ToolSource,
    view: &View,
    hits: &ToolHits,
) {
    let _cost = crate::frame_cost::span("ui/tool_library.mill.rows");
    let unit = Filter::unit(state);
    let label = project(state);
    let empty = if source == ToolSource::Document && hits.rows.is_empty() {
        list::NO_TOOL
    } else {
        list::NO_MATCH
    };
    let Some(v) = state.tool_library.as_mut() else {
        return;
    };
    let page = v.shelf.of_mut(source);
    let selected = page.selected.as_deref();
    let reveal = page.reveal.take();
    let browse = &mut page.browse;
    let width = (ui.available_width() - 9.0).max(MIN_WIDTH);
    let h = (ui.available_height() - HEAD).max(26.0);
    let columns = widths(width);
    let mut action = Hit::default();
    ScrollArea::horizontal()
        .id_salt("tools-across")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(width + 9.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            header(ui, &columns, source, &mut browse.order);
            ScrollArea::vertical()
                .id_salt(("tools-down", source == ToolSource::Catalog))
                .min_scrolled_height(20.0)
                .max_height(h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    if view.groups.is_empty() {
                        ui.add_space(10.0);
                        crate::egui_app::layout::note(ui, empty);
                    }
                    for group in &view.groups {
                        let plain = group.label.is_empty();
                        let open = plain || browse.is_open(group.slot, view.first);
                        let heading = if plain { label.as_str() } else { &group.label };
                        if group_header(ui, group.slot, heading, (!plain).then_some(open)) {
                            browse.set_open(group.slot, !open);
                        }
                        if !open {
                            continue;
                        }
                        for r in &group.rows {
                            let Some(record) = hits.rows.get(r.index) else {
                                continue;
                            };
                            let rect = line(ui, ROW);
                            let id = ui.make_persistent_id(("cutter", group.slot, &r.pick));
                            let chosen = selected == Some(r.pick.as_str());
                            let response = hit(ui, rect, id, &r.name, chosen);
                            if reveal.as_deref() == Some(r.pick.as_str()) {
                                ui.scroll_to_rect(rect, Some(Align::Center));
                            }
                            if response.clicked() {
                                action.pick = Some(r.pick.clone());
                            }
                            if response.double_clicked()
                                || (chosen
                                    && response.has_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter)))
                            {
                                action.assign = Some(r.name.clone());
                                action.pick = Some(r.pick.clone());
                            }
                            if !ui.is_rect_visible(rect) {
                                continue;
                            }
                            wash(ui, &response, chosen);
                            grid_line(ui, rect, false);
                            let mut cells = rect;
                            let mut lead = take(&mut cells, columns[0]);
                            if source == ToolSource::Catalog {
                                let star = take(&mut lead, 32.0);
                                let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(star));
                                if library_view::star::cell(
                                    &mut cell,
                                    (group.slot, r.index),
                                    r.favorite(),
                                ) {
                                    action.star = Some(r.id().to_owned());
                                }
                            } else {
                                let number = record
                                    .number
                                    .filter(|&n| camcraft_app::tool_numbers::valid(n))
                                    .map_or_else(|| "—".to_owned(), |n| format!("T{n}"));
                                let cell = take(&mut lead, 46.0);
                                text(ui, cell.with_min_x(cell.left() + 4.0), number);
                            }
                            cutter(ui, lead, record.tool.kind);
                            values(ui, cells, &columns, record, unit, source);
                            let mut tip = super::super::tool_card::about(source, record, unit);
                            for col in [rows::STATE, rows::USED, rows::MATERIAL] {
                                if !r.cells[col].is_empty() {
                                    tip.push_str(&format!("\n{}", r.cells[col]));
                                }
                            }
                            response.on_hover_text(format!("{}\n{tip}", r.name));
                        }
                    }
                });
        });
    if let Some(star) = action.star {
        my_tools::toggle(state, &star);
        return;
    }
    if let Some(pick) = action.pick {
        page.selected = Some(pick);
        v.shelf.note = None;
    }
    list::drop_hidden(state, source, view);
    if let Some(name) = action.assign {
        if source == ToolSource::Document && state.tool_use().is_none() {
            list::open_row(state, &name);
        } else {
            list::add(state);
        }
    }
}

fn header(ui: &mut Ui, widths: &[f32; 6], source: ToolSource, order: &mut Order) {
    let mut row = line(ui, HEAD);
    grid_line(ui, row, true);
    let first = if source == ToolSource::Catalog {
        (rows::STAR, "Fav")
    } else {
        (rows::T, "No.")
    };
    let columns = [
        first,
        (rows::NAME, "Name"),
        (rows::DIAMETER, "Diameter"),
        (rows::FLUTE, "Flute length"),
        (rows::LENGTH, "Overall length"),
        (rows::KIND, "Type"),
    ];
    for ((column, name), &w) in columns.into_iter().zip(widths) {
        let cell = take(&mut row, w);
        let sort = if order.column == column {
            order.sort
        } else {
            Sort::Listed
        };
        let r = hit(
            ui,
            cell,
            ui.make_persistent_id(("sort", column)),
            &format!("Sort by {name}"),
            sort != Sort::Listed,
        );
        wash(ui, &r, false);
        if r.clicked() {
            let sort = match sort {
                Sort::Listed => Sort::Ascending,
                Sort::Ascending => Sort::Descending,
                Sort::Descending => Sort::Listed,
            };
            *order = Order { column, sort };
        }
        let arrow = match sort {
            Sort::Ascending => " ↑",
            Sort::Descending => " ↓",
            _ => "",
        };
        text(
            ui,
            cell.shrink2(vec2(4.0, 0.0)),
            super::controls::heading(format!("{name}{arrow}")),
        );
        r.on_hover_text(format!("Sort by {name}"));
    }
}

fn group_header(ui: &mut Ui, slot: usize, label: &str, open: Option<bool>) -> bool {
    let mut row = line(ui, ROW);
    if !ui.is_rect_visible(row) && open.is_none() {
        return false;
    }
    ui.painter().rect_filled(row, 0.0, theme::current().ink_alt);
    let mut clicked = false;
    if let Some(open) = open {
        let r = hit(
            ui,
            row,
            ui.make_persistent_id(("tool-group", slot)),
            label,
            open,
        );
        wash(ui, &r, false);
        chevron(ui, take(&mut row, 19.0), open);
        clicked = r.clicked();
    } else {
        row.min.x += 10.0;
    }
    text(ui, row, super::controls::heading(label));
    clicked
}

fn values(
    ui: &mut Ui,
    mut row: Rect,
    widths: &[f32; 6],
    record: &ToolRow,
    unit: Unit,
    page: ToolSource,
) {
    let t = &record.tool;
    let source = if record.mine {
        " · My tools"
    } else if record.name_taken() {
        " · Name taken"
    } else {
        ""
    };
    let name = if page == ToolSource::Document {
        description(record, unit)
    } else {
        title(record, unit)
    };
    let cells = [
        format!("{name}{source}"),
        length(t.diameter, unit),
        length(t.flute_len, unit),
        length(t.flute_len + t.shank_len, unit),
        kind_label(t.kind),
    ];
    for (words, &w) in cells.into_iter().zip(&widths[1..]) {
        let rect = take(&mut row, w);
        text(ui, rect.shrink2(vec2(4.0, 0.0)), words);
    }
}
