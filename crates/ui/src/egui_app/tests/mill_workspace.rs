//! Milling workspace integration through the real application shell and preferences.
//! Gate map: covers ui::egui_app::milling, ui::egui_app::setup_home, ui::state_theme, ui::state_settings.

use super::*;
use crate::egui_app::{colorvision, milling, settings_window as settings};
use crate::setup_groups::HomeGroup;
use camcraft_app::prefs;
use camcraft_app::schema::ColorVision;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

mod corpus;
mod desktop;
mod evidence;
mod sidebars;

struct RestoreDark;
impl Drop for RestoreDark {
    fn drop(&mut self) {
        theme::set_current(&theme::Tokens::DARK);
    }
}

fn tabbed(mut sh: ShellUi, size: Vec2) -> Harness<'static, ShellUi> {
    milling::desktop_defaults(&mut sh.state);
    sh.state.setup_groups.all_more = false;
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, sh);
    h.run_steps(4);
    h
}

#[test]
fn mill_setup_sections_follow_the_browser_without_commands() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut h = tabbed(ShellUi::fresh(), Vec2::new(1280.0, 720.0));
    let before = camcraft_app::project::save_text(&h.state().state.world).expect("blank setup");
    for (title, group) in [
        ("Setup", Some(HomeGroup::Machine)),
        ("Stock", Some(HomeGroup::Stock)),
        ("Post Process", Some(HomeGroup::WorkZero)),
    ] {
        let name = format!("{title} tab");
        h.get_by_role_and_label(Role::Tab, &name).click();
        h.run_steps(3);
        assert_eq!(h.state().state.setup_groups.mill_focus(), group, "{title}");
        assert_eq!(
            h.get_by_role_and_label(Role::Tab, &name)
                .accesskit_node()
                .is_selected(),
            Some(true)
        );
    }
    for (target, tab) in [
        (UiTarget::Wcs, "Post Process tab"),
        (UiTarget::Stock, "Stock tab"),
    ] {
        crate::actions::target(&mut h.state_mut().state, target);
        h.run_steps(3);
        assert_eq!(
            h.get_by_role_and_label(Role::Tab, tab)
                .accesskit_node()
                .is_selected(),
            Some(true)
        );
    }
    let state = &h.state().state;
    assert!(!state.history.can_undo() && !state.history.is_dirty());
    assert_eq!(
        camcraft_app::project::save_text(&state.world).expect("unchanged setup"),
        before
    );
}

#[test]
fn mill_slate_changes_only_the_dark_milling_workspace_and_keeps_contrast() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut h = tabbed(ShellUi::seeded(), Vec2::new(1366.0, 768.0));
    let original = theme::Tokens::DARK;
    let colored = theme::current();
    assert_ne!(colored, original);
    for mode in [
        ColorVision::Off,
        ColorVision::Protan,
        ColorVision::Deutan,
        ColorVision::Tritan,
    ] {
        let readable = milling::slate_or_original(original, mode);
        assert_eq!(colorvision::gate(mode, &readable), None);
    }
    assert!(h.query_by_role_and_label(Role::Tab, "Tool tab").is_some());
    h.state_mut()
        .state
        .session_prefs
        .library
        .classic_mill_colors = true;
    h.run_steps(3);
    assert_eq!(theme::current(), original);
    h.state_mut()
        .state
        .session_prefs
        .library
        .classic_mill_colors = false;
    theme_set(
        &mut h.state_mut().state.session_prefs,
        &ThemeRef::Named("light".into()),
    );
    h.run_steps(3);
    assert_eq!(theme::current(), theme::Tokens::LIGHT);
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Dark);
    h.run_steps(3);
    assert_eq!(theme::current(), colored);
    h.state_mut().state.session_prefs.library.tabbed_milling = Some(false);
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Tab, "Tool tab").is_none());
    assert_eq!(theme::current(), original);
}

#[test]
fn changing_setup_tab_also_changes_what_the_browser_can_delete() {
    use camcraft_app::setup;
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    for (first, tab, next) in [
        (UiTarget::Stock, "Post Process tab", UiTarget::Wcs),
        (UiTarget::Wcs, "Stock tab", UiTarget::Stock),
    ] {
        let mut sh = ShellUi::seeded();
        let st = &mut sh.state;
        let ctx = setup::active(&st.world);
        let stock = setup::stock_entity_name(&st.world, ctx.as_deref());
        let zero = setup::wcs_entity_name(&st.world, ctx.as_deref());
        let (keep, remove) = if first == UiTarget::Stock {
            (&stock, &zero)
        } else {
            (&zero, &stock)
        };
        crate::actions::target(st, first);
        let mut h = tabbed(sh, Vec2::new(1280.0, 720.0));
        assert_eq!(h.state().state.selected_names(), [keep.as_str()]);
        let before = h.state().state.history.identity();
        h.get_by_role_and_label(Role::Tab, tab).click();
        h.run_steps(3);
        assert_eq!(h.state().state.pane_target(), next);
        assert_eq!(h.state().state.selected_names(), [remove.as_str()]);
        assert_eq!(before, h.state().state.history.identity());
        h.state_mut().state.run(CommandKind::DeleteSelected);
        h.run_steps(4);
        assert!(model::find_by_name(&h.state().state.world, keep).is_some());
        assert!(model::find_by_name(&h.state().state.world, remove).is_none());
        h.state_mut().state.run(CommandKind::Undo);
        h.run_steps(3);
        assert!(model::find_by_name(&h.state().state.world, remove).is_some());
        h.get_by_role_and_label(Role::Tab, "Setup tab").click();
        h.run_steps(3);
        assert!(h.state().state.selected_names().is_empty());
        assert!(h.state().state.machines_pane.window.is_none());
    }
}

