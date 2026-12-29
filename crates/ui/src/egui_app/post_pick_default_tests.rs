//! Provenance: our own first-setup, library, undo and persistence rules.
//! Gate map: covers ui::egui_app::post_pick and app::commands::post.

use camcraft_app::post_source::{self, PostSource};
use camcraft_app::schema::PostRef;
use camcraft_app::{posting, project, setup_mount};

use super::super::SCAN_FOR_TEST;
use crate::egui_app::issues_card::rows::{Fix, collect};
use crate::state::{CommandKind, State};
use crate::status_reasons::DEFAULT_POST;

fn blank(id: &str) -> State {
    let mut state = State::new();
    state.machines_pane.user_dir = Some(None);
    state.session_prefs.library.default_post = Some(id.to_owned());
    state
}

fn check_initial(state: &State, post: &PostRef) {
    assert_eq!(posting::post_of(&state.world), *post);
    assert_eq!(post_source::document(&state.world), PostSource::Default);
    assert!(!state.history.can_undo());
    assert!(!state.history.is_dirty());
}

fn unresolved(state: &State) -> Vec<String> {
    let mut result = collect(state)
        .into_iter()
        .filter_map(|row| match row.fix {
            Fix::ChoosePost(name) if row.say.stops && row.cause.contains("Select a post") => {
                Some(name)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    result.sort();
    result
}

fn check_refused(state: &State) {
    let current = posting::post_of(&state.world);
    assert!(posting::needs_post(&current));
    assert_eq!(posting::post_label(&state.world), "Select a post");
    assert_eq!(posting::post_path(&current), None);
    assert_eq!(posting::post_name(&current), None);
    assert!(
        posting::script_source(&state.world)
            .expect_err("no script")
            .contains("Select a post")
    );
    let refusal = posting::post_setup_unwritten(&state.world)
        .err()
        .expect("post must refuse");
    assert!(refusal.contains("Select a post"), "{refusal}");
    assert_eq!(unresolved(state), ["Setup1"]);
}

#[test]
fn startup_and_new_use_the_preference_and_new_setups_follow_the_document() {
    let mut state = blank("Haas");
    state.start_with_setup_quietly();
    let haas = PostRef::Named("Haas".into());
    check_initial(&state, &haas);
    state.session_prefs.library.default_post = Some("Mach4".into());
    state.run(CommandKind::CreateSetup {
        name: None,
        datum_from: None,
    });
    for setup in ["Setup1", "Setup2"] {
        assert_eq!(setup_mount::post_of(&state.world, Some(setup)), haas);
    }
    state.run(CommandKind::NewDocument);
    check_initial(&state, &PostRef::Named("Mach4".into()));
}

#[test]
fn a_machine_replaces_the_default_but_never_a_manual_pick_of_that_same_post() {
    let mut state = blank("Haas");
    state.run(CommandKind::NewDocument);
    let mount = || CommandKind::LoadBuiltinMachine("grblHAL 3-axis".into());
    state.run(mount());
    assert_eq!(
        posting::post_of(&state.world),
        PostRef::Named("grblHAL".into())
    );
    assert_eq!(post_source::document(&state.world), PostSource::Machine);
    state.run(CommandKind::Undo);
    let haas = PostRef::Named("Haas".into());
    assert_eq!(posting::post_of(&state.world), haas);
    state.run(CommandKind::SelectPostNamed("Haas".into()));
    assert_eq!(post_source::document(&state.world), PostSource::User);
    state.run(mount());
    assert_eq!(posting::post_of(&state.world), haas);
    state.run(CommandKind::Undo);
    state.run(CommandKind::Undo);
    assert_eq!(post_source::document(&state.world), PostSource::Default);
    state.run(CommandKind::Redo);
    assert_eq!(post_source::document(&state.world), PostSource::User);
}

#[test]
fn a_missing_or_incompatible_default_is_visible_until_fixed_or_replaced() {
    for id in ["missing fixture", "Fanuc Lathe"] {
        let mut state = blank(id);
        state.session_prefs.library.new_project_inch = true;
        state.run(CommandKind::NewDocument);
        check_refused(&state);
        assert!(!state.history.can_undo() && !state.history.is_dirty());
        let reason = state.issues_view.reasons.get(DEFAULT_POST).expect("issue");
        assert!(reason.contains(id), "{reason}");
        assert!(
            state.status.contains("default post not applied"),
            "{}",
            state.status
        );
        assert!(!state.status.contains("no machine"));
        state.run(CommandKind::SelectPostNamed("Haas".into()));
        assert!(state.issues_view.reasons.get(DEFAULT_POST).is_none());
        state.run(CommandKind::NewDocument);
        assert!(state.issues_view.reasons.get(DEFAULT_POST).is_some());
        state.session_prefs.library.default_post = None;
        state.run(CommandKind::NewDocument);
        assert!(state.issues_view.reasons.get(DEFAULT_POST).is_none());
        check_initial(&state, &PostRef::Builtin);
    }
}

#[test]
fn a_real_choice_or_a_named_machine_resolves_the_post_until_undo() {
    let mut state = blank("missing fixture");
    state.run(CommandKind::NewDocument);
    check_refused(&state);
    state.run(CommandKind::SelectPostNamed("missing post".into()));
    assert!(
        state.issues_view.reasons.get(DEFAULT_POST).is_some(),
        "a refused pick resolves nothing"
    );
    state.run(CommandKind::SelectPostBuiltin);
    assert_eq!(posting::post_of(&state.world), PostRef::Builtin);
    assert_eq!(post_source::document(&state.world), PostSource::User);
    assert!(state.issues_view.reasons.get(DEFAULT_POST).is_none());
    assert!(state.history.can_undo());
    state.run(CommandKind::Undo);
    check_refused(&state);
    state.run(CommandKind::Redo);
    assert!(unresolved(&state).is_empty());

    state.run(CommandKind::NewDocument);
    state.run(CommandKind::LoadBuiltinMachine("missing machine".into()));
    assert!(
        state.issues_view.reasons.get(DEFAULT_POST).is_some(),
        "a failed mount resolves nothing"
    );
    state.run(CommandKind::LoadBuiltinMachine("grblHAL 3-axis".into()));
    assert_eq!(
        posting::post_of(&state.world),
        PostRef::Named("grblHAL".into())
    );
    assert_eq!(post_source::document(&state.world), PostSource::Machine);
    assert!(state.issues_view.reasons.get(DEFAULT_POST).is_none());
    state.run(CommandKind::Undo);
    check_refused(&state);
}

#[test]
fn a_missing_machine_does_not_suppress_the_library_default_or_its_refusal() {
    let mut state = blank("Haas");
    state.session_prefs.library.default_machine = Some("<builtin:missing fixture>".into());
    state.run(CommandKind::NewDocument);
    check_initial(&state, &PostRef::Named("Haas".into()));
    assert!(state.status.contains("no machine"));
    state.session_prefs.library.default_post = Some("missing post".into());
    state.run(CommandKind::NewDocument);
    check_refused(&state);
    assert!(
        collect(&state)
            .iter()
            .any(|row| row.cause.contains("missing fixture"))
    );
}

#[test]
fn an_unresolved_setup_stops_its_program_even_when_another_is_selected_and_after_reopen() {
    let mut state = blank("missing fixture");
    state.run(CommandKind::NewDocument);
    crate::egui_app::world::seed(&mut state);
    check_refused(&state);
    state.run(CommandKind::CreateSetup {
        name: None,
        datum_from: None,
    });
    assert_eq!(unresolved(&state), ["Setup1", "Setup2"]);
    state.run(CommandKind::SelectPostNamed("Haas".into()));
    assert_eq!(unresolved(&state), ["Setup1"]);
    assert!(state.issues_view.reasons.get(DEFAULT_POST).is_some());
    assert_eq!(
        posting::post_of(&state.world),
        PostRef::Named("Haas".into())
    );
    let refusal = posting::post_setup_unwritten(&state.world)
        .err()
        .expect("the operation still uses Setup1");
    assert!(refusal.contains("Select a post"), "{refusal}");

    let text = project::save_text(&state.world).expect("save");
    assert!(
        !text.contains("missing fixture"),
        "a rejected preference stays local"
    );
    let mut reopened = blank("Mach4");
    reopened.start_with_setup_quietly();
    assert!(reopened.adopt_loaded_document(project::load_document_text(&text).expect("load")));
    assert_eq!(unresolved(&reopened), ["Setup1"]);
    assert_eq!(
        posting::post_of(&reopened.world),
        PostRef::Named("Haas".into())
    );
    reopened.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    check_refused(&reopened);
    reopened.run(CommandKind::SelectPostNamed("Mach4".into()));
    assert!(unresolved(&reopened).is_empty());
    reopened.run(CommandKind::Undo);
    check_refused(&reopened);
}

/// Only a file in the test's picker scan is eligible. Its onOpen would
/// fail on an actual post, so a successful seed demonstrates metadata only.
#[test]
fn a_user_post_is_discovered_checked_and_saved_with_its_source() {
    let path =
        std::env::temp_dir().join(format!("camcraft-default-post-{}.cps", std::process::id()));
    let id = path.to_str().expect("fixture path");
    let source = r#"description = "Library fixture";
serves = ["mill"];
reviewOnly = true;
function onOpen() { error("do not run an opening at startup"); }"#;
    std::fs::write(&path, source).expect("fixture");
    let mut scan = posting::FolderScan::default();
    SCAN_FOR_TEST.with(|s| *s.borrow_mut() = Some(scan.clone()));
    let mut state = blank(id);
    state.start_with_setup_quietly();
    check_refused(&state);
    assert!(
        state
            .issues_view
            .reasons
            .get(DEFAULT_POST)
            .expect("issue")
            .contains("not in the post library")
    );

    scan.extra.push(("Fixture".into(), path.clone()));
    SCAN_FOR_TEST.with(|s| *s.borrow_mut() = Some(scan));
    state.run(CommandKind::NewDocument);
    let post = PostRef::File(id.to_owned());
    check_initial(&state, &post);
    let text = project::save_text(&state.world).expect("save");
    let mut reopened = blank("Haas");
    reopened.start_with_setup_quietly();
    assert!(reopened.adopt_loaded_document(project::load_document_text(&text).expect("load")));
    check_initial(&reopened, &post);
    assert!(reopened.issues_view.reasons.get(DEFAULT_POST).is_none());
    assert_eq!(
        project::save_text(&reopened.world).expect("save again"),
        text
    );

    // A stale scan is no authority for the current file's contents.
    for damaged in [
        r#"serves = ["lathe"];"#,
        "malformed (",
        "description = 'No declaration';",
    ] {
        std::fs::write(&path, damaged).expect("replacement");
        state.run(CommandKind::NewDocument);
        check_refused(&state);
        assert!(
            state
                .issues_view
                .reasons
                .get(DEFAULT_POST)
                .expect("refusal")
                .contains(id)
        );
    }
    std::fs::remove_file(&path).expect("clean fixture");
    state.run(CommandKind::NewDocument);
    check_refused(&state);
    assert!(
        state
            .issues_view
            .reasons
            .get(DEFAULT_POST)
            .expect("missing file")
            .contains(id)
    );
    SCAN_FOR_TEST.with(|s| *s.borrow_mut() = None);
}

#[test]
fn the_one_selected_file_gets_a_fresh_axes_check_without_refreshing_the_library() {
    use super::super::{MachineFilter, Mismatch, extra};
    let path =
        std::env::temp_dir().join(format!("camcraft-default-axes-{}.cps", std::process::id()));
    let filter = MachineFilter {
        axis_count: Some(3),
        ..Default::default()
    };
    std::fs::write(&path, r#"description = "3-axis mill";"#).expect("original");
    assert_eq!(extra::why_not_extra(&path, &filter), None);
    std::fs::write(&path, r#"description = "5-axis mill";"#).expect("replacement");
    assert_eq!(
        extra::why_not_default(&path, &filter),
        Some(Mismatch::Axes(3))
    );
    assert_eq!(
        extra::why_not_extra(&path, &filter),
        Some(Mismatch::Axes(3))
    );
    std::fs::remove_file(&path).expect("clean fixture");
}
