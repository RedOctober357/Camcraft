//! Native milling picker behavior in the real shell. All actions target
//! live labels, across the compact and wide arrangements.
//! Gate map: covers ui::egui_app::tool_library_dialog and ui::state_tool_use.

use super::{Harness, Queryable, Role, ShellUi, Vec2, frame, search, snapshot_guard, tool_use::H};
use crate::egui_app::tool_library_dialog::{model, preview};
use crate::state::{ToolSection, ToolSource, ToolUse, UiTarget};
use egui_kittest::kittest::NodeT;

const CURRENT: &str = "EM-0600-4FL";
const NEXT: &str = "EM-1000-4FL";

fn open(size: Vec2, choose: bool) -> H {
    let mut sh = ShellUi::seeded();
    let state = &mut sh.state;
    state.session_prefs.library.tabbed_milling = Some(true);
    state.session_prefs.library.classic_mill_colors = true;
    if choose {
        crate::actions::target(state, UiTarget::Operation("Contour1".into()));
        state.sync_ops_ui();
        state.choose_tool_for(ToolUse::Operation("Contour1".into()));
    } else {
        state.open_tool_library();
    }
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, sh);
    h.run_steps(5);
    h
}

fn press(h: &mut H, role: Role, name: &str) {
    h.get_by_role_and_label(role, name).scroll_to_me();
    h.run_steps(4);
    h.get_by_role_and_label(role, name).click();
    h.run_steps(4);
}

#[test]
fn filter_and_search_drop_a_hidden_choice_and_do_not_edit_the_draft() {
    let _guard = snapshot_guard();
    let mut h = open(Vec2::new(1280.0, 720.0), true);
    let done = h.state().state.history.done_len();
    press(&mut h, Role::Button, NEXT);
    assert_eq!(
        h.state()
            .state
            .tool_library
            .as_ref()
            .unwrap()
            .shelf
            .library
            .selected
            .as_deref(),
        Some(NEXT)
    );
    press(&mut h, Role::RadioButton, "Hole making");
    assert!(
        h.state()
            .state
            .tool_library
            .as_ref()
            .unwrap()
            .shelf
            .library
            .selected
            .is_none()
    );
    assert!(
        h.get_by_role_and_label(Role::Button, "Use for Contour1")
            .accesskit_node()
            .is_disabled()
    );
    press(&mut h, Role::Button, "Clear filters");
    press(&mut h, Role::CheckBox, "Ball end mill");
    search(&mut h, "0600");
    let view = h.state().state.tool_list.shelf.view();
    assert!(view.row("BN-0600").is_some());
    assert!(view.row("BN-1000").is_none() && view.row(CURRENT).is_none());
    let count = h.state().state.tool_list.shelf.builds;
    h.run_steps(4);
    assert_eq!(h.state().state.tool_list.shelf.builds, count);
    press(&mut h, Role::Button, "Clear filters");
    assert!(
        h.state()
            .state
            .tool_list
            .shelf
            .view()
            .row(CURRENT)
            .is_some()
    );
    assert_eq!(h.state().state.op_ui.tool, CURRENT);
    assert_eq!(h.state().state.history.done_len(), done);
}

#[test]
fn info_uses_the_stored_document_tool_and_the_data_pencil_opens_its_editor() {
    let _guard = snapshot_guard();
    let mut h = open(Vec2::new(1536.0, 940.0), false);
    let done = h.state().state.history.done_len();
    let number = camcraft_app::tool_numbers::number_of(&h.state().state.world, CURRENT)
        .expect("number assigned to the seeded document cutter");
    press(&mut h, Role::Button, "Sort by No.");
    assert!(h.query_all_by_label(&format!("T{number}")).next().is_some());
    press(&mut h, Role::Button, CURRENT);
    press(&mut h, Role::Tab, "Info");
    assert!(model::last_card().is_some());
    assert!(h.query_all_by_label("Shaft diameter").next().is_some());
    let before = (model::builds(), preview::projects());
    h.run_steps(5);
    assert_eq!((model::builds(), preview::projects()), before);
    press(&mut h, Role::Button, "Edit cutting data");
    let v = h.state().state.tool_library.as_ref().unwrap();
    assert_eq!(v.open_tool(), Some(CURRENT));
    assert!(
        v.editor
            .as_ref()
            .unwrap()
            .face
            .is_open(ToolSection::Cutting)
    );
    assert_eq!(h.state().state.history.done_len(), done);
}

#[test]
fn narrow_library_keeps_all_panes_and_switches_back_to_the_classic_view() {
    let _guard = snapshot_guard();
    let mut h = open(Vec2::new(810.0, 660.0), false);
    press(&mut h, Role::Tab, "Libraries");
    press(&mut h, Role::Button, "All tools");
    assert_eq!(
        h.state().state.tool_library.as_ref().unwrap().source,
        ToolSource::Catalog
    );
    press(&mut h, Role::Button, CURRENT);
    press(&mut h, Role::Tab, "Details");
    press(&mut h, Role::Tab, "Info");
    assert!(h.query_all_by_label("Shaft diameter").next().is_some());
    h.state_mut().state.session_prefs.library.tabbed_milling = Some(false);
    h.run_steps(4);
    assert!(h.query_by_role_and_label(Role::Tab, "Filters").is_none());
    assert!(
        h.query_by_role_and_label(Role::Tab, "This document")
            .is_some()
    );
}

#[test]
fn a_project_only_draft_opens_its_own_record_and_display_units_are_local() {
    let _guard = snapshot_guard();
    let mut h = open(Vec2::new(1536.0, 940.0), true);
    let custom = "Shop cutter 47";
    let state = &mut h.state_mut().state;
    state.close_tool_library();
    let tool = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(name, _)| *name == CURRENT)
        .expect("catalog tool")
        .1;
    state.pending.push_back(crate::state::CommandKind::AddTool {
        name: custom.to_owned(),
        tool,
    });
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    let before = state.history.done_len();
    let unit = state.units();
    state.op_ui.tool = custom.to_owned();
    state.choose_tool_for(ToolUse::Operation("Contour1".into()));
    h.run_steps(4);
    let view = h.state().state.tool_library.as_ref().unwrap();
    assert_eq!(view.source, ToolSource::Document);
    assert_eq!(view.shelf.document.selected.as_deref(), Some(custom));
    press(&mut h, Role::Button, "Unit");
    press(&mut h, Role::RadioButton, "Inches");
    assert!(h.query_all_by_label("0.2362 in").next().is_some());
    assert_eq!(h.state().state.units(), unit);
    assert_eq!(h.state().state.history.done_len(), before);
}
