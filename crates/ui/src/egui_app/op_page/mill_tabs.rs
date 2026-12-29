//! Milling section navigation for the fork, based on CamCraft's operation table and draft model.
// Modified for RedOctober357/Camcraft to support the tabbed milling workspace.
use camcraft_app::operation::{Family, OpType, Section};
use egui::{Id, RichText, Ui};

use crate::egui_app::milling::{self, MillTab};
use crate::egui_app::op_tabs::{
    SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_LEADS, SEC_MACHINE, SEC_PASSES, has_section,
};
use crate::egui_app::theme::Tokens;
use crate::egui_app::{boundary, geo_page, layout, params_page};
use crate::op_draft::Mark;
use crate::state::State;

use super::table::{self, GroupId, Rows};
use super::{bodies, header};

/// Every tab uses an existing group. Tool already includes the cutting data
/// and feeds. Accuracy has its own controls on the kinds that offer it.
fn tab(id: GroupId) -> MillTab {
    match id {
        GroupId::Tool => MillTab::Tool,
        GroupId::Geometry => MillTab::Geometry,
        GroupId::Heights => MillTab::Heights,
        GroupId::Passes => MillTab::Passes,
        GroupId::Leads => MillTab::Linking,
        GroupId::Accuracy => MillTab::Accuracy,
    }
}

fn caption(id: GroupId) -> &'static str {
    match id {
        GroupId::Leads => "Linking",
        GroupId::Accuracy => "Accuracy",
        _ => id.title(),
    }
}

/// Drilling is shared with lathes. An operation can belong to a different
/// setup than the one active in the view, including a part-in-spindle setup.
pub(super) fn enabled(state: &State, setup: Option<&str>) -> bool {
    let info = state.op_ui.params.kind().info();
    info.family() == Family::Mill
        && (table::page_of(info.ty).is_some()
            || matches!(info.section, Section::MultiAxis | Section::Probing))
        && milling::enabled(state)
        && camcraft_app::part_in_spindle::work_kind(&state.world, setup)
            == camcraft_app::machine::Kind::Mill
}

/// The group order and the rows come from the operation page. Multi-axis
/// and probe operations have native sections instead of a fold-group table.
/// Only the probe has a machine-side action in this set of operations.
fn sections(kind: OpType) -> impl Iterator<Item = (usize, MillTab, &'static str)> {
    let ids = table::page_of(kind).map_or(table::MILLING, |p| p.set);
    ids.iter()
        .map(|&g| (g.section(), tab(g), caption(g)))
        .chain([(SEC_MACHINE, MillTab::Results, "Results")])
        .filter(move |&(sec, ..)| has_section(kind, sec))
}

/// Return the one section to show, or None for the original stack. The strip
/// stays above the scroll. "All" is a view choice local to this window.
/// Search, the Issues card and height warnings still navigate via op_tab.
pub(super) fn strip(
    ui: &mut Ui,
    state: &mut State,
    setup: Option<&str>,
    pal: &Tokens,
) -> Option<usize> {
    if !enabled(state, setup) {
        return None;
    }
    let _span = crate::frame_cost::span("ui/properties.op.mill_tabs");
    let kind = state.op_ui.params.kind();
    let can_stack = table::page_of(kind).is_some();
    let key = Id::unique("camcraft.mill.operation.show_all");
    let all = can_stack && ui.ctx().data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    let mut current = MillTab::Geometry;
    let mut tabs = [MillTab::All; table::MILLING.len() + 2];
    let mut count = usize::from(can_stack);
    for (slot, (sec, label, _)) in tabs.iter_mut().zip(sections(kind)) {
        *slot = label;
        count += 1;
        if sec == state.op_tab {
            current = label;
        }
    }
    let active = if all { MillTab::All } else { current };
    let selected =
        milling::strip(ui, pal, tabs.get(..count).unwrap_or(&tabs), active).unwrap_or(active);
    if selected != active {
        if can_stack {
            ui.ctx()
                .data_mut(|d| d.insert_temp(key, selected == MillTab::All));
        }
        ui.ctx().request_repaint();
    }
    if selected == MillTab::All {
        if !all {
            state.op_groups.reveal(kind, state.op_tab);
        }
        return None;
    }
    let sec = sections(kind)
        .find(|&(_, t, _)| t == selected)
        .map_or(SEC_GEO, |(s, ..)| s);
    state.op_tab = sec;
    // Geometry picks and height markers consult OpGroups on a stack page
    // and op_tab on a native section page.
    if can_stack {
        state.op_groups.show_only(kind, sec);
        state.op_groups.take_reveal(kind, sec);
    }
    Some(sec)
}

