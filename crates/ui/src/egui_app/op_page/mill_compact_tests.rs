//! Structural checks for real operation drafts inside the private milling
//! editor. Gate map: ui::egui_app::op_page, ui::egui_app::milling,
//! ui::op_draft, ui::tilt_face_pick.

use super::*;
use crate::egui_app::op_page::{CHOOSE, MENU_NAME, mill_target, mill_title};
use crate::state::{CommandKind, ToolUse};

fn floating_contour() -> Page {
    let mut state = State::new();
    world::seed(&mut state);
    editor_in(state, true)
}

fn click(h: &mut Page, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_steps(5);
}

#[test]
fn tool_groups_show_operation_feeds_and_open_the_real_library() {
    let mut h = editor_in(opened(pocket(Entry3D::Plunge)), true);
    let history = h.state().history.done_len();
    assert!(mill_target(h.state(), "Op"));
    assert!(!mill_target(h.state(), "not an operation"));
    let title = mill_title(h.state(), "Op");
    assert!(
        title.contains("POCKET") && title.ends_with(" : OP"),
        "{title}"
    );
    select(&mut h, "Tool tab");
    for label in [
        "Feed & Speed",
        "Operation spindle speed",
        "Feed",
        "Plunge feed",
        "Coolant",
        "Shared tool and material",
        MENU_NAME,
    ] {
        assert!(h.query_all_by_label(label).next().is_some(), "{label}");
    }
    assert!(h.query_all_by_label("Tool material").next().is_none());
    click(&mut h, "Shared tool and material");
    assert!(h.query_all_by_label("Tool material").next().is_some());
    click(&mut h, CHOOSE);
    assert!(
        matches!(h.state().tool_library.as_ref().and_then(|d| d.target.as_ref()), Some(ToolUse::Operation(name)) if name == "Op")
    );
    assert_eq!(h.state().history.done_len(), history);
    assert!(!h.state().has_page_edits());
}

#[test]
fn indexed_orientation_is_one_real_draft_and_cancel_is_recoverable() {
    let mut h = floating_contour();
    let history = h.state().history.done_len();
    assert!(h.state().op_ui.params.tilt().is_none());
    select(&mut h, "Tool Orientation tab");
    h.get_by_role_and_label(Role::CheckBox, "Use Tilted plane (3+2)")
        .click();
    h.run_steps(4);
    assert!(h.state().op_ui.params.tilt().is_some());
    for field in ["Tool axis A", "Tool axis B", "Plane origin Z"] {
        assert!(h.query_all_by_label(field).next().is_some(), "{field}");
    }
    click(&mut h, "Pick a face");
    assert!(crate::tilt_face_pick::collecting(h.state()));
    select(&mut h, "Heights tab");
    assert!(!crate::tilt_face_pick::collecting(h.state()));
    assert!(h.query_all_by_label("Tool axis A").next().is_none());
    for label in [
        "Clearance Height",
        "Top Height",
        "Bottom Height",
        "Retract Height",
        "From",
    ] {
        assert!(h.query_all_by_label(label).next().is_some(), "{label}");
    }
    assert!(
        h.query_by_label("Unapplied edits in Tool Orientation")
            .is_some()
    );
    click(&mut h, "Cancel");
    assert_eq!(h.state().open_operation(), None);
    assert_eq!(h.state().history.done_len(), history);
    assert!(h.state_mut().undo_discard());
    h.run_steps(3);
    assert_eq!(h.state().open_operation(), Some("Contour1"));
    assert!(h.state().op_ui.params.tilt().is_some());
    assert!(h.state().has_page_edits());
    assert_eq!(h.state().history.done_len(), history);
}

#[test]
fn ok_applies_the_pending_operation_edit_once_and_undo_restores_the_document() {
    let mut h = floating_contour();
    let before = stored(h.state());
    let history = h.state().history.done_len();
    if let OpParams::Contour { stock_to_leave, .. } = &mut h.state_mut().op_ui.params {
        *stock_to_leave = 0.7;
    }
    h.run_steps(2);
    assert_eq!(stored(h.state()), before);
    click(&mut h, "OK");
    assert_eq!(h.state().open_operation(), None);
    assert_eq!(stored(h.state()), 0.7);
    assert_eq!(h.state().history.done_len(), history + 1);
    h.state_mut().pending.push_back(CommandKind::Undo);
    h.run_steps(4);
    assert_eq!(stored(h.state()), before);
}