#[test]
fn an_offset_refusal_is_visible_across_setup_tabs() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut sh = ShellUi::seeded();
    let st = &mut sh.state;
    let mut select = |accept: fn(u32) -> bool| {
        camcraft_app::posting::BUILTINS
            .iter()
            .map(|(n, _)| *n)
            .find(|name| {
                st.run(CommandKind::SelectPostNamed((*name).to_owned()));
                let setup = camcraft_app::setup::active(&st.world);
                accept(camcraft_app::setup::work_offset_names(&st.world, setup.as_deref()).max)
            })
            .expect("test post")
            .to_owned()
    };
    let few = select(|n| n == 6);
    let _ = select(|n| n >= 9);
    st.run(CommandKind::SetDocumentWorkOffset { slot: Some(8) });
    st.run(CommandKind::SelectPostNamed(few));
    assert!(!camcraft_app::setup_offsets::range_problems(&st.world).is_empty());
    crate::actions::target(st, UiTarget::Stock);
    let mut h = tabbed(sh, Vec2::new(1280.0, 720.0));
    let before = h.state().state.history.identity();
    h.get_by_label("Review Work zero").click();
    h.run_steps(3);
    assert_eq!(
        h.state().state.setup_groups.mill_focus(),
        Some(HomeGroup::WorkZero)
    );
    assert!(
        h.query_all_by_label_contains("uses work offset 9")
            .next()
            .is_some()
    );
    assert_eq!(before, h.state().state.history.identity());
}

#[test]
fn work_offset_search_starts_typing_in_the_full_setup_and_can_undo() {
    use camcraft_app::{project, setup, setup_offsets};
    use egui::{Event, Key};
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let mut sh = ShellUi::fresh();
    sh.state.run(CommandKind::SelectPostNamed("Haas".into()));
    let active = setup::active(&sh.state.world).expect("setup");
    let table = setup::work_offset_names(&sh.state.world, Some(&active));
    let entry = setup_offsets::entry_label(&table, 61);
    let initial = setup_offsets::entry_label(&table, 1);
    assert!(entry.contains("P55"), "{entry}");
    let before = project::save_text(&sh.state.world).expect("initial program");
    crate::actions::target(&mut sh.state, UiTarget::Wcs);
    let mut h = tabbed(sh, Vec2::new(1366.0, 768.0));
    let index = |s: &State| setup_offsets::index(&s.world, Some(&active));
    for (term, key) in [
        ("P55", Some(Key::Escape)),
        ("61", Some(Key::Enter)),
        ("P55", None),
    ] {
        h.get_by_role_and_label(Role::ComboBox, "Work offset")
            .click();
        h.run_steps(3);
        assert!(
            h.get_by_role_and_label(Role::TextInput, "Filter entries")
                .is_focused()
        );
        if key.is_none() {
            h.get_by_role_and_label(Role::TextInput, "Filter entries")
                .click();
            h.run_steps(2);
        }
        h.event(Event::Text(term.into()));
        h.run_steps(3);
        assert!(h.query_by_label(&entry).is_some(), "{entry}");
        assert!(h.query_by_label(&initial).is_none(), "list did not filter");
        assert_eq!(index(&h.state().state), 1);
        if let Some(key) = key {
            h.key_press(key);
        } else {
            h.get_by_label(&entry).click();
        }
        h.run_steps(4);
        if key != Some(Key::Escape) {
            assert_eq!(index(&h.state().state), 61);
            let text = project::save_text(&h.state().state.world).expect("save offset");
            let mut reopened = ShellUi::blank();
            let loaded = project::load_document_text(&text).expect("load selected offset");
            assert!(reopened.state.adopt_loaded_document(loaded));
            assert_eq!(index(&reopened.state), 61);
            h.state_mut().state.run(CommandKind::Undo);
            h.run_steps(3);
        }
        assert_eq!(index(&h.state().state), 1);
        assert!(project::save_text(&h.state().state.world).unwrap() == before);
    }
}

#[test]
fn mill_settings_apply_cancel_and_reload_are_separate_from_project_history() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let dir = std::env::temp_dir().join(format!("mill-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("test settings folder");
    let path = dir.join(prefs::FILE_NAME);
    let mut p = prefs::ViewPrefs::default();
    p.library.tabbed_milling = Some(true);
    prefs::save(&path, &p).expect("test preferences");
    let mut h = settings_window::open_on(&dir, settings::Section::Appearance);
    let layout = "Tabbed milling workspace";
    let colors = "Slate colors for milling in Dark theme";
    let before = h.state().state.history.identity();
    h.get_by_label(colors).click_accesskit();
    h.run_steps(3);
    assert!(h.state().state.session_prefs.library.classic_mill_colors);
    settings_window::apply(&mut h);
    assert!(prefs::load(&path).0.library.classic_mill_colors);
    h.get_by_label(layout).click_accesskit();
    h.run_steps(3);
    assert!(!milling::enabled(&h.state().state));
    settings_window::press(&mut h, settings::CANCEL);
    assert!(milling::enabled(&h.state().state));
    assert_eq!(h.state().state.history.identity(), before);
    let mut h = settings_window::open_on(&dir, settings::Section::Appearance);
    h.get_by_label(layout).click_accesskit();
    h.run_steps(3);
    settings_window::press(&mut h, settings::OK);
    let mut fresh = State::new();
    fresh.load_prefs_from(path);
    milling::desktop_defaults(&mut fresh);
    assert_eq!(fresh.session_prefs.library.tabbed_milling, Some(false));
    assert!(fresh.session_prefs.library.classic_mill_colors);
    assert!(!fresh.history.is_dirty());
    let _ = std::fs::remove_dir_all(dir);
}
