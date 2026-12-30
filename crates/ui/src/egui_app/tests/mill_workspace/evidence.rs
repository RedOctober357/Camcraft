//! Optional offscreen review of the native workspace using CamCraft's own scene, renderer, and project loader.

use super::*;
use crate::egui_app::{op_tabs::SEC_FEEDS, view_pass};
use crate::state::{SetupPage, ToolUse};
use crate::viewport::View3D;
use camcraft_app::schema::PostRef;
use camcraft_app::{posting, project, setup, setup_mount};
use std::path::{Path, PathBuf};

/// Provide CAMCRAFT_MILL_SHOTS and, optionally, a local CAMCRAFT_MILL_SAMPLE
/// plus CAMCRAFT_MILL_OP. No file is posted or saved back to the project.
#[test]
#[ignore = "manual display evidence, no pixel golden"]
fn render_mill_workspace() {
    let Some(dir) = std::env::var_os("CAMCRAFT_MILL_SHOTS").map(PathBuf::from) else {
        return;
    };
    let _lock = super::super::super::gpu_test_lock::gpu_guard();
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    std::fs::create_dir_all(&dir).expect("output folder");
    let mut sh = if let Some(path) = std::env::var_os("CAMCRAFT_MILL_SAMPLE").map(PathBuf::from) {
        let mut sh = ShellUi::blank();
        let text = std::fs::read_to_string(&path).expect("local sample");
        assert!(
            sh.state
                .adopt_loaded_document(project::load_document_text(&text).expect("load sample"))
        );
        sh.state.project_path = Some(path);
        sh.state.project_read_only = true;
        sh
    } else {
        ShellUi::seeded()
    };
    let name = std::env::var("CAMCRAFT_MILL_OP").unwrap_or_else(|_| "Contour1".to_string());
    assert!(
        model::find_by_name(&sh.state.world, &name).is_some(),
        "missing operation"
    );
    crate::actions::target(&mut sh.state, UiTarget::Operation(name.clone()));
    sh.state.sync_ops_ui();
    if std::env::var("CAMCRAFT_MILL_REBUILD_PATHS").is_ok_and(|v| v == "1") {
        sh.state.run(CommandKind::RegenerateAll);
        sh.state.settle();
    }
    let reference = std::env::var("CAMCRAFT_MILL_REFERENCE").unwrap_or_default();
    if reference == "original" {
        sh.state.session_prefs.library.tabbed_milling = Some(false);
    } else if reference == "colors" {
        sh.state.session_prefs.library.classic_mill_colors = true;
    }
    milling::desktop_defaults(&mut sh.state);
    sh.state.run(CommandKind::FrameAll);
    let zoom = std::env::var("CAMCRAFT_MILL_ZOOM")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|z| z.is_finite() && (0.25..=4.0).contains(z))
        .unwrap_or(1.0);
    sh.state.cam.dist *= zoom;
    let size = if std::env::var_os("CAMCRAFT_MILL_FULL_HD").is_some() {
        Vec2::new(1920.0, 1080.0)
    } else if std::env::var_os("CAMCRAFT_MILL_NARROW").is_some() {
        Vec2::new(1130.0, 760.0)
    } else {
        Vec2::new(1536.0, 940.0)
    };
    let mut h = tabbed(sh, size);
    let gpu = crate::headless_gpu::device().expect("offscreen adapter");
    let capture = |h: &mut Harness<'static, ShellUi>, tag: &str| {
        h.run_steps(4);
        let sh = h.state_mut();
        // Use the very same ground and viewport crop as a desktop frame.
        use crate::egui_app::view_lens;
        let points = view_lens::target_points(
            sh.state.viewport_rect,
            sh.state.ground_rect,
            sh.viewport_points,
        );
        let (w, hgt) = view_pass::target_extent(points, 1.0);
        view_lens::settle(&mut sh.state, (w, hgt));
        let (device, queue) = (&gpu.device, &gpu.queue);
        let mut view = View3D::new(device, crate::egui_app::shell::VIEW3D_FORMAT, w, hgt);
        let scene = world::collect(&sh.state);
        view_pass::sync_scene(&mut view, device, queue, &scene, &mut Default::default());
        let mut encoder =
            device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor {
                label: Some("mill evidence"),
            });
        view_pass::encode(
            &mut sh.state,
            &mut view,
            &mut None,
            device,
            queue,
            &mut encoder,
            1.0,
        );
        queue.submit([encoder.finish()]);
        let (rgba, w, hgt) = view.snapshot_rgba(device, queue).expect("readback");
        let img = ColorImage::from_rgba_unmultiplied([w as usize, hgt as usize], &rgba);
        sh.viewport_tex
            .as_mut()
            .expect("initialized viewport")
            .set(img, TextureOptions::LINEAR);
        h.run_steps(2);
        h.render()
            .expect("shell")
            .save(dir.join(format!("{tag}.png")))
            .expect("image");
    };
    let st = &mut h.state_mut().state;
    st.op_tab = SEC_FEEDS;
    let kind = st.op_ui.params.kind();
    st.op_groups.show_only(kind, SEC_FEEDS);
    capture(&mut h, "tool");
    if reference == "turning" {
        let state = &h.state().state;
        assert_eq!(state.session_prefs.library.tabbed_milling, Some(true));
        assert_eq!(state.cam.frame, crate::view_frame::ViewFrame::Lathe);
        assert!(!milling::enabled(state));
        assert!(h.query_by_label("CAM Root").is_none());
        return;
    }
    if matches!(reference.as_str(), "original" | "colors") {
        return;
    }
    for (tab, tag) in [
        ("Tool Orientation tab", "orientation"),
        ("Geometry tab", "geometry"),
        ("Heights tab", "heights"),
        ("Passes tab", "passes"),
        ("Cycle tab", "cycle"),
        ("Linking tab", "linking"),
        ("Results tab", "results"),
        ("Accuracy tab", "accuracy"),
    ] {
        if let Some(node) = h.query_by_role_and_label(Role::Tab, tab) {
            node.click_accesskit();
            capture(&mut h, tag);
        }
    }
    let setup = setup::active(&h.state().state.world).unwrap_or_default();
    for (target, tag) in [
        (UiTarget::SetupNode(setup, SetupPage::Settings), "setup"),
        (UiTarget::Stock, "stock"),
        (UiTarget::Wcs, "work-zero"),
    ] {
        crate::actions::target(&mut h.state_mut().state, target);
        if tag == "setup" {
            h.run_steps(3);
            let title = if h.query_by_role_and_label(Role::Tab, "Setup tab").is_some() {
                "Setup tab"
            } else {
                "Machine tab"
            };
            h.get_by_role_and_label(Role::Tab, title).click_accesskit();
        }
        capture(&mut h, tag);
    }
    if let Ok(filter) = std::env::var("CAMCRAFT_MILL_FIND_OFFSET") {
        let before = project::save_text(&h.state().state.world).expect("before offset search");
        h.get_by_role_and_label(Role::ComboBox, "Work offset")
            .click();
        h.run_steps(3);
        h.event(Event::Text(filter));
        capture(&mut h, "offset-search");
        h.key_press(Key::Escape);
        h.run_steps(3);
        assert!(before == project::save_text(&h.state().state.world).expect("after offset search"));
    }
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation(name.clone()));
    h.run_steps(3);
    if let Some(node) = h.query_by_role_and_label(Role::Tab, "Tool tab") {
        node.click_accesskit();
        h.run_steps(2);
    }
    h.state_mut()
        .state
        .choose_tool_for(ToolUse::Operation(name));
    h.run_steps(4);
    if !h
        .state()
        .state
        .tool_library
        .as_ref()
        .is_some_and(|v| v.source == crate::state::ToolSource::Document)
        && let Some(row) = h.query_by_role_and_label(Role::Button, "EM-0600-4FL")
    {
        row.click();
    }
    capture(&mut h, "library");
    if let Some(info) = h.query_by_role_and_label(Role::Tab, "Info") {
        info.click_accesskit();
        capture(&mut h, "library-info");
    }
}

