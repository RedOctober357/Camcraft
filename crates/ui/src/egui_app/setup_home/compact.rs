//! Three-page milling setup editor. Original layout over the live setup
//! checklist, the current post's offset table, and the existing commands.

use super::{Check, Group, HomeGroup, State, Tokens, groups_for, layout, menu, mill};
use crate::egui_app::{
    self as app,
    milling::{self, MillTab},
};
use crate::state::UiTarget;
use camcraft_app::{machine::Kind, model, schema::PostRef, setup_mount};
use egui::{Align, Layout, ScrollArea, Ui};

const TABS: [MillTab; 3] = [MillTab::Setup, MillTab::Stock, MillTab::Post];

fn tab(group: HomeGroup) -> MillTab {
    match group {
        HomeGroup::Stock => MillTab::Stock,
        HomeGroup::WorkZero => MillTab::Post,
        _ => MillTab::Setup,
    }
}

fn focus(state: &State) -> HomeGroup {
    state
        .setup_groups
        .mill_focus()
        .unwrap_or(HomeGroup::Machine)
}

pub(super) fn page(
    ui: &mut Ui,
    state: &mut State,
    ctx: Option<&str>,
    requested: Option<HomeGroup>,
    prompt: Option<HomeGroup>,
    pal: &Tokens,
) {
    let _timer = crate::frame_cost::span("ui/milling.setup");
    let start = ui.cursor().top();
    let armed = state.setup_groups.armed;
    // Work zero is accessible both on Setup and on Post Process. A pick
    // started on Setup belongs to that page until the user changes tabs.
    let stay = armed == Some(HomeGroup::WorkZero) && tab(focus(state)) == MillTab::Setup;
    let mut reveal = requested.or(armed.filter(|_| !stay)).or(prompt);
    if let Some(next) = reveal {
        mill::focus(state, Some(next));
    } else if state.setup_groups.mill_focus().is_none() {
        mill::focus(state, Some(HomeGroup::Machine));
    }
    if let Some(picked) = milling::strip(ui, pal, &TABS, tab(focus(state))) {
        let next = match picked {
            MillTab::Post => HomeGroup::WorkZero,
            MillTab::Stock => HomeGroup::Stock,
            _ => HomeGroup::Machine,
        };
        mill::navigate(state, ctx, Some(next));
        reveal = Some(next);
        ui.ctx().request_repaint();
    }
    if let Some(next) = mill::review(ui, state, ctx, focus(state)) {
        mill::navigate(state, ctx, Some(next));
        reveal = Some(next);
        ui.ctx().request_repaint();
    }

    let active = focus(state);
    let above = ui.cursor().top() - start;
    let height = (ui.available_height() - 36.0).max(70.0);
    let result = ScrollArea::vertical()
        .id_salt(("mill.setup", ctx, active))
        .auto_shrink([false, false])
        .max_height(height)
        .show(ui, |ui| {
            layout::keep_scroll_gutter(ui, 120.0);
            if !app::setup_pages::editable(ui, state, ctx) {
                return;
            }
            if let Some(msg) = state
                .error_for(crate::state::ErrorScope::Setup)
                .map(str::to_owned)
            {
                app::error_text::error_text(
                    ui,
                    app::colorvision::text_inks(ui, &state.session_prefs).error,
                    &msg,
                );
            }
            layout::card(ui, |ui| match tab(active) {
                MillTab::Stock => section(ui, state, ctx, HomeGroup::Stock, reveal, pal),
                MillTab::Post => {
                    layout::group(ui, "Post Process", None, |ui| {
                        post_row(ui, state, ctx);
                    });
                    section(ui, state, ctx, HomeGroup::WorkZero, reveal, pal);
                }
                _ => {
                    section(ui, state, ctx, HomeGroup::Machine, reveal, pal);
                    layout::group(ui, "Setup", None, |ui| {
                        layout::prop_row(ui, "Operation Type", |ui| {
                            ui.label("Milling")
                                .on_hover_text("Determined by the active machine and setup");
                        });
                    });
                    section(ui, state, ctx, HomeGroup::WorkZero, reveal, pal);
                    models(ui, state);
                    section(ui, state, ctx, HomeGroup::Workholding, reveal, pal);
                    section(ui, state, ctx, HomeGroup::Tools, reveal, pal);
                }
            });
        });
    ui.separator();
    ui.horizontal(|ui| {
        let button = ui.button("…").on_hover_text(menu::MENU_NAME);
        button
            .ctx
            .accesskit_node_builder(button.id, |node| node.set_label(menu::MENU_NAME));
        if let Some(item) = solidcraft_ui_kit::Menu::button_items(&button, &menu::items(state, ctx))
        {
            menu::pick(ui.ctx(), state, ctx, &item.id);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .button("Post Process…")
                .on_hover_text("Open this setup's post settings")
                .clicked()
            {
                state.open_post_window(ctx.unwrap_or_default());
            }
            ui.weak("Edits apply directly");
        });
    });
    milling::measure(ui, above + result.content_size.y + 39.0);
}

