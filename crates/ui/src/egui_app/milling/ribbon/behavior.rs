//! Exercise the actual milling controls and the underlying CamCraft command queue.
//! Gate map: covers ui::egui_app::milling::ribbon.

use super::{actions::Action, groups};
use crate::egui_app::{
    panes::{Cmd, RowFacts},
    test_harness::Harness,
};
use crate::state::{CommandKind, State, UiTarget};
use camcraft_app::{
    machine::Kind,
    operation::{KindInfo, OpType, Section},
};
use egui::{Ui, accesskit::Role, vec2};
use egui_kittest::kittest::{NodeT, Queryable};

fn harness(width: f32, state: State) -> Harness<'static, State> {
    Harness::builder()
        .with_size(vec2(width, 640.0))
        .build_ui_state(
            |ui: &mut Ui, state: &mut State| {
                egui::Panel::top("test-milling")
                    .frame(egui::Frame::NONE)
                    .exact_size(85.0)
                    .show(ui, |ui| super::show(ui, state));
            },
            state,
        )
}

#[test]
fn still_frames_reuse_the_plan_and_a_pin_rebuilds_it_once() {
    let mut h = harness(1366.0, State::new());
    let fits = |h: &Harness<'static, State>| {
        h.ctx
            .data(|d| d.get_temp::<u64>(egui::Id::unique(super::layout::FITS)))
            .unwrap_or(0)
    };
    h.run_steps(3);
    let before = fits(&h);
    assert!(before > 0);
    h.run_steps(3);
    assert_eq!(fits(&h), before);
    h.get_by_role_and_label(Role::Button, "Face")
        .click_secondary();
    h.run_steps(4);
    assert_eq!(fits(&h), before + 1);
}

#[test]
fn popup_reaches_stock_and_escape_dismisses_strategies() {
    let mut h = harness(1366.0, State::new());
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "2D").click();
    h.run_steps(4);
    assert!(
        h.query_by_role_and_label(Role::MenuItem, "2D Pocket")
            .is_some()
    );
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(
        h.query_by_role_and_label(Role::MenuItem, "2D Pocket")
            .is_none()
    );
    h.get_by_role_and_label(Role::Button, "SETUP").click();
    h.run_steps(4);
    h.get_by_role_and_label(Role::MenuItem, "Stock").click();
    h.run_steps(3);
    assert_eq!(h.state().ui_target, UiTarget::Stock);
}

#[test]
fn right_click_a_strategy_to_pin_it_on_the_strip_and_unpin_it_there() {
    let mut h = harness(1366.0, State::new());
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "2D").click();
    h.run_steps(4);
    h.get_by_role_and_label(Role::MenuItem, "2D Pocket")
        .click_secondary();
    h.run_steps(4);
    assert_eq!(camcraft_app::ribbon::pinned_of(&h.state().world).len(), 1);
    h.get_by_role_and_label(Role::Button, "2D Pocket")
        .click_secondary();
    h.run_steps(3);
    assert!(camcraft_app::ribbon::pinned_of(&h.state().world).is_empty());
}

#[test]
fn face_routes_to_stock_then_queues_the_actual_operation() {
    let mut state = State::new();
    let (name, tool) = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .expect("catalog end mill");
    state.pending.push_back(CommandKind::AddTool {
        name: name.to_owned(),
        tool,
    });
    state.drain_actions();
    let mut h = harness(1920.0, state);
    h.run_steps(3);
    let face = h.get_by_role_and_label(Role::Button, "Face");
    assert!(face.accesskit_node().is_disabled());
    face.click();
    h.run_steps(3);
    assert_eq!(h.state().ui_target, UiTarget::Stock);
    assert!(h.state().status.contains("set up stock first"));
    assert!(
        !h.state()
            .pending
            .iter()
            .any(|cmd| matches!(cmd, CommandKind::CreateOperation { .. }))
    );
    h.state_mut().pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box {
            dx: 60.0,
            dy: 60.0,
            dz: 20.0,
        },
        pos: [0.0; 3],
        yaw_deg: 0.0,
    });
    h.state_mut().drain_actions();
    h.run_steps(3);
    let face = h.get_by_role_and_label(Role::Button, "Face");
    assert!(!face.accesskit_node().is_disabled());
    face.click();
    h.run_steps(3);
    assert!(h.state().pending.iter().any(|cmd| matches!(
        cmd, CommandKind::CreateOperation { name, tool, .. } if name == "Face1" && tool == "EM-0400-2FL"
    )));
    h.state_mut().drain_actions();
    assert!(camcraft_app::model::find_by_name(&h.state().world, "Face1").is_some());
}

#[test]
fn select_through_and_search_are_live_on_the_expanded_ribbon() {
    let mut h = harness(1600.0, State::new());
    h.run_steps(3);
    let before = h.state().pick_through;
    h.get_by_role_and_label(Role::Button, "Select through")
        .click();
    h.run_steps(3);
    assert_ne!(h.state().pick_through, before);
    h.key_press(egui::Key::S);
    h.run_steps(3);
    assert!(h.state().ribbon_view.search_open);
}

#[test]
fn each_size_preserves_the_registry_and_respects_pins_and_rotary() {
    let pocket = KindInfo::ALL
        .iter()
        .position(|k| k.ty == OpType::Pocket)
        .expect("2D pocket");
    for rotary in [true, false] {
        let facts = RowFacts {
            families: crate::ribbon_tabs::families(Kind::Mill, rotary, &[pocket]),
            setup: None,
            setups: 2,
        };
        for space in [1800.0, 1220.0, 900.0, 660.0, 425.0, 200.0] {
            let mut plan = groups::groups(&facts, &[pocket]);
            groups::fit(&mut plan, space);
            assert!(plan.iter().map(|g| g.width).sum::<f32>() <= space);
            if let Some(group) = plan.iter().find(|g| g.title == "2D") {
                assert_eq!(
                    group.buttons.first(),
                    Some(&Action::Command(Cmd::Create(pocket)))
                );
            }
            let all: Vec<_> = plan
                .iter()
                .flat_map(|g| g.menu.iter().copied())
                .filter_map(|a| {
                    if let Action::Command(Cmd::Create(i)) = a {
                        Some(i)
                    } else {
                        None
                    }
                })
                .collect();
            assert!(
                facts
                    .families
                    .iter()
                    .flat_map(|f| &f.kinds)
                    .all(|k| all.contains(k))
            );
            assert_eq!(
                all.iter().any(|&i| KindInfo::ALL
                    .get(i)
                    .is_some_and(|k| k.section == Section::MultiAxis)),
                rotary
            );
            assert!(
                plan.iter()
                    .all(|g| g.buttons.iter().all(|a| g.menu.contains(a)))
            );
        }
    }
}