fn check_post(state: &State, id: &str) {
    let expected = PostRef::File(id.to_owned());
    assert_eq!(posting::post_of(&state.world), expected);
    let active = setup::active(&state.world);
    assert_eq!(
        setup_mount::post_of(&state.world, active.as_deref()),
        expected
    );
    if let Ok(label) = std::env::var("CAMCRAFT_MILL_OFFSET") {
        let (num, name) = label
            .split_once('=')
            .expect("offset number=controller label");
        let n: u32 = num.parse().expect("numeric work offset");
        let table = setup::work_offset_names(&state.world, active.as_deref());
        assert!(
            table.indexed && table.max >= n,
            "work offset outside post table"
        );
        assert_eq!(camcraft_app::setup_offsets::name_in(&table, n), name);
        eprintln!("Work offset {n} of {} = {name}", table.max);
    }
    assert!(!state.history.can_undo() && !state.history.is_dirty());
}

/// Run only with a disposable preferences file. It points to a real
/// installed script, to exercise discovery instead of a mocked scan.
#[test]
#[ignore = "local user library verification, needs a disposable profile"]
fn installed_library_sample() {
    let Some(path) = std::env::var_os("CAMCRAFT_MILL_PREFS").map(PathBuf::from) else {
        return;
    };
    let mut sh = ShellUi::blank();
    sh.state.load_prefs_from(path);
    milling::desktop_defaults(&mut sh.state);
    let id = sh
        .state
        .session_prefs
        .library
        .default_post
        .clone()
        .expect("configured user post");
    assert!(Path::new(&id).is_file());
    sh.state.start_with_setup_quietly();
    check_post(&sh.state, &id);
    let before = project::save_text(&sh.state.world).expect("in-memory save");
    sh.state.run(CommandKind::NewDocument);
    check_post(&sh.state, &id);
    sh.state
        .run(CommandKind::SelectPostNamed("Haas".to_owned()));
    let explicit = project::save_text(&sh.state.world).expect("in-memory manual choice");
    sh.state.run(CommandKind::NewDocument);
    check_post(&sh.state, &id);
    assert!(sh.state.adopt_loaded_document(
        project::load_document_text(&explicit).expect("reopen manual choice")
    ));
    assert_eq!(
        posting::post_of(&sh.state.world),
        PostRef::Named("Haas".into())
    );
    assert!(
        sh.state
            .adopt_loaded_document(project::load_document_text(&before).expect("reopen default"))
    );
    check_post(&sh.state, &id);
    if let Ok(pair) = std::env::var("CAMCRAFT_MILL_OFFSET") {
        let (digits, label) = pair.split_once('=').expect("number=label");
        let n: u32 = digits.parse().expect("offset number");
        let active = setup::active(&sh.state.world).expect("new setup");
        let table = setup::work_offset_names(&sh.state.world, Some(&active));
        if table.max > 12 && n > 1 {
            crate::actions::target(&mut sh.state, UiTarget::Wcs);
            let mut h = tabbed(sh, Vec2::new(1366.0, 768.0));
            for term in [label, digits] {
                h.get_by_role_and_label(Role::ComboBox, "Work offset")
                    .click();
                h.run_steps(3);
                h.event(Event::Text(term.to_owned()));
                h.run_steps(3);
                assert_eq!(
                    camcraft_app::setup_offsets::index(&h.state().state.world, Some(&active)),
                    1
                );
                h.key_press(Key::Enter);
                h.run_steps(4);
                assert_eq!(
                    camcraft_app::setup_offsets::index(&h.state().state.world, Some(&active)),
                    n
                );
                let saved = project::save_text(&h.state().state.world).expect("save selection");
                let mut reopened = ShellUi::blank();
                let loaded = project::load_document_text(&saved).expect("reopen selection");
                assert!(reopened.state.adopt_loaded_document(loaded));
                check_post(&reopened.state, &id);
                assert_eq!(
                    camcraft_app::setup_offsets::index(&reopened.state.world, Some(&active)),
                    n
                );
                h.state_mut().state.run(CommandKind::Undo);
                h.run_steps(3);
                assert_eq!(
                    camcraft_app::setup_offsets::index(&h.state().state.world, Some(&active)),
                    1
                );
                assert!(
                    before == project::save_text(&h.state().state.world).expect("restored program")
                );
                eprintln!("Offset search, selection, reopen and undo passed for {term}");
            }
        }
    }
}
