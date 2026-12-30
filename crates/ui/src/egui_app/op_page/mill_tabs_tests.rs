//! Behavioral tests for the fork's milling editor using CamCraft's existing demo parts.
//! Gate map: covers ui::egui_app::op_page (plan_b, mill_tabs), ui::op_groups, ui::egui_app::milling,
//! ui::egui_app::issues_card (refusal_field).

use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Family, KindInfo, OpParams, OpType, seed_params};
use egui::{Key, Modifiers, accesskit::Role, vec2};
use egui_kittest::kittest::{NodeT, Queryable};

use crate::egui_app::dialog_tests::{face, opened, opened_with, pocket};
use crate::egui_app::issues_card::refusal_field;
use crate::egui_app::op_tabs::{
    SEC_ACCURACY, SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_LEADS, SEC_MACHINE, SEC_PASSES, has_section,
};
use crate::egui_app::panes::op_field_search;
use crate::egui_app::test_harness::Harness;
use crate::egui_app::{fields, pages, theme, world};
use crate::start_exit_pick::{self, StartExitRole};
use crate::state::State;

use super::super::keys;
use super::{caption, strip, table};

#[path = "mill_compact_tests.rs"]
mod compact;

#[path = "mill_probe_tests.rs"]
mod probe;

type Page = Harness<'static, State>;

fn editor(state: State) -> Page {
    editor_in(state, false)
}

fn editor_in(mut state: State, floating: bool) -> Page {
    state.machines_pane.user_dir = Some(None);
    state.session_prefs.library.tabbed_milling = Some(true);
    state.properties_shown = true;
    state.panels_open.properties = true;
    let mut h = Harness::builder()
        .with_size(vec2(if floating { 390.0 } else { 410.0 }, 780.0))
        .build_ui_state(
            move |ui, state: &mut State| {
                state.drain_frame_actions();
                fields::typed_first::install(ui.ctx());
                let esc = keys::before(ui.ctx(), state);
                let pal = theme::current();
                if floating {
                    crate::egui_app::milling::editor(ui, &pal, |ui| {
                        pages::properties(ui, state, &pal)
                    });
                } else {
                    pages::properties(ui, state, &pal);
                }
                keys::after(ui.ctx(), state, esc);
            },
            state,
        );
    h.run_steps(3);
    h
}

fn contour() -> Page {
    let mut state = State::new();
    world::seed(&mut state);
    editor(state)
}

fn select(h: &mut Page, tab: &str) {
    h.get_by_role_and_label(Role::Tab, tab).click();
    h.run_steps(4);
    assert_eq!(
        h.get_by_role_and_label(Role::Tab, tab)
            .accesskit_node()
            .is_selected(),
        Some(true)
    );
}

#[test]
fn each_kind_exposes_only_its_groups_even_in_a_narrow_pane() {
    let mut state = State::new();
    state.session_prefs.library.tabbed_milling = Some(true);
    let mut h = Harness::builder()
        .with_size(vec2(210.0, 310.0))
        .build_ui_state(
            |ui, state: &mut State| {
                let _ = strip(ui, state, None, &theme::current());
            },
            state,
        );
    for info in KindInfo::ALL {
        let kind = info.ty;
        h.state_mut().op_ui.params = seed_params(kind.ordinal());
        h.run_steps(2);
        if info.family() != Family::Mill {
            assert_eq!(h.query_all_by_role(Role::Tab).count(), 0, "{kind:?}");
            continue;
        }
        let mut params = seed_params(kind.ordinal());
        assert_eq!(
            h.query_by_role_and_label(Role::Tab, "Tool Orientation tab")
                .is_some(),
            params.tilt_slot().is_some(),
            "{kind:?} should expose only supported indexing"
        );
        for &id in table::MILLING {
            let name = if kind == OpType::Drill && id == table::GroupId::Passes {
                "Cycle tab".to_owned()
            } else {
                format!("{} tab", caption(id))
            };
            let wanted = has_section(kind, id.section());
            let found = h.query_by_role_and_label(Role::Tab, &name).is_some();
            assert_eq!(found, wanted, "{kind:?} / {name}");
            if wanted {
                select(&mut h, &name);
                assert_eq!(h.state().op_tab, id.section(), "{kind:?} / {name}");
                for &other in table::MILLING {
                    assert_eq!(h.state().section_shown(other.section()), other == id);
                }
            }
        }
        assert_eq!(
            h.query_by_role_and_label(Role::Tab, "All tab").is_some(),
            table::page_of(kind).is_some()
        );
        assert_eq!(
            h.query_by_role_and_label(Role::Tab, "Results tab")
                .is_some(),
            kind == OpType::Probe
        );
    }
    assert!(h.state().pending.is_empty());
}

