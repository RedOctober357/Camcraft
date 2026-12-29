//! The default dock adapts to a wide mill. Loaded and hand-sized layouts stay under operator control.
use super::*;
use crate::egui_app::op_tabs::SEC_FEEDS;
use crate::egui_app::tool_library_dialog::{model as cutter, preview};
use crate::state::SetupPage;

#[test]
fn hand_sized_panels_win_and_the_cutter_projection_is_reused() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut sh = ShellUi::seeded();
    crate::actions::target(&mut sh.state, UiTarget::Operation("Contour1".into()));
    sh.state.sync_ops_ui();
    sh.state.op_tab = SEC_FEEDS;
    let mut h = tabbed(sh, Vec2::new(1536.0, 940.0));
    h.get_by_role_and_label(Role::Tab, "Tool tab").click();
    h.run_steps(4);
    let count = || (cutter::builds(), preview::projects());
    let before = count();
    assert!(
        before.0 > 0 && before.1 > 0,
        "a model of the assigned cutter"
    );
    h.run_steps(5);
    assert_eq!(
        count(),
        before,
        "still frames keep the cutter and projection"
    );
    // A hand resize must survive both turning off the milling layout
    // and turning it back on. The title remains accessible throughout.
    let width = |h: &Harness<'_, ShellUi>| {
        h.state()
            .dock
            .rect_of(&Tab::Properties)
            .expect("inspector")
            .width()
    };
    let first = width(&h);
    h.state_mut().dock.set_width(&Tab::Properties, first - 60.0);
    h.run_steps(3);
    let manual = width(&h);
    assert!(manual < first);
    for on in [false, true] {
        h.state_mut().state.session_prefs.library.tabbed_milling = Some(on);
        h.run_steps(4);
        assert_eq!(width(&h), manual);
        assert_eq!(
            h.query_by_role_and_label(Role::Tab, "Tool tab").is_some(),
            on
        );
    }
}

#[test]
fn a_proposed_stock_opens_once_and_yields_to_the_operators_tab() {
    proposed_stock_then_machine(UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
}

#[test]
fn a_direct_stock_visit_keeps_the_next_machine_tab_selected() {
    // Enter through the Browser child before the whole-setup page has
    // ever asked its first stock question.
    proposed_stock_then_machine(UiTarget::Stock);
}

fn proposed_stock_then_machine(first: UiTarget) {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut sh = ShellUi::fresh();
    sh.state
        .run(CommandKind::LoadBuiltinMachine("grblHAL 3-axis".into()));
    let model =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/cube.stl");
    sh.state.run(CommandKind::ImportFile(model));
    sh.state.settle();
    assert!(camcraft_app::stock_proposal::of_setup(
        &sh.state.world,
        Some("Setup1")
    ));
    crate::actions::target(&mut sh.state, first);
    let before = sh.state.history.identity();
    let mut h = tabbed(sh, Vec2::new(1280.0, 720.0));
    assert_eq!(
        h.state().state.setup_groups.mill_focus(),
        Some(HomeGroup::Stock)
    );
    h.get_by_role_and_label(Role::Tab, "Machine tab").click();
    h.run_steps(4);
    assert_eq!(
        h.state().state.setup_groups.mill_focus(),
        Some(HomeGroup::Machine)
    );
    assert_eq!(
        h.state().state.pane_target(),
        UiTarget::SetupNode("Setup1".into(), SetupPage::Settings)
    );
    assert!(h.state().state.selected_names().is_empty());
    assert!(h.state().state.machines_pane.window.is_none());
    h.get_by_label("Review Stock").click();
    h.run_steps(3);
    assert_eq!(h.state().state.pane_target(), UiTarget::Stock);
    assert_eq!(before, h.state().state.history.identity());
    assert!(camcraft_app::stock_proposal::of_setup(
        &h.state().state.world,
        Some("Setup1")
    ));
}

#[test]
fn missing_workholding_does_not_steal_machine_after_visiting_setup_tools() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut sh = ShellUi::fresh();
    sh.state
        .run(CommandKind::LoadBuiltinMachine("grblHAL 3-axis".into()));
    assert!(camcraft_app::fixture::tagged(&sh.state.world, Some("Setup1")).is_empty());
    crate::actions::target(
        &mut sh.state,
        UiTarget::SetupNode("Setup1".into(), SetupPage::Tools),
    );
    let before = sh.state.history.identity();
    let mut h = tabbed(sh, Vec2::new(1130.0, 760.0));
    assert_eq!(
        h.state().state.setup_groups.mill_focus(),
        Some(HomeGroup::Tools)
    );
    h.get_by_role_and_label(Role::Tab, "Machine tab").click();
    h.run_steps(4);
    assert_eq!(
        h.state().state.setup_groups.mill_focus(),
        Some(HomeGroup::Machine)
    );
    assert_eq!(before, h.state().state.history.identity());
}
