//! Original milling picker filters over CamCraft's tool rows and setup membership.
//! Filtering retains the original row indices, including when names coincide.

use std::rc::Rc;

use super::categories;
use crate::state::{State, ToolHits, ToolSource};
use camcraft_app::{model, setup, tools::ToolKind};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Filter {
    pub family: Option<usize>,
    pub kinds: Vec<ToolKind>,
    pub setup: Option<String>,
    pub unit: Option<camcraft_app::units::Unit>,
}

impl Filter {
    /// The catalog can be inspected in a different unit without changing
    /// the document, the operation draft or the values being posted.
    pub(super) fn unit(state: &State) -> camcraft_app::units::Unit {
        state
            .tool_list
            .shelf
            .filter
            .unit
            .unwrap_or_else(|| state.units())
    }

    /// A setup only restricts the document page. Match operations with the
    /// app's own rules, including the implicit first setup.
    pub(super) fn setup_tools(&self, state: &State, source: ToolSource) -> Option<Vec<String>> {
        let name = self
            .setup
            .as_deref()
            .filter(|_| source == ToolSource::Document)?;
        let world = &state.world;
        Some(
            setup::operation_order(world)
                .into_iter()
                .filter_map(|(_, e)| model::operation_of(world, &e))
                .filter(|op| setup::belongs(world, op.setup.as_deref(), name))
                .map(|op| op.tool)
                .collect(),
        )
    }

    /// Build only when a shelf input changes. The original complete record
    /// set remains the source of the selected tool and its comparison.
    pub(super) fn subset(&self, hits: &ToolHits, names: Option<&[String]>) -> Option<ToolHits> {
        if self.family.is_none() && self.kinds.is_empty() && names.is_none() {
            return None;
        }
        let matches = hits
            .hits
            .iter()
            .copied()
            .filter(|&index| {
                let Some(row) = hits.rows.get(index) else {
                    return false;
                };
                let kind = row.tool.kind;
                names.is_none_or(|names| names.contains(&row.name))
                    && (self.kinds.is_empty() || self.kinds.contains(&kind))
                    && self.family.is_none_or(|i| {
                        categories::GROUPS.get(i).is_some_and(|(_, group)| {
                            group.contains(&categories::category_of(kind))
                        })
                    })
            })
            .collect();
        Some(ToolHits {
            rows: Rc::clone(&hits.rows),
            hits: matches,
        })
    }
}

mod art;
mod chrome;
mod controls;
mod cutting;
mod details;
mod filters;
mod navigation;
mod table;
mod toolbar;
pub(super) use toolbar::{action_button, action_menu};

use super::{
    act,
    frame::{Ask, Face},
    list, mill_tool, shelf_rows as rows,
};
use crate::egui_app::{kit_window, window_chrome};
use crate::state::ToolUse;
use controls::{place, slab};
use egui::{Context, Id, Key, Modifiers, Ui, Vec2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Pane {
    Sources,
    #[default]
    Tools,
    Details,
}

/// Like the library's existing selection, these choices last for one visit.
/// The filter lives beside it, since it participates in the shelf cache key.
#[derive(Default)]
pub(super) struct Session {
    target: Option<ToolUse>,
    page: Pane,
    info: bool,
    maximized: bool,
    folded: bool,
    fresh: bool,
}

pub(super) fn clear(state: &mut State) {
    let shelf = &mut state.tool_list.shelf;
    if shelf.picker.take().is_some() {
        shelf.filter = Filter::default();
    }
}

/// Use the same window stack and leave guard as the classic library. A
/// confirmation, popup or search consumes Escape before this window does.
pub(super) fn show(ctx: &Context, state: &mut State, face: &Face) {
    let _cost = crate::frame_cost::span("ui/tool_library.milling");
    let Some(view) = state.tool_library.as_mut() else {
        return;
    };
    view.begin_reasons();
    let target = view.target.clone();
    let mut session = state
        .tool_list
        .shelf
        .picker
        .take()
        .filter(|s| s.target == target)
        .unwrap_or_else(|| {
            state.tool_list.shelf.filter = Filter::default();
            Session {
                target,
                fresh: true,
                ..Session::default()
            }
        });
    if session.fresh {
        navigation::reveal_custom_tool(state);
    }
    let title = if state.tool_use().is_some() {
        "Select Tool"
    } else {
        super::TITLE
    };
    let id = Id::unique("milling-tool-library");
    let screen = ctx.content_rect();
    let mut size = if session.maximized {
        screen.size() - Vec2::splat(4.0)
    } else {
        (screen.size() - vec2(28.0, 36.0)).min(vec2(1346.0, 878.0))
    }
    .max(vec2(240.0, 200.0));
    if session.folded {
        size.y = chrome::TITLE;
    }
    // The custom title row uses the full width. Keep the same window
    // frame and shadow as the other CamCraft dialogs.
    let frame = window_chrome::frame(ctx).inner_margin(0);
    let mut window = window_chrome::window(ctx, title)
        .id(id)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fade_in(false)
        .frame(frame)
        .fixed_size(size)
        .default_pos(screen.center() - size * 0.5);
    if session.maximized {
        window = window.fixed_pos(screen.min + Vec2::splat(1.0));
    }
    let mut ask = None;
    let menu = egui::Popup::is_any_open(ctx) || solidcraft_ui_kit::Menu::any_open(ctx);
    kit_window::under_escape_rule(ctx, id, || {
        window.show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 0.0);
            ui.spacing_mut().interact_size.y = 22.0;
            let (_, room) = ui.allocate_space(size);
            let head = room.with_max_y(room.top() + chrome::TITLE);
            if chrome::title(ui, head, title, &mut session) {
                ask = Some(Ask::Close);
            }
            if !session.folded && room.height() > chrome::TITLE {
                let inner = room.with_min_y(head.bottom()).shrink2(vec2(10.0, 9.0));
                ui.painter().rect_filled(inner, 0.0, controls::surface());
                let from_body = place(ui, "mill-picker", inner.shrink2(vec2(3.0, 0.0)), |ui| {
                    body(ui, state, &mut session)
                });
                ask = ask.or(from_body);
            }
        });
        if !menu && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            ask = Some(Ask::Close);
        }
    });
    state.tool_list.shelf.picker = Some(session);
    if let Some(ask) = ask {
        act(state, face, ask);
    }
    if state.tool_library.is_none() {
        clear(state);
    }
}