#[test]
fn a_drill_owned_by_a_lathe_keeps_its_layout_with_the_mill_active() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupMachine};
    let mut state = State::new();
    let w = &state.world;
    for name in ["Setup1", "Setup2"] {
        state
            .history
            .execute(w, CreateSetup::new(w, Some(name), None).expect("setup"));
    }
    state.history.execute(
        w,
        SetSetupMachine::builtin(w, "Setup1", "Lathe").expect("turning setup"),
    );
    state.history.execute(
        w,
        ActivateSetup::new(w, Some("Setup2")).expect("active milling setup"),
    );
    state.session_prefs.library.tabbed_milling = Some(true);
    state.op_ui.params = seed_params(OpType::Drill.ordinal());
    assert!(super::enabled(&state, Some("Setup2")));
    assert!(!super::enabled(&state, Some("Setup1")));
}

#[test]
fn probe_results_show_the_existing_destination_and_tolerance_without_editing_them() {
    let mut params = seed_params(OpType::Probe.ordinal());
    if let OpParams::Probe { set_wcs, .. } = &mut params {
        *set_wcs = Some(5);
    }
    let mut h = editor(opened_with(params, "PRB-0400"));
    let before = h.state().op_ui.params.clone();
    assert!(h.query_all_by_label("Find").next().is_some());
    select(&mut h, "Tool tab");
    for name in ["Seek feed", "Measure feed"] {
        assert!(h.query_all_by_label(name).next().is_some(), "{name}");
    }
    select(&mut h, "Passes tab");
    assert!(h.query_all_by_label("Probe distance").next().is_some());
    select(&mut h, "Results tab");
    assert!(h.state().section_shown(SEC_MACHINE));
    assert!(!h.state().section_shown(SEC_PASSES));
    for name in ["Result", "Tolerance"] {
        assert!(h.query_all_by_label(name).next().is_some(), "{name}");
    }
    assert!(h.query_by_label("Bar feeder").is_none());
    assert_eq!(h.state().op_ui.params, before);
    assert!(!h.state().has_page_edits());
}

#[test]
fn rotary_offset_preserves_radial_levels_passes_and_leads() {
    let mut params = seed_params(OpType::RotaryOffset.ordinal());
    if let OpParams::RotaryOffset { entry, .. } = &mut params {
        *entry = Entry3D::Helix;
    }
    let mut h = editor(opened_with(params, "BN-0600"));
    let before = h.state().op_ui.params.clone();
    for (name, row) in [
        ("Heights tab", "Stepdown (radial)"),
        ("Passes tab", "Strategy"),
        ("Linking tab", "Lead-out"),
    ] {
        select(&mut h, name);
        assert!(h.query_all_by_label(row).next().is_some(), "{row}");
    }
    assert_eq!(h.state().op_ui.params, before);
    assert!(!h.state().has_page_edits());
}

#[test]
fn leave_a_tab_for_the_stack_or_the_classic_layout_without_an_edit() {
    let mut h = editor(opened(pocket(Entry3D::Plunge)));
    let before = h.state().history.done_len();
    assert!(h.state().section_shown(SEC_GEO));
    assert!(h.query_by_label("Tool group").is_none());
    assert!(h.query_by_label("Accuracy tab").is_none());
    select(&mut h, "Tool tab");
    assert!(h.state().section_shown(SEC_FEEDS));
    assert!(!h.state().section_shown(SEC_GEO));
    assert!(h.query_all_by_label("Coolant").next().is_some());
    assert!(h.query_all_by_label("Feed").next().is_some());
    select(&mut h, "All tab");
    for group in [
        "Tool group",
        "Geometry",
        "Heights",
        "Passes",
        "Entry and exit",
    ] {
        assert!(
            h.query_all_by_label(group).next().is_some(),
            "missing {group}"
        );
    }
    select(&mut h, "Linking tab");
    assert!(h.state().section_shown(SEC_LEADS));
    assert!(h.query_by_label("Tool group").is_none());
    h.state_mut().session_prefs.library.tabbed_milling = Some(false);
    h.run_steps(3);
    assert!(h.query_by_label("Tool tab").is_none());
    assert!(h.query_by_label("Tool group").is_some());
    assert_eq!(h.state().history.done_len(), before);
    assert!(!h.state().has_page_edits());
}

#[test]
fn missing_section_falls_back_to_geometry_and_leaving_a_pick_disarms_it() {
    let mut state = opened(face());
    state.op_tab = SEC_ACCURACY;
    let mut h = editor(state);
    assert!(h.state().section_shown(SEC_GEO));
    assert!(h.query_by_label("Linking tab").is_none());
    start_exit_pick::arm(h.state_mut(), StartExitRole::Start);
    h.run_steps(2);
    assert!(start_exit_pick::collecting(h.state()));
    select(&mut h, "Heights tab");
    assert!(h.state().section_shown(SEC_HEIGHTS));
    assert!(!h.state().section_shown(SEC_GEO));
    assert!(h.state().op_ui.start_exit_pick.is_none());
}

