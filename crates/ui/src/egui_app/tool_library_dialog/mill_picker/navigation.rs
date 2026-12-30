//! The left library tree uses live setup names and the shelf's own source
//! segments. Selecting a branch never edits the active setup or the stock.

use super::super::{HOLDERS_PAGE, item_actions, list};
use super::controls::{chevron, hit, line, place, slab, take, text, wash};
use super::{Ask, Filter, Pane, Session, categories, project, rows};
use crate::egui_app::{layout, theme};
use crate::state::{LibraryPage, State, ToolSource};
use camcraft_app::setup;
use egui::{Align, Id, Key, Layout, Modifiers, RichText, ScrollArea, Ui, vec2};

/// An operation may already use a custom cutter absent from both catalogs.
/// Show that record in its own document. Keep the catalog comparison path
/// for same-name conflicts and respect a user's Favourites start page.
pub(super) fn reveal_custom_tool(state: &mut State) {
    let Some(v) = state.tool_library.as_ref() else {
        return;
    };
    let Some(crate::state::ToolUse::Operation(op)) = v.target.as_ref() else {
        return;
    };
    if state.open_operation() != Some(op.as_str())
        || v.source != ToolSource::Catalog
        || v.shelf.library.browse.source != rows::ALL
        || v.shelf.library.selected.is_some()
        || !state.tool_search.is_empty()
        || state.op_ui.tool.is_empty()
    {
        return;
    }
    let hits = state.tool_hits(ToolSource::Catalog, "");
    if !hits.rows.iter().any(|r| r.name == state.op_ui.tool)
        && state.tool_names().contains(&state.op_ui.tool)
        && let Some(v) = state.tool_library.as_mut()
    {
        v.source = ToolSource::Document;
        v.shelf.document.browse.focus = true;
        v.shelf.by_machine = false;
    }
}

pub(super) fn draw(ui: &mut Ui, state: &mut State, session: &mut Session) -> Option<Ask> {
    let source = state.tool_library.as_ref()?.source;
    let mut area = ui.max_rect();
    let search = area.with_max_y(area.top() + 35.0);
    area.min.y = search.bottom() + 4.0;
    place(ui, "search-tools", search.shrink2(vec2(0.0, 3.0)), |ui| {
        let r = solidcraft_ui_kit::search_field(
            ui,
            Id::unique(("tool-library", "search")),
            &mut state.tool_search,
            list::SEARCH,
        );
        if let Some(v) = state.tool_library.as_mut() {
            let browse = &mut v.shelf.of_mut(source).browse;
            if std::mem::take(&mut browse.focus) {
                r.request_focus();
            }
            let clear = (r.has_focus() || r.lost_focus())
                && !state.tool_search.is_empty()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            if clear {
                state.tool_search.clear();
            }
            if clear || r.changed() {
                browse.closed.clear();
            }
        }
    });
    slab(ui, area);
    let bottom = area
        .with_min_y(area.bottom() - 34.0)
        .shrink2(vec2(6.0, 1.0));
    let tree = area.with_max_y(bottom.top() - 2.0).shrink2(vec2(5.0, 4.0));
    let mut ask = None;
    place(ui, "library-tree", tree, |ui| {
        ScrollArea::vertical()
            .id_salt("sources")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ask = sources(ui, state, source);
            });
    });
    if ask.is_some() {
        session.page = Pane::Tools;
    }
    let fit = rows::target(state).words;
    let v = state.tool_library.as_mut()?;
    place(ui, "library-scope", bottom, |ui| {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            if source == ToolSource::Catalog {
                layout::checkbox(ui, &mut v.shelf.fits, format!("Fits {fit}"))
                    .on_hover_text(format!("Limit to compatible tool kinds for {fit}. This does not check reach or clearance."));
            } else {
                layout::checkbox(ui, &mut v.shelf.by_machine, list::GROUP)
                    .on_hover_text("Show tools grouped by the machines that use them.");
            }
        });
    });
    ask
}

