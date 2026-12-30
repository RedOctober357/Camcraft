//! Focused milling forms. Every numeric field, picker, offset and override
//! uses CamCraft's own draft or its existing command path.
//! Original implementation for the personal milling workspace.

use camcraft_app::operation::OpType;
use egui::{RichText, Ui, UiBuilder, UiStackInfo};

use crate::egui_app::milling::MillTab;
use crate::egui_app::op_tabs::{
    SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_LEADS, SEC_MACHINE, SEC_PASSES, has_section,
};
use crate::egui_app::{boundary, feeds_page, fields, geo_page, layout, params_page, tilt_pick_row};
use crate::state::State;

use super::mill_tabs::Focus;
use super::table::{self, GroupId, Rows};
use super::{INDEX_ON_AXIS_TAB, bodies, header};

/// Search and review must be able to unfold a section before its first
/// row can take the scroll. The same persistent key drives the disclosure.
fn reveal(ui: &Ui, title: &str) {
    if layout::field_find::pending(ui.ctx()).is_some() {
        let id = layout::group_id(ui, title);
        ui.data_mut(|d| d.insert_persisted(id, true));
    }
}

fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    reveal(ui, title);
    layout::group(ui, title, None, add);
}

pub(super) fn draw(ui: &mut Ui, state: &mut State, focus: Focus, rows: &Rows<'_>) {
    let kind = state.op_ui.params.kind();
    let sec = focus.section;
    layout::card(ui, |ui| {
        if focus.tab == MillTab::Axis {
            axis(ui, state);
            return;
        }
        if focus.tab == MillTab::Tool {
            if kind.info().mounts_tool() {
                section(ui, "Tool", |ui| {
                    header::mill_tool(ui, state, rows.live.is_some())
                });
            }
            section(ui, "Feed & Speed", |ui| {
                let cutter = rows
                    .live
                    .and_then(|op| feeds_page::operation_speeds(ui, state, rows.target, op));
                params_page::params_fields(ui, state, SEC_FEEDS);
                if let Some(tool) = cutter {
                    feeds_page::op_chip_load_rows(ui, state, &tool);
                }
                header::coolant_row(ui, state, rows.live);
            });
            if let Some(op) = rows.live {
                feeds_page::shared_group(ui, state, rows.target, op);
            }
            return;
        }
        let Some(group) = table::page_of(kind).and_then(|p| p.group(sec)) else {
            native_section(ui, state, sec, rows);
            return;
        };
        match group.id {
            // These pages already contain Entry and Linking sections.
            // Keep their independent disclosures, without a second Linking header.
            GroupId::Leads if kind != OpType::Contour => (group.rows)(ui, state, rows),
            GroupId::Heights => {
                // Preserve all original height readers, marks and warnings.
                let info = UiStackInfo::default().with_tag(INDEX_ON_AXIS_TAB);
                ui.scope_builder(UiBuilder::new().ui_stack_info(info), |ui| {
                    reveal(ui, crate::egui_app::heights_page::LEVELS);
                    (group.rows)(ui, state, rows);
                });
            }
            _ => {
                let title = match focus.tab {
                    MillTab::Geometry if kind == OpType::Drill => "Hole Selection",
                    MillTab::Linking => "Linking",
                    MillTab::Cycle => "Cycle",
                    _ => group.id.title(),
                };
                section(ui, title, |ui| (group.rows)(ui, state, rows));
            }
        }
    });
}

/// Reads and edits the actual optional indexing plane, never a synthetic
/// multi-axis switch. Changing this tab alone cannot create a tilt.
fn axis(ui: &mut Ui, state: &mut State) {
    let u = state.units();
    let tilted = state.op_ui.params.tilt().is_some();
    section(ui, "Machining Type", |ui| {
        layout::prop_row(ui, "Tool orientation", |ui| {
            if ui.available_width() >= 145.0 {
                let (_, icon) = ui.allocate_space(egui::Vec2::splat(18.0));
                crate::egui_app::milling::glyphs::paint(
                    ui,
                    icon,
                    if tilted { "axis" } else { "tool" },
                );
            }
            layout::readout(
                ui,
                if tilted {
                    "Indexed (3+2)"
                } else {
                    "Setup axis (3-axis)"
                },
            );
        });
    });
    tilt_pick_row::hand_in(ui, state);
    if let Some(slot) = state.op_ui.params.tilt_slot() {
        const TITLE: &str = "Tilted plane (3+2)";
        reveal(ui, TITLE);
        let top = ui.cursor().left_top();
        fields::orientation_editor(ui, u, slot);
        let rect = egui::Rect::from_min_size(
            top,
            egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
        );
        if layout::field_find::take(ui.ctx(), TITLE) {
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
        }
        layout::field_mark::paint(ui, TITLE, rect);
        if !layout::group_body_shown(ui, TITLE, slot.is_some(), true) {
            crate::tilt_face_pick::stop(state);
            return;
        }
    }
    tilt_pick_row::take_click(ui, state);
}

/// Rotary, multi-axis and probing operations have their own section guards
/// in params_page. Keep the full Selection block, including the origin
/// actions these kinds already expose, and the boundary and pick controls.
fn native_section(ui: &mut Ui, state: &mut State, sec: usize, rows: &Rows<'_>) {
    let kind = state.op_ui.params.kind();
    match sec {
        SEC_GEO => {
            section(ui, "Geometry", |ui| {
                header::link_rows(ui, state, rows.target, rows.live)
            });
            if kind == OpType::Probe {
                section(ui, "Probe", |ui| params_page::params_fields(ui, state, sec));
            }
            crate::frame_cost::time("ui/properties.op.picks", || {
                geo_page::pick_block(ui, state, rows.target, rows.setup, rows.pal)
            });
            if kind != OpType::Probe {
                params_page::params_fields(ui, state, sec);
            }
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
            section(ui, title, |ui| params_page::params_fields(ui, state, sec));
        }
        _ => params_page::params_fields(ui, state, sec),
    }
}