#[test]
fn field_search_and_issue_links_show_the_right_tab() {
    let mut h = editor(opened(pocket(Entry3D::Plunge)));
    select(&mut h, "Passes tab");
    let field = op_field_search::FieldRef {
        label: "Stepdown",
        section: SEC_HEIGHTS,
    };
    op_field_search::open_section(h.state_mut(), field);
    op_field_search::request(&h.ctx, field);
    h.run_steps(3);
    assert!(h.state().section_shown(SEC_HEIGHTS));
    assert!(!h.state().section_shown(SEC_PASSES));
    assert!(h.query_all_by_label("Stepdown").next().is_some());

    let mut h = contour();
    select(&mut h, "Accuracy tab");
    assert!(h.state().section_shown(SEC_ACCURACY));
    assert!(h.query_all_by_label("Tolerance").next().is_some());
    let ctx = h.ctx.clone();
    refusal_field::open(h.state_mut(), &ctx, "Contour1", "Side");
    h.run_steps(3);
    assert!(h.state().section_shown(SEC_GEO));
    assert!(h.query_all_by_label("Side").next().is_some());
    select(&mut h, "Passes tab");
    h.get_by_label("Review Geometry").click();
    h.run_steps(3);
    assert!(h.state().section_shown(SEC_GEO));
    assert!(!h.state().has_page_edits());
}

#[test]
fn tool_issues_open_the_chooser_on_both_table_and_native_mill_pages() {
    use crate::egui_app::layout::{field_find, field_mark};

    fn check(mut h: Page) {
        let history = h.state().history.done_len();
        let name = h.state().op_ui.name.clone();
        let ctx = h.ctx.clone();
        select(&mut h, "Passes tab");
        let _ = field_mark::drawn();
        let before = field_find::hits();
        refusal_field::open(h.state_mut(), &ctx, &name, "Tool");
        h.run_steps(4);
        assert!(h.state().section_shown(SEC_FEEDS));
        assert!(!h.state().section_shown(SEC_GEO));
        assert_eq!(field_mark::drawn(), Some("Tool"));
        assert!(field_find::hits() > before);
        select(&mut h, "Geometry tab");
        h.get_by_label("Review Tool").click();
        h.run_steps(4);
        assert!(h.state().section_shown(SEC_FEEDS));
        assert_eq!(field_mark::drawn(), Some("Tool"));
        assert!(!h.state().has_page_edits());
        assert_eq!(h.state().history.done_len(), history);
    }
    check(contour());
    check(editor(opened_with(
        seed_params(OpType::Probe.ordinal()),
        "PRB-0400",
    )));
}

#[test]
fn classic_probe_tool_issue_keeps_the_shared_header_route() {
    let mut h = editor(opened_with(
        seed_params(OpType::Probe.ordinal()),
        "PRB-0400",
    ));
    h.state_mut().session_prefs.library.tabbed_milling = Some(false);
    h.state_mut().op_tab = SEC_HEIGHTS;
    h.run_steps(3);
    let ctx = h.ctx.clone();
    refusal_field::open(h.state_mut(), &ctx, "Op", "Tool");
    h.run_steps(3);
    assert_eq!(h.state().op_tab, SEC_GEO);
    assert!(h.query_by_role_and_label(Role::Tab, "Tool tab").is_none());
    assert!(!h.state().has_page_edits());
}

fn leave(params: &OpParams) -> f64 {
    let OpParams::Contour { stock_to_leave, .. } = params else {
        panic!("expected the seeded contour")
    };
    *stock_to_leave
}

fn stored(state: &State) -> f64 {
    let op = model::find_by_name(&state.world, "Contour1")
        .and_then(|e| model::operation_of(&state.world, &e))
        .expect("the seeded contour");
    leave(&op.params)
}

#[test]
fn switching_while_typing_stages_the_number_until_apply() {
    let mut h = contour();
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
    select(&mut h, "Heights tab");
    assert!(h.state().section_shown(SEC_HEIGHTS));
    assert_eq!(leave(&h.state().op_ui.params), 0.7);
    assert_eq!(stored(h.state()), before);
    assert_eq!(h.state().history.done_len(), history);
    assert!(h.query_by_label("Unapplied edits in Passes").is_some());
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(4);
    assert_eq!(stored(h.state()), 0.7);
    assert_eq!(h.state().history.done_len(), history + 1);
    assert!(!h.state().has_page_edits());
}