#[test]
fn refused_probe_tolerance_stays_on_the_results_page_after_ok() {
    let initial = seed_params(OpType::Probe.ordinal());
    let mut h = editor_in(opened_with(initial, "PRB-0400"), true);
    let history = h.state().history.done_len();
    select(&mut h, "Results tab");
    assert!(h.query_by_label("Tool Orientation tab").is_none());
    if let OpParams::Probe { tolerance, .. } = &mut h.state_mut().op_ui.params {
        *tolerance = -1.0;
    }
    h.run_steps(2);
    click(&mut h, "OK");
    assert_eq!(h.state().open_operation(), Some("Op"));
    assert!(h.state().section_shown(SEC_MACHINE));
    assert!(h.state().has_page_edits());
    assert!(h.query_all_by_label("Tolerance").next().is_some());
    assert_eq!(h.state().history.done_len(), history);
}

#[test]
fn drill_cycle_owns_the_native_passes_fields() {
    let params = seed_params(OpType::Drill.ordinal());
    let mut h = editor_in(opened_with(params, "DR-0600"), true);
    assert!(h.query_by_label("Passes tab").is_none());
    assert!(h.query_by_label("Tool Orientation tab").is_none());
    select(&mut h, "Cycle tab");
    assert!(h.state().section_shown(SEC_PASSES));
    assert!(h.query_all_by_label("Dwell at bottom").next().is_some());
    assert!(!h.state().has_page_edits());
}

#[test]
fn height_search_leaves_orientation_and_opens_folded_levels_without_an_edit() {
    let mut h = editor_in(opened(pocket(Entry3D::Plunge)), true);
    select(&mut h, "Heights tab");
    click(&mut h, "Levels");
    assert!(h.query_all_by_label("Stepdown").next().is_none());
    select(&mut h, "Tool Orientation tab");
    let field = op_field_search::FieldRef {
        label: "Stepdown",
        section: SEC_HEIGHTS,
    };
    op_field_search::open_section(h.state_mut(), field);
    op_field_search::request(&h.ctx, field);
    h.run_steps(4);
    assert_eq!(
        h.get_by_role_and_label(Role::Tab, "Heights tab")
            .accesskit_node()
            .is_selected(),
        Some(true)
    );
    assert!(h.query_all_by_label("Stepdown").next().is_some());
    assert!(!h.state().has_page_edits());
}

#[test]
fn opening_probe_results_does_not_convert_an_unsupported_register_to_report_and_stop() {
    let initial = seed_params(OpType::Probe.ordinal());
    let mut h = editor_in(opened_with(initial, "PRB-0400"), true);
    let history = h.state().history.done_len();
    if let OpParams::Probe { set_wcs, .. } = &mut h.state_mut().op_ui.params {
        *set_wcs = Some(54);
    }
    let draft = h.state().op_ui.params.clone();
    select(&mut h, "Results tab");
    assert!(
        h.query_by_label("Probe action  Unsupported result")
            .is_some()
    );
    assert_eq!(h.state().op_ui.params, draft);
    assert_eq!(h.state().history.done_len(), history);
    click(&mut h, "Cancel");
    assert_eq!(h.state().history.done_len(), history);
}

#[test]
fn cancel_discards_the_number_still_being_typed() {
    let mut h = floating_contour();
    let before = stored(h.state());
    let history = h.state().history.done_len();
    select(&mut h, "Passes tab");
    let field = "Stock to leave";
    h.get_by_role_and_label(Role::SpinButton, field).click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    h.get_by_role_and_label(Role::SpinButton, field)
        .type_text("0.7");
    h.run_steps(2);
    click(&mut h, "Cancel");
    assert_eq!(h.state().open_operation(), None);
    assert_eq!(stored(h.state()), before);
    assert_eq!(h.state().history.done_len(), history);
}
