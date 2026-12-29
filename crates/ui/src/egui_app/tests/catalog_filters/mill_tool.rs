//! Provenance: original CamCraft milling tool selection tests using the seeded operation.
//! Gate map: covers ui::egui_app::op_page and ui::egui_app::tool_library_dialog.

use camcraft_app::operation::OpType;
use camcraft_app::units::Unit;
use egui_kittest::kittest::NodeT;

use super::tool_use::{H, press, select};
use super::{Queryable, Role, shell_harness};
use crate::egui_app::op_page::CHOOSE;
use crate::egui_app::op_tabs::SEC_FEEDS;
use crate::state::{CommandKind, ToolUse, UiTarget};

const ORIGINAL: &str = "EM-0600-4FL";

fn page() -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    let state = &mut h.state_mut().state;
    state.session_prefs.library.tabbed_milling = Some(true);
    crate::actions::target(state, UiTarget::Operation("Contour1".into()));
    state.op_groups.show_only(OpType::Contour, SEC_FEEDS);
    state.op_tab = SEC_FEEDS;
    h.run_steps(4);
    h
}

fn shows(h: &H, words: &str) -> bool {
    h.query_all_by_label_contains(words).next().is_some()
}

#[test]
fn cutter_card_and_library_follow_the_draft_until_apply() {
    let mut h = page();
    let state = &h.state().state;
    let original =
        camcraft_app::tool_numbers::number_of(&state.world, ORIGINAL).expect("assigned number");
    let title = format!("T{original:02} · End mill");
    assert!(shows(&h, &title));
    assert!(shows(&h, "Ø 6 mm · 4 flutes · Carbide"));
    assert_eq!(h.query_all_by_label(CHOOSE).count(), 1);
    let done = state.history.done_len();
    press(&mut h, CHOOSE);
    assert_eq!(
        h.state()
            .state
            .tool_library
            .as_ref()
            .and_then(|v| v.target.clone()),
        Some(ToolUse::Operation("Contour1".into()))
    );
    select(&mut h, "EM-1000-4FL");
    assert!(shows(&h, &format!("{title} · Ø 6 mm")));
    assert!(shows(&h, "End mill · Ø 10 mm"));
    assert_eq!(h.state().state.op_ui.tool, ORIGINAL);
    assert_eq!(h.state().state.history.done_len(), done);
    press(&mut h, "Use for Contour1");
    let state = &h.state().state;
    assert_eq!(state.op_ui.tool, "EM-1000-4FL");
    assert_eq!(
        state.history.done_len(),
        done + 1,
        "one step to add the tool"
    );
    let op = camcraft_app::model::find_by_name(&state.world, "Contour1")
        .and_then(|e| camcraft_app::model::operation_of(&state.world, &e))
        .expect("seeded operation");
    assert_eq!(op.tool, ORIGINAL, "the operation waits for Apply");
    assert!(shows(&h, "Ø 10 mm · 4 flutes"));
    press(&mut h, CHOOSE);
    assert!(shows(&h, "End mill · Ø 10 mm"), "Current follows the draft");
}

#[test]
fn empty_and_missing_cutter_never_adopt_the_first_document_tool() {
    let mut h = page();
    let before = h.state().state.history.done_len();
    for (name, words) in [
        ("", "No tool assigned"),
        ("absent", "Missing tool · absent"),
    ] {
        h.state_mut().state.op_ui.tool = name.to_owned();
        h.run_steps(3);
        assert!(shows(&h, words));
        assert_eq!(h.state().state.op_ui.tool, name);
        assert_eq!(h.state().state.history.done_len(), before);
        assert_eq!(h.query_all_by_label(CHOOSE).count(), 1);
    }
}

#[test]
fn comparison_keeps_incompatible_choices_blocked_and_respects_inches() {
    let mut h = page();
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::SetUnits(Unit::Inches));
    h.run_steps(3);
    assert!(shows(&h, "Ø 0.2362 in · 4 flutes"));
    press(&mut h, CHOOSE);
    h.state_mut()
        .state
        .tool_library
        .as_mut()
        .expect("tool picker")
        .shelf
        .fits = false;
    select(&mut h, "DR-0600");
    assert!(shows(&h, "Drill · Ø 0.2362 in"));
    assert!(
        h.get_by_role_and_label(Role::Button, "Use for Contour1")
            .accesskit_node()
            .is_disabled()
    );
    assert_eq!(h.state().state.op_ui.tool, ORIGINAL);
}

#[test]
fn same_name_comparison_never_borrows_a_number_or_hides_a_diameter_difference() {
    let mut h = page();
    let mut tool = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == ORIGINAL)
        .expect("shipped")
        .1;
    tool.diameter = 6.0000001;
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::ChangeTool {
            name: ORIGINAL.to_owned(),
            tool,
        });
    h.run_steps(3);
    press(&mut h, CHOOSE);
    select(&mut h, ORIGINAL);
    assert!(shows(&h, "End mill · Ø 6.0000001 mm"));
    assert!(
        h.query_all_by_label("End mill · Ø 6 mm · 4 flutes · Carbide")
            .next()
            .is_some(),
        "library copy has no assigned number"
    );
    let before = h.state().state.history.done_len();
    press(&mut h, "Use for Contour1");
    assert!(h.query_all_by_label("Add library tool").next().is_some());
    assert_eq!(h.state().state.history.done_len(), before);
}
