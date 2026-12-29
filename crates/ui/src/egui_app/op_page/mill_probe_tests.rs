//! Probe draft navigation tests for the fork, using CamCraft's local probe fixture.
//! Gate map: covers ui::op_draft (names), ui::egui_app::op_page (mill_tabs),
//! ui::egui_app::layout (field_mark, field_find).
// Modified for RedOctober357/Camcraft to support the tabbed milling workspace.
use super::*;
use crate::egui_app::layout::{field_find, field_mark};
use crate::state::CommandKind;

fn probe() -> Page {
    let mut params = seed_params(OpType::Probe.ordinal());
    if let OpParams::Probe {
        set_wcs, tolerance, ..
    } = &mut params
    {
        *set_wcs = Some(0);
        *tolerance = 0.5;
    }
    editor(opened_with(params, "PRB-0400"))
}

fn result(state: &State) -> (Option<u8>, f64) {
    let op = model::find_by_name(&state.world, "Op")
        .and_then(|e| model::operation_of(&state.world, &e))
        .expect("the probe operation");
    let OpParams::Probe {
        set_wcs, tolerance, ..
    } = op.params
    else {
        panic!("expected a probe")
    };
    (set_wcs, tolerance)
}

fn apply(h: &mut Page) {
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(5);
}

#[test]
fn offset_and_tolerance_share_one_results_notice_and_one_undo() {
    let mut h = probe();
    let history = h.state().history.done_len();
    select(&mut h, "Results tab");
    if let OpParams::Probe {
        set_wcs, tolerance, ..
    } = &mut h.state_mut().op_ui.params
    {
        *set_wcs = Some(5);
        *tolerance = 0.125;
    }
    h.run_steps(2);
    assert!(h.query_by_label("Probe action  Set G59").is_some());
    assert!(
        h.query_all_by_label_contains("Setup offset")
            .next()
            .is_some()
    );
    let edits = h.state().page_edits();
    assert_eq!(edits.len(), 2);
    for name in ["Result", "Tolerance"] {
        assert!(
            edits
                .iter()
                .any(|m| m.label == Some(name) && m.section == Some(SEC_MACHINE))
        );
    }
    select(&mut h, "Passes tab");
    assert!(h.query_by_label("Unapplied edits in Results").is_some());
    assert_eq!(result(h.state()), (Some(0), 0.5));
    assert_eq!(h.state().history.done_len(), history);
    apply(&mut h);
    assert_eq!(result(h.state()), (Some(5), 0.125));
    assert_eq!(h.state().history.done_len(), history + 1);
    assert!(!h.state().has_page_edits());
    h.state_mut().pending.push_back(CommandKind::Undo);
    h.run_steps(4);
    assert_eq!(result(h.state()), (Some(0), 0.5));
    assert_eq!(h.state().history.done_len(), history);
}

#[test]
fn refused_tolerance_and_review_reveal_the_results_row() {
    let mut h = probe();
    let history = h.state().history.done_len();
    select(&mut h, "Passes tab");
    if let OpParams::Probe { tolerance, .. } = &mut h.state_mut().op_ui.params {
        *tolerance = -1.0;
    }
    h.run_steps(2);
    let _ = field_mark::drawn();
    apply(&mut h);
    assert!(h.state().section_shown(SEC_MACHINE));
    assert_eq!(field_mark::drawn(), Some("Tolerance"));
    assert_eq!(h.state().history.done_len(), history);
    assert_eq!(result(h.state()), (Some(0), 0.5));
    select(&mut h, "Tool tab");
    let hits = field_find::hits();
    let _ = field_mark::drawn();
    h.get_by_label("Review Results").click();
    h.run_steps(4);
    assert!(h.state().section_shown(SEC_MACHINE));
    assert!(
        field_find::hits() > hits,
        "the marked row took the scroll request"
    );
    assert_eq!(field_mark::drawn(), Some("Tolerance"));
    // Review gives the numeric editor the caret. Correct its text, so the
    // editor's pending value and the draft agree when Apply takes the focus.
    h.get_by_role_and_label(Role::SpinButton, "Tolerance")
        .click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    h.get_by_role_and_label(Role::SpinButton, "Tolerance")
        .type_text("0.125");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
    let OpParams::Probe { tolerance, .. } = &h.state().op_ui.params else {
        panic!("expected a probe")
    };
    assert_eq!(*tolerance, 0.125);
    assert_eq!(result(h.state()), (Some(0), 0.5));
    assert_eq!(h.state().history.done_len(), history);
    apply(&mut h);
    assert_eq!(
        result(h.state()),
        (Some(0), 0.125),
        "{}",
        h.state().status.as_str()
    );
    assert_eq!(h.state().history.done_len(), history + 1);
    assert!(!h.state().has_page_edits());
}

#[test]
fn feeds_and_motion_have_rows_but_multi_coordinate_fields_stay_unmapped() {
    let mut h = probe();
    if let OpParams::Probe {
        fast_feed,
        slow_feed,
        overtravel,
        target,
        ..
    } = &mut h.state_mut().op_ui.params
    {
        *fast_feed += 5.0;
        *slow_feed += 1.0;
        *overtravel += 0.25;
        target[0] += 1.0;
    }
    let edits = h.state().page_edits();
    for (name, section) in [
        ("Seek feed", SEC_FEEDS),
        ("Measure feed", SEC_FEEDS),
        ("Probe distance", SEC_PASSES),
    ] {
        assert!(
            edits
                .iter()
                .any(|m| m.label == Some(name) && m.section == Some(section)),
            "{name}"
        );
    }
    assert!(
        edits
            .iter()
            .any(|m| m.label.is_none() && m.section.is_none())
    );
    select(&mut h, "Results tab");
    assert!(
        h.query_by_label("Unapplied edits in Tool, Passes")
            .is_some()
    );
}

#[test]
fn rotary_tolerance_still_belongs_to_passes() {
    let mut h = editor(opened_with(
        seed_params(OpType::RotaryOffset.ordinal()),
        "BN-0600",
    ));
    if let OpParams::RotaryOffset { tolerance, .. } = &mut h.state_mut().op_ui.params {
        *tolerance += 0.125;
    }
    let edits = h.state().page_edits();
    assert!(
        edits
            .iter()
            .any(|m| m.label == Some("Tolerance") && m.section == Some(SEC_PASSES))
    );
    select(&mut h, "Tool tab");
    assert!(h.query_by_label("Unapplied edits in Passes").is_some());
}