/// Preserve the draft and highlight edits outside the current tab. Every
/// field keeps its renderer, mark and original command destination.
pub(super) fn body(
    ui: &mut Ui,
    state: &mut State,
    sec: usize,
    rows: &Rows<'_>,
    edits: &[Mark],
    marked: Option<usize>,
) {
    let _span = crate::frame_cost::span("ui/properties.op.group");
    let kind = state.op_ui.params.kind();
    let page = table::page_of(kind);
    if !edits.is_empty() {
        let other: Vec<_> = sections(kind)
            .filter(|&(id, ..)| id != sec && edits.iter().any(|m| m.section == Some(id)))
            .map(|(_, _, title)| title)
            .collect();
        if !other.is_empty() {
            let line = format!("Unapplied edits in {}", other.join(", "));
            layout::list_row_truncated(ui, RichText::new(&line).small()).on_hover_text(line);
        }
    }
    if let Some((flag, _, title)) = sections(kind).find(|&(id, ..)| Some(id) == marked)
        && flag != sec
        && layout::small_button(ui, format!("Review {title}"))
            .on_hover_text("Show the marked field")
            .clicked()
    {
        state.op_tab = flag;
        if let Some(label) = layout::field_mark::current_label(ui.ctx()) {
            layout::field_find::request_row(ui.ctx(), label, rows.target);
        }
        ui.ctx().request_repaint();
        return;
    }
    let Some(group) = page.and_then(|p| p.group(sec)) else {
        native_section(ui, state, sec, rows);
        return;
    };
    // The tool card has its own cutter summary and library button.
    if group.id != GroupId::Tool {
        let summary = (group.summary)(state);
        let title = group.id.title();
        let line = if summary.is_empty() {
            title.to_owned()
        } else {
            format!("{title} \u{b7} {summary}")
        };
        layout::list_row_truncated(ui, RichText::new(&line).weak()).on_hover_text(line);
    }
    layout::card(ui, |ui| (group.rows)(ui, state, rows));
}

/// Rotary, multi-axis and probing operations have their own section guards
/// in params_page. Keep the full Selection block, including the origin
/// actions these kinds already expose, and the boundary and pick controls.
fn native_section(ui: &mut Ui, state: &mut State, sec: usize, rows: &Rows<'_>) {
    let kind = state.op_ui.params.kind();
    match sec {
        SEC_FEEDS => layout::card(ui, |ui| bodies::tool(ui, state, rows)),
        SEC_GEO => {
            layout::card(ui, |ui| {
                header::link_rows(ui, state, rows.target, rows.live)
            });
            crate::frame_cost::time("ui/properties.op.picks", || {
                geo_page::pick_block(ui, state, rows.target, rows.setup, rows.pal)
            });
            params_page::params_fields(ui, state, sec);
            if !has_section(kind, SEC_LEADS) {
                bodies::pick_groups(ui, state);
            }
            crate::frame_cost::time("ui/properties.op.boundary", || {
                boundary::boundary_group(ui, state)
            });
        }
        SEC_HEIGHTS => bodies::heights(ui, state, rows),
        SEC_LEADS => bodies::leads(ui, state, rows),
        SEC_PASSES | SEC_MACHINE => {
            let title = match (kind, sec) {
                (OpType::Probe, SEC_MACHINE) => "Probe results",
                (OpType::Probe, _) => "Probe motion",
                _ => "Cutting passes",
            };
            // Show the requested result in full even in a pane where the
            // combo has to shorten its text. A setup register and a probe
            // destination are separate choices with different ranges.
            if sec == SEC_MACHINE
                && let camcraft_app::operation::OpParams::Probe { set_wcs, .. } =
                    &state.op_ui.params
            {
                let setup = crate::gizmo_label::offset_words(&state.world, rows.setup);
                let i = set_wcs.map_or(0, |n| usize::from(n) + 1);
                let action = crate::egui_app::probe_page::RESULTS
                    .get(i)
                    .copied()
                    .unwrap_or("Unsupported result");
                layout::list_row_wrapped(
                    ui,
                    RichText::new(format!("Setup offset  {setup}")).color(rows.pal.text_dim),
                );
                layout::list_row_wrapped(
                    ui,
                    RichText::new(format!("Probe action  {action}")).strong(),
                );
                if camcraft_app::setup_offsets::index(&state.world, rows.setup) > 6 {
                    layout::list_row_wrapped(
                        ui,
                        RichText::new("Probe destinations are limited to G54 through G59.")
                            .color(rows.pal.text_dim),
                    );
                }
            }
            // A field search or refused edit must be able to open a folded
            // probe group before the requested row claims the scroll.
            if kind == OpType::Probe && layout::field_find::pending(ui.ctx()).is_some() {
                let id = layout::group_id(ui, title);
                ui.data_mut(|d| d.insert_persisted(id, true));
            }
            layout::group(ui, title, None, |ui| {
                params_page::params_fields(ui, state, sec)
            });
        }
        _ => params_page::params_fields(ui, state, sec),
    }
}

#[cfg(test)]
#[path = "mill_tabs_tests.rs"]
mod tests;