fn sources(ui: &mut Ui, state: &mut State, source: ToolSource) -> Option<Ask> {
    let segment = state.tool_library.as_ref()?.shelf.library.browse.source;
    let selected = &state.tool_list.shelf.filter;
    let on_doc = source == ToolSource::Document;
    let project = project(state);
    let mut to = None;
    let mut library = None;
    let mut document = None;
    if branch(ui, 0, "User libraries") {
        if branch(ui, 1, "Documents") {
            let active = on_doc && selected.setup.is_none();
            let setups = setup::names(&state.world);
            let id = ui.make_persistent_id(("tool-project-fold", &project));
            let mut expanded = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
            if row(
                ui,
                2,
                &project,
                active,
                (!setups.is_empty()).then_some(expanded),
            ) {
                if !active {
                    document = Some(None);
                }
                expanded = !active || !expanded;
                ui.ctx().data_mut(|d| d.insert_temp(id, expanded));
            }
            for name in setups.into_iter().filter(|_| expanded) {
                if leaf(
                    ui,
                    3,
                    &name,
                    on_doc && selected.setup.as_deref() == Some(name.as_str()),
                ) {
                    document = Some(Some(name));
                }
            }
        }
        if branch(ui, 1, "Local") {
            for n in [rows::MY_TOOLS, rows::FAVOURITES, rows::IN_PROJECT] {
                let label = rows::SOURCES[n];
                if leaf(ui, 2, label, !on_doc && segment == n) {
                    library = Some((n, None));
                }
            }
            if leaf(ui, 2, HOLDERS_PAGE, false) {
                to = Some(Ask::Page(LibraryPage::Holders));
            }
            if leaf(ui, 2, item_actions::COMPONENTS, false) {
                to = Some(Ask::Source(ToolSource::Library));
            }
        }
    }
    if branch(ui, 1, "CamCraft library") {
        for n in [rows::ALL, rows::SHIPPED] {
            let label = if n == rows::ALL {
                "All tools"
            } else {
                "Shipped"
            };
            if leaf(
                ui,
                2,
                label,
                !on_doc && segment == n && (n == rows::ALL || selected.family.is_none()),
            ) {
                library = Some((n, None));
            }
        }
        for (i, (family, _)) in categories::GROUPS.iter().enumerate() {
            let active = !on_doc && segment == rows::SHIPPED && selected.family == Some(i);
            if leaf(ui, 2, family, active) {
                library = Some((rows::SHIPPED, Some(i)));
            }
        }
    }
    if let Some(setup) = document {
        state.tool_list.shelf.filter = Filter {
            setup,
            unit: selected.unit,
            ..Default::default()
        };
        to = Some(Ask::Source(ToolSource::Document));
    }
    if let Some((segment, family)) = library {
        state.tool_list.shelf.filter = Filter {
            family,
            unit: state.tool_list.shelf.filter.unit,
            ..Default::default()
        };
        let browse = &mut state.tool_library.as_mut()?.shelf.library.browse;
        browse.source = segment;
        browse.closed.clear();
        to = Some(Ask::Source(ToolSource::Catalog));
    }
    to
}

fn branch(ui: &mut Ui, depth: usize, title: &str) -> bool {
    let id = ui.make_persistent_id(("picker-branch", depth, title));
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
    if row(ui, depth, title, false, Some(open)) {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_temp(id, open));
    }
    open
}

fn leaf(ui: &mut Ui, depth: usize, title: &str, active: bool) -> bool {
    row(ui, depth, title, active, None)
}

fn row(ui: &mut Ui, depth: usize, title: &str, selected: bool, fold: Option<bool>) -> bool {
    let indent = (ui.available_width() * 0.077).clamp(9.0, 21.0);
    let line = line(ui, 28.0);
    let mut rect = line
        .with_min_x(line.left() + indent * depth as f32)
        .shrink2(vec2(1.0, 0.5));
    let r = hit(
        ui,
        rect,
        ui.make_persistent_id(("library-place", depth, title, fold.is_some())),
        title,
        selected,
    );
    wash(ui, &r, selected);
    let lead = take(&mut rect, 17.0);
    if let Some(open) = fold {
        chevron(ui, lead, open);
    }
    let t = RichText::new(title).color(theme::current().text);
    text(
        ui,
        rect,
        if fold.is_some() || selected {
            super::controls::heading(t)
        } else {
            t
        },
    );
    r.on_hover_text(title).clicked()
}
