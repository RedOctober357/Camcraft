//! Milling section navigation for the fork, based on CamCraft's operation table and draft model.
// Modified for RedOctober357/Camcraft to support the tabbed milling workspace.
use camcraft_app::operation::{Family, OpType, Section};
use egui::{Id, RichText, Ui};

use crate::egui_app::layout;
use crate::egui_app::milling::{self, MillTab};
use crate::egui_app::op_tabs::{SEC_HEIGHTS, SEC_MACHINE, has_section};
use crate::egui_app::theme::Tokens;
use crate::op_draft::Mark;
use crate::state::State;

use super::mill_fields;
use super::table::{self, GroupId, Rows};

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
    kind_enabled(state, state.op_ui.params.kind(), setup)
}

pub(super) fn kind_enabled(state: &State, kind: OpType, setup: Option<&str>) -> bool {
    let info = kind.info();
    info.family() == Family::Mill
        && (table::page_of(info.ty).is_some()
            || matches!(info.section, Section::MultiAxis | Section::Probing))
        && milling::enabled(state)
        && camcraft_app::part_in_spindle::work_kind(&state.world, setup)
            == camcraft_app::machine::Kind::Mill
}

/// Each visible tab edits one native section. Orientation and Heights
/// split the existing height section without changing its command mapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Focus {
    pub tab: MillTab,
    pub section: usize,
    title: &'static str,
}

impl Focus {
    fn has(self, section: Option<usize>, axis: bool) -> bool {
        if axis {
            self.tab == MillTab::Axis
        } else {
            self.tab != MillTab::Axis && section == Some(self.section)
        }
    }
}

fn sections(kind: OpType, indexed: bool) -> impl Iterator<Item = Focus> {
    let ids = table::page_of(kind).map_or(table::MILLING, |p| p.set);
    ids.iter()
        .filter(move |g| has_section(kind, g.section()))
        .flat_map(move |&g| {
            let (tab, title) = if kind == OpType::Drill && g == GroupId::Passes {
                (MillTab::Cycle, "Cycle")
            } else {
                (tab(g), caption(g))
            };
            let section = g.section();
            let axis = (indexed && g == GroupId::Tool).then_some(Focus {
                tab: MillTab::Axis,
                section: SEC_HEIGHTS,
                title: "Tool Orientation",
            });
            std::iter::once(Focus {
                tab,
                title,
                section,
            })
            .chain(axis)
        })
        .chain(has_section(kind, SEC_MACHINE).then_some(Focus {
            tab: MillTab::Results,
            section: SEC_MACHINE,
            title: "Results",
        }))
}

fn axis_key() -> Id {
    Id::unique("camcraft.mill.operation.axis")
}

pub(super) fn clear_axis(ui: &Ui) {
    ui.ctx().data_mut(|d| d.remove::<Id>(axis_key()));
}

fn axis_field(label: &str) -> bool {
    matches!(
        label,
        "Tilted plane (3+2)"
            | "Tool axis A"
            | "Tool axis B"
            | "Plane origin X"
            | "Plane origin Y"
            | "Plane origin Z"
    )
}

/// A single view choice per window, scoped to the operation. Search, Issues
/// and unresolved heights continue to navigate through the canonical op_tab.
pub(super) fn strip(
    ui: &mut Ui,
    state: &mut State,
    setup: Option<&str>,
    pal: &Tokens,
) -> Option<Focus> {
    if !enabled(state, setup) {
        return None;
    }
    let _span = crate::frame_cost::span("ui/properties.op.mill_tabs");
    let kind = state.op_ui.params.kind();
    let can_stack = table::page_of(kind).is_some();
    let indexed = state.op_ui.params.tilt_slot().is_some();
    let key = Id::unique("camcraft.mill.operation.show_all");
    let all = can_stack && ui.ctx().data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    let op = Id::unique((state.document_id(), &state.op_ui.name, kind.ordinal()));
    let axis = indexed
        && state.op_tab == SEC_HEIGHTS
        && layout::field_find::pending(ui.ctx()).map_or_else(
            || ui.ctx().data(|d| d.get_temp::<Id>(axis_key())) == Some(op),
            axis_field,
        );
    let mut current = MillTab::Geometry;
    let mut tabs = Vec::with_capacity(table::MILLING.len() + 3);
    for focus in sections(kind, indexed) {
        tabs.push(focus.tab);
        if focus.has(Some(state.op_tab), axis) {
            current = focus.tab;
        }
    }
    if can_stack {
        tabs.push(MillTab::All);
    }
    let active = if all { MillTab::All } else { current };
    let selected = milling::strip(ui, pal, &tabs, active).unwrap_or(active);
    if selected != active {
        if can_stack {
            ui.ctx()
                .data_mut(|d| d.insert_temp(key, selected == MillTab::All));
        }
        ui.ctx().request_repaint();
    }
    if selected == MillTab::Axis {
        ui.ctx().data_mut(|d| d.insert_temp(axis_key(), op));
    } else {
        clear_axis(ui);
        if (!all || selected != MillTab::All) && crate::tilt_face_pick::collecting(state) {
            crate::tilt_face_pick::stop(state);
        }
    }
    if selected == MillTab::All {
        if !all {
            state.op_groups.reveal(kind, state.op_tab);
        }
        return None;
    }
    let focus = sections(kind, indexed).find(|f| f.tab == selected)?;
    state.op_tab = focus.section;
    if can_stack {
        state.op_groups.show_only(kind, focus.section);
        state.op_groups.take_reveal(kind, focus.section);
    }
    Some(focus)
}

/// Show what a different tab would apply and preserve the Issues link to
/// that field. A tilted-plane edit must not be mistaken for a level edit.
pub(super) fn body(
    ui: &mut Ui,
    state: &mut State,
    focus: Focus,
    rows: &Rows<'_>,
    edits: &[Mark],
    marked: Option<usize>,
) {
    let _span = crate::frame_cost::span("ui/properties.op.group");
    let kind = state.op_ui.params.kind();
    let indexed = state.op_ui.params.tilt_slot().is_some();
    if !edits.is_empty() {
        let other: Vec<_> = sections(kind, indexed)
            .filter(|f| {
                *f != focus
                    && edits.iter().any(|m| {
                        let axis = indexed
                            && (m.label.is_some_and(axis_field)
                                || m.paths
                                    .iter()
                                    .any(|p| p == "tilt" || p.starts_with("tilt.")));
                        f.has(m.section, axis)
                    })
            })
            .map(|f| f.title)
            .collect();
        if !other.is_empty() {
            let line = format!("Unapplied edits in {}", other.join(", "));
            layout::list_row_truncated(ui, RichText::new(&line).small()).on_hover_text(line);
        }
    }
    let label = layout::field_mark::current_label(ui.ctx());
    let axis = indexed && label.is_some_and(axis_field);
    if let Some(flag) = sections(kind, indexed).find(|f| f.has(marked, axis))
        && flag != focus
        && layout::small_button(ui, format!("Review {}", flag.title))
            .on_hover_text("Show the marked field")
            .clicked()
    {
        state.op_tab = flag.section;
        if let Some(label) = label {
            layout::field_find::request_row(ui.ctx(), label, rows.target);
        }
        ui.ctx().request_repaint();
        return;
    }
    mill_fields::draw(ui, state, focus, rows);
}

#[cfg(test)]
#[path = "mill_tabs_tests.rs"]
mod tests;
