//! Optional local-project smoke test. Only the names of the requested files
//! are read from a manifest. Neither the projects nor their posts are written.

use super::*;
use camcraft_app::project;

const TABS: [&str; 10] = [
    "Tool tab",
    "Tool Orientation tab",
    "Geometry tab",
    "Heights tab",
    "Passes tab",
    "Cycle tab",
    "Linking tab",
    "Results tab",
    "Accuracy tab",
    "All tab",
];

/// The manifest contains one path per line. Use only trusted milling jobs.
/// Run separately with a disposable profile to keep the sessions independent.
#[test]
#[ignore = "manual review of local milling jobs"]
fn review_milling_jobs() {
    let Some(manifest) = std::env::var_os("CAMCRAFT_MILL_JOBS") else {
        return;
    };
    let input = std::fs::read_to_string(manifest).expect("job manifest");
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut jobs = 0;
    let mut operations = 0;
    let mut sections = 0;
    let mut kinds = std::collections::BTreeMap::new();
    for filename in input.lines().map(str::trim).filter(|s| !s.is_empty()) {
        jobs += 1;
        let mut sh = ShellUi::blank();
        let text = std::fs::read_to_string(filename).expect("job text");
        let loaded = project::load_document_text(&text).expect("project");
        assert!(sh.state.adopt_loaded_document(loaded));
        let world = &sh.state.world;
        let before = project::save_text(world).expect("initial document state");
        let ops: Vec<_> = model::named_entities(world)
            .into_iter()
            .filter_map(|(name, entity)| model::operation_of(world, &entity).map(|_| name))
            .collect();
        assert!(!ops.is_empty(), "no operations on job {jobs}");
        let mut h = tabbed(sh, Vec2::new(1366.0, 768.0));
        for name in ops {
            operations += 1;
            let state = &mut h.state_mut().state;
            crate::actions::target(state, UiTarget::Operation(name));
            state.sync_ops_ui();
            let kind = state.op_ui.params.kind();
            *kinds.entry(format!("{kind:?}")).or_insert(0u32) += 1;
            h.run_steps(3);
            let mut count = 0;
            for tab in TABS {
                let Some(node) = h.query_by_role_and_label(Role::Tab, tab) else {
                    continue;
                };
                node.click_accesskit();
                h.run_steps(2);
                assert_eq!(
                    h.get_by_role_and_label(Role::Tab, tab)
                        .accesskit_node()
                        .is_selected(),
                    Some(true),
                    "job {jobs}, {kind:?}, {tab}"
                );
                sections += 1;
                count += 1;
            }
            assert!(count >= 2, "no milling sections on job {jobs}, {kind:?}");
            let state = &h.state().state;
            assert!(
                !state.history.can_undo() && !state.history.is_dirty(),
                "job {jobs}"
            );
            let after = project::save_text(&state.world).expect("document after inspection");
            assert!(
                after == before,
                "switching sections changed job {jobs}, {kind:?}"
            );
        }
    }
    assert!(jobs > 0);
    eprintln!("Inspected {jobs} jobs, {operations} operations, {sections} sections, {kinds:?}");
}