fn body(ui: &mut Ui, state: &mut State, session: &mut Session) -> Option<Ask> {
    let mut room = ui.max_rect();
    let footer = room.with_min_y(room.bottom() - 39.0);
    room.max.y = footer.top();
    let narrow = room.width() < 870.0;
    if narrow {
        chrome::switcher(ui, room.with_max_y(room.top() + 30.0), session);
        room.min.y += 30.0;
    }
    let left_w = (room.width() * 0.206).clamp(174.0, 270.0);
    let right_w = (room.width() * 0.146).clamp(181.0, 232.0);
    let left = if narrow {
        room
    } else {
        room.with_max_x(room.left() + left_w)
    };
    let right = if narrow {
        room
    } else {
        room.with_min_x(room.right() - right_w)
    };
    let center = if narrow {
        room
    } else {
        room.with_min_x(left.right() + 8.0)
            .with_max_x(right.left() - 8.0)
    };
    let mut ask = None;
    if !narrow || session.page == Pane::Sources {
        ask = place(ui, "sources", left, |ui| {
            navigation::draw(ui, state, session)
        });
    }
    let source = state.tool_library.as_ref()?.source;
    if !narrow || session.page == Pane::Details {
        slab(ui, right);
        filters::tabs(ui, right, session);
        if !session.info {
            place(ui, "filter-fields", filters::under_tabs(right), |ui| {
                filters::draw(ui, state, source)
            });
        }
    }
    let (_, hits, view) = list::shown(state)?;
    let page = state.tool_library.as_mut()?.shelf.of_mut(source);
    page.browse.query.clone_from(&state.tool_search);
    page.browse.open.get_or_insert_with(|| (0..64).collect());
    // Reveal the current cutter only when it is genuinely the same record.
    // Merely sharing a name with a document tool does not suffice.
    if std::mem::take(&mut session.fresh)
        && page.selected.is_none()
        && matches!(session.target, Some(ToolUse::Operation(_)))
        && let Some((_, r)) = view.row(&state.op_ui.tool)
        && hits.rows.get(r.index).is_some_and(|tool| tool.same)
    {
        page.selected = Some(r.pick.clone());
        page.reveal = page.selected.clone();
    }
    list::drop_hidden(state, source, &view);
    if !narrow || session.page == Pane::Tools {
        place(ui, "mill-center", center, |ui| {
            center_pane(ui, state, source, &view, &hits)
        });
    }
    // Read the selection after the rows, so that a click updates the model
    // and the primary action together, with no one-frame stale action.
    let selected = state
        .tool_library
        .as_ref()?
        .shelf
        .of(source)
        .selected
        .as_deref()
        .and_then(|name| view.row(name))
        .and_then(|(_, row)| hits.rows.get(row.index));
    if session.info && (!narrow || session.page == Pane::Details) {
        place(ui, "tool-details", filters::under_tabs(right), |ui| {
            details::draw(ui, state, source, selected);
        });
    }
    let closed = place(ui, "mill-footer", footer, |ui| {
        chrome::footer(ui, state, source, selected, &view.count)
    });
    if closed { Some(Ask::Close) } else { ask }
}

fn center_pane(
    ui: &mut Ui,
    state: &mut State,
    source: ToolSource,
    view: &rows::View,
    hits: &ToolHits,
) {
    let room = ui.max_rect();
    let top = room.with_max_y(room.top() + 34.0);
    place(ui, "tool-actions", top, |ui| {
        chrome::toolbar(ui, state, source)
    });
    let cut_h = (room.height() * 0.25)
        .clamp(115.0, 185.0)
        .min(room.height() * 0.46);
    let cutting = room.with_min_y(room.bottom() - cut_h);
    let tools = room
        .with_min_y(top.bottom())
        .with_max_y(cutting.top() - 1.0);
    slab(ui, tools);
    place(ui, "cutters", tools.shrink(1.0), |ui| {
        table::draw(ui, state, source, view, hits)
    });
    let selected = state
        .tool_library
        .as_ref()
        .and_then(|v| v.shelf.of(source).selected.as_deref())
        .and_then(|name| view.row(name))
        .and_then(|(_, row)| hits.rows.get(row.index));
    place(ui, "mill-cutting", cutting, |ui| {
        cutting::draw(ui, state, source, selected)
    });
}

fn project(state: &State) -> String {
    state
        .project_path
        .as_ref()
        .and_then(|p| p.file_name())
        .map_or_else(
            || "Untitled".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        )
}
