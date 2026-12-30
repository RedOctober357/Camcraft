//! Regression coverage for the desktop milling layout, using the real shell
//! and command queue and the built-in CamCraft test document.

use super::*;
use crate::egui_app::op_tabs::{SEC_FEEDS, SEC_GEO, SEC_HEIGHTS};
use crate::viewport::ProjectionMode;

fn contour() -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::seeded();
    crate::actions::target(&mut sh.state, UiTarget::Operation("Contour1".into()));
    sh.state.sync_ops_ui();
    sh.state.op_tab = SEC_FEEDS;
    tabbed(sh, Vec2::new(1536.0, 940.0))
}

#[test]
fn floating_headers_restore_the_native_editors_without_mutating_the_job() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut h = contour();
    let before = h.state().state.history.identity();
    let width = |h: &Harness<'_, ShellUi>| h.state().dock.rect_of(&Tab::Viewport).unwrap().width();
    let open = width(&h);
    for (tab, label) in [(Tab::Browser, "Browser"), (Tab::Properties, "Properties")] {
        h.get_by_role_and_label(Role::Button, &format!("Collapse {label}"))
            .click();
        h.run_steps(4);
        assert!(h.state().dock.is_folded(&tab));
        assert!(width(&h) > open);
        h.get_by_role_and_label(Role::Button, &format!("Expand {label}"))
            .click();
        h.run_steps(4);
        assert!(h.state().dock.is_shown(&tab));
        assert_eq!(width(&h), open);
    }
    h.get_by_role_and_label(Role::Tab, "Tool tab");
    assert_eq!(h.state().state.history.identity(), before);
}

#[test]
fn browser_folders_and_named_views_are_only_view_state() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut h = contour();
    let before = h.state().state.history.identity();
    let row = "Browser: Contour1";
    h.get_by_label(row);
    h.get_by_role_and_label(Role::Button, "Setups").click();
    h.run_steps(3);
    assert!(h.query_by_label(row).is_none());
    h.get_by_role_and_label(Role::Button, "Setups").click();
    h.run_steps(3);
    h.get_by_label(row);
    h.get_by_role_and_label(Role::Button, "Named Views").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Isometric").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "CAM Root").click();
    h.run_steps(3);
    assert!(h.query_by_label(row).is_none());
    assert_eq!(h.state().state.history.identity(), before);
}

#[test]
fn the_view_defaults_are_reversible_and_manual_choices_stick() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut h = contour();
    let state = &mut h.state_mut().state;
    assert!(!state.show_grid);
    assert_eq!(state.cam.projection, ProjectionMode::Orthographic);
    assert!(milling::view::surface(state)[3] > 0.0);
    state.show_grid = true;
    state.cam.projection = ProjectionMode::Perspective;
    h.run_steps(3);
    assert!(h.state().state.show_grid);
    assert_eq!(h.state().state.cam.projection, ProjectionMode::Perspective);
    h.state_mut().state.session_prefs.library.tabbed_milling = Some(false);
    h.run_steps(3);
    assert!(h.state().state.show_grid);
    assert_eq!(h.state().state.cam.projection, ProjectionMode::Perspective);
    assert_eq!(milling::view::surface(&h.state().state), [0.0; 4]);
    assert!(h.query_by_label("CAM Root").is_none());
}

#[test]
fn picks_and_height_guides_follow_the_visible_operation_controls() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut h = contour();
    for (label, section, sources, planes) in [
        ("Geometry tab", SEC_GEO, true, false),
        ("Heights tab", SEC_HEIGHTS, true, true),
        ("Tool tab", SEC_FEEDS, false, false),
    ] {
        h.get_by_role_and_label(Role::Tab, label).click_accesskit();
        h.run_steps(4);
        let state = &h.state().state;
        assert_eq!(state.op_tab, section);
        assert_eq!(
            milling::view::show_source(state, "Contour1"),
            sources,
            "{label}"
        );
        assert_eq!(
            crate::interact_heights::operation_shown(state),
            planes,
            "{label}"
        );
    }
}

#[test]
fn closing_the_work_coordinate_section_disarms_the_box_picker() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut sh = ShellUi::seeded();
    crate::actions::target(&mut sh.state, UiTarget::Wcs);
    let mut h = tabbed(sh, Vec2::new(1536.0, 940.0));
    let before = h.state().state.history.identity();
    h.get_by_label("Box Point").click();
    h.run_steps(3);
    assert!(h.state().state.wcs_ui.pick_anchor);
    h.get_by_role_and_label(Role::Button, "Work Coordinate System (WCS)")
        .click();
    h.run_steps(3);
    assert!(!h.state().state.wcs_ui.pick_anchor);
    assert!(h.query_by_label("Box Point").is_none());
    assert_eq!(h.state().state.history.identity(), before);
}

#[test]
fn switching_to_turning_and_back_restores_the_right_workspace() {
    use crate::view_frame::ViewFrame;
    use camcraft_app::machine::Machine;
    use camcraft_app::testkit;
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut h = tabbed(ShellUi::blank(), Vec2::new(1440.0, 900.0));
    let before = h.state().state.history.identity();
    assert!(milling::enabled(&h.state().state));
    assert!(h.query_by_label("CAM Root").is_some());
    let lathe = Machine {
        model: "Lathe".to_string(),
        kind: Some("lathe".into()),
        ..Machine::default()
    };
    testkit::machine(&h.state().state.world, "test-lathe.mch", Some(&lathe));
    h.run_steps(5);
    let state = &h.state().state;
    assert_eq!(state.session_prefs.library.tabbed_milling, Some(true));
    assert_eq!(state.cam.frame, ViewFrame::Lathe);
    assert!(!milling::enabled(state));
    assert_eq!(milling::view::surface(state), [0.0; 4]);
    assert_eq!(theme::current(), theme::Tokens::DARK);
    assert!(h.query_by_label("CAM Root").is_none());
    testkit::machine(&state.world, "test-mill.mch", Some(&Machine::default()));
    h.run_steps(5);
    assert!(milling::enabled(&h.state().state));
    assert_eq!(h.state().state.cam.frame, ViewFrame::Mill);
    assert!(h.query_by_label("CAM Root").is_some());
    assert_eq!(h.state().state.history.identity(), before);
}

// The desktop's default is tabbed even when the user has since turned it
// off. Hosts without desktop_defaults leave this preference absent.
#[test]
fn appearance_reset_respects_the_host_and_the_saved_choice_until_ok() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let dir = std::env::temp_dir().join(format!("mill-reset-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("test folder");
    let path = dir.join(prefs::FILE_NAME);
    for (initial, after) in [(None, None), (Some(false), Some(true))] {
        let mut p = prefs::ViewPrefs::default();
        p.library.tabbed_milling = initial;
        p.library.classic_mill_colors = true;
        prefs::save(&path, &p).expect("initial preferences");
        let mut h = settings_window::open_on(&dir, settings::Section::Appearance);
        settings_window::press(&mut h, settings::RESET);
        let library = &h.state().state.session_prefs.library;
        assert_eq!(library.tabbed_milling, after);
        assert!(!library.classic_mill_colors);
        let saved = prefs::load(&path).0.library;
        assert_eq!(saved.tabbed_milling, initial);
        assert!(saved.classic_mill_colors);
        settings_window::press(&mut h, settings::OK);
        assert!(!h.state().state.settings.open);
        let saved = prefs::load(&path).0.library;
        assert_eq!(saved.tabbed_milling, after);
        assert!(!saved.classic_mill_colors);
    }
    let _ = std::fs::remove_dir_all(dir);
}
