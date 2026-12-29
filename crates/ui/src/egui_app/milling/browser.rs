//! Compact milling details for the existing Browser rows, from the live setup and assigned document tool.

use camcraft_app::{machine::Kind, model, part_in_spindle, schema::Operation, tool_numbers};

use crate::egui_app::tree_state::RowState;
use crate::state::State;

pub(in crate::egui_app) fn setup_line(
    state: &State,
    ctx: Option<&str>,
    machine: &str,
    post: &str,
) -> String {
    if super::enabled(state) && part_in_spindle::work_kind(&state.world, ctx) == Kind::Mill {
        let offset = crate::gizmo_label::offset_words(&state.world, ctx);
        format!("{offset} · {machine} · {post}")
    } else {
        format!("{machine} · {post}")
    }
}

/// Use the tool's stored number only. Never infer a pocket from a name,
/// a row position or a pending tool selection. A missing tool leaves the
/// number blank and its unresolved reference readable on hover.
pub(in crate::egui_app) fn assignment(state: &State, op: &Operation, row: &mut RowState) {
    if !super::enabled(state)
        || op.tool.is_empty()
        || part_in_spindle::work_kind(&state.world, op.setup.as_deref()) != Kind::Mill
    {
        return;
    }
    let w = &state.world;
    let tool = model::find_by_name(w, &op.tool).filter(|e| model::is_tool(w, e));
    row.cutter = tool
        .and_then(|e| model::tool_number_of(w, &e))
        .filter(|&n| tool_numbers::valid(n))
        .map(super::tool_number);
    row.hover.push('\n');
    if let Some(number) = &row.cutter {
        row.hover.push_str(number);
        row.hover.push_str(" · ");
    }
    row.hover.push_str(&op.tool);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_app::{
        browser_kit,
        browser_tree::{self, Leaf},
        world,
    };
    use crate::state::CommandKind;

    fn cutter(state: &State) -> (String, Option<String>, String) {
        let (rows, leaves) = browser_tree::browser_rows(state);
        let (row, leaf) = rows
            .iter()
            .zip(&leaves)
            .find(|(_, l)| matches!(l, Leaf::Op(n) if n == "Contour1"))
            .expect("seeded operation");
        (
            row.label.clone(),
            row.state.as_ref().and_then(|s| s.cutter.clone()),
            browser_kit::row_tip(row, leaf),
        )
    }

    #[test]
    fn mill_browser_reads_the_assigned_number_across_undo_and_keeps_the_name() {
        let mut state = State::new();
        world::seed(&mut state);
        let original = cutter(&state);
        assert!(original.1.is_none());
        super::super::desktop_defaults(&mut state);
        let ready = cutter(&state);
        assert_eq!(ready.0, original.0);
        assert_eq!(ready.1.as_deref(), Some("T01"));
        assert!(ready.2.contains("T01 · EM-0600-4FL"));
        state.pending.push_back(CommandKind::SetToolNumber {
            name: "EM-0600-4FL".into(),
            number: Some(123),
        });
        state.drain_actions();
        assert_eq!(cutter(&state).1.as_deref(), Some("T123"));
        state.pending.push_back(CommandKind::Undo);
        state.drain_actions();
        assert_eq!(cutter(&state).1, ready.1);
        state.session_prefs.library.tabbed_milling = Some(false);
        assert!(cutter(&state).1.is_none());
    }

    #[test]
    fn setup_shows_the_actual_work_offset_and_retains_the_machine_and_post() {
        let mut state = State::new();
        world::seed(&mut state);
        assert_eq!(setup_line(&state, None, "Mill", "Post"), "Mill · Post");
        super::super::desktop_defaults(&mut state);
        let text = setup_line(&state, None, "Mill", "Post");
        assert!(text.starts_with(&crate::gizmo_label::offset_words(&state.world, None)));
        assert!(text.ends_with(" · Mill · Post"));
    }
}