fn post_row(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let post = setup_mount::post_of(&state.world, ctx);
    let words = app::panes::status_chips::setup_post_words(&state.world, ctx);
    let caption = post_caption(&post, &words);
    if choose(ui, "Post", caption, Some(&words)) {
        state.open_post_window(ctx.unwrap_or_default());
    }
}

// Keep the identifying end of a local path visible on small screens. A
// missing built-in or unresolved selection must retain its full warning.
fn post_caption<'a>(post: &PostRef, words: &'a str) -> &'a str {
    if let PostRef::File(_) = post {
        words
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(words)
    } else {
        words
    }
}

fn choose(ui: &mut Ui, label: &str, value: &str, detail: Option<&str>) -> bool {
    layout::prop_row(ui, label, |ui| {
        let pick = egui::Button::new(egui::RichText::new(value))
            .truncate()
            .min_size(egui::vec2(ui.available_width(), 24.0));
        app::fields::named(ui.add(pick), &format!("Change {label}"))
            .on_hover_text(format!("Select {label}\n{}", detail.unwrap_or(value)))
            .clicked()
    })
}

fn models(ui: &mut Ui, state: &mut State) {
    let models: Vec<_> = model::model_entities(&state.world)
        .into_iter()
        .filter(|(_, e)| !model::is_fixture(&state.world, e))
        .map(|(name, _)| name)
        .collect();
    if models.is_empty() {
        return;
    }
    layout::group_open(ui, "Model", None, models.len() <= 3, |ui| {
        for name in models {
            if choose(ui, "Model", &name, None) {
                crate::actions::target(state, UiTarget::Model(name));
                break;
            }
        }
    });
}

fn section(
    ui: &mut Ui,
    state: &mut State,
    ctx: Option<&str>,
    id: HomeGroup,
    reveal: Option<HomeGroup>,
    pal: &Tokens,
) {
    let Some(group) = groups_for(Kind::Mill).iter().find(|g| g.id == id) else {
        return;
    };
    let title = match id {
        HomeGroup::WorkZero => "Work Coordinate System (WCS)",
        HomeGroup::Workholding => "Fixture",
        _ => group.title,
    };
    let jump = reveal == Some(id) || state.setup_groups.reveal == Some(id);
    let top = ui.cursor().top();
    if jump {
        state.setup_groups.reveal = None;
        let key = layout::group_id(ui, title);
        ui.ctx().data_mut(|d| d.insert_persisted(key, true));
    }
    let (check, summary) = (group.fact)(state, ctx);
    let lines = (group.says)(ui, state, ctx);
    let warn = app::colorvision::text_inks(ui, &state.session_prefs).warn;
    let flag = matches!(check, Check::Issue | Check::Look) || !lines.is_empty();
    let default = !matches!(id, HomeGroup::Workholding | HomeGroup::Tools);
    let result = layout::group_open(ui, title, None, default, |ui| {
        if matches!(check, Check::Issue | Check::Look) {
            mill::summary(ui, group, check, &summary, pal, warn);
        }
        ui.push_id(group.title, |ui| {
            if id == HomeGroup::Machine {
                machine(ui, state, ctx, group, lines);
            } else {
                super::rows(ui, state, ctx, group, lines);
            }
        });
    });
    if result.inner.is_none()
        && let Some(pick) = crate::pick_collectors::current(state)
        && pick.group() == Some(id)
    {
        pick.stop(state);
        state.setup_groups.armed = None;
    }
    if result.inner.is_none() && flag {
        mill::summary(ui, group, Check::Look, &summary, pal, warn);
    }
    if jump {
        ui.scroll_to_rect(
            egui::Rect::from_min_size(egui::pos2(ui.min_rect().left(), top), egui::vec2(1.0, 25.0)),
            Some(Align::Min),
        );
    }
}

fn machine(
    ui: &mut Ui,
    state: &mut State,
    ctx: Option<&str>,
    group: &Group,
    lines: Vec<super::says::Line>,
) {
    // Preserve the native summary, station settings, warnings, advanced
    // controls and table editor without repeating them on every visit.
    if lines.is_empty() && (group.fact)(state, ctx).0 == Check::Set {
        let mount = setup_mount::machine_of(&state.world, ctx);
        if choose(ui, "Machine", &setup_mount::machine_label(&mount), None) {
            state.open_machines_window(ctx.unwrap_or_default());
        }
        layout::group_open(ui, "Machine details", None, false, |ui| {
            super::rows(ui, state, ctx, group, lines)
        });
    } else {
        super::rows(ui, state, ctx, group, lines);
    }
}

#[test]
fn post_caption_keeps_the_script_name_and_registry_warnings() {
    for path in ["mill/post.cps", r"mill\post.cps", "post.cps"] {
        assert_eq!(post_caption(&PostRef::File(path.into()), path), "post.cps");
    }
    let warning = "Custom/old (built-in, missing)";
    assert_eq!(
        post_caption(&PostRef::Named("Custom/old".into()), warning),
        warning
    );
}
