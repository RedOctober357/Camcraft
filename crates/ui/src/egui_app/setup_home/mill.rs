//! Setup section navigation. Original fork design over the existing setup checklist, collectors and editors.

use camcraft_app::{machine::Kind, part_in_spindle, setup};
use egui::{Color32, RichText, Ui};

use super::{Check, Group, HomeGroup, State, Tokens, layout};
use crate::egui_app::milling::{self, MillTab};
use crate::pick_collectors;

const TABS: [MillTab; 6] = [
    MillTab::Machine,
    MillTab::Stock,
    MillTab::WorkZero,
    MillTab::Tools,
    MillTab::Holding,
    MillTab::All,
];

fn tab(group: HomeGroup) -> MillTab {
    match group {
        HomeGroup::Machine => MillTab::Machine,
        HomeGroup::Stock => MillTab::Stock,
        HomeGroup::WorkZero => MillTab::WorkZero,
        HomeGroup::Tools => MillTab::Tools,
        HomeGroup::Workholding => MillTab::Holding,
    }
}

/// A picker must never keep changing a control on a hidden tab. Stop the
/// same collector the ordinary page switch stops and keep its picks.
pub(super) fn focus(state: &mut State, section: Option<HomeGroup>) {
    if let Some(pick) = pick_collectors::current(state)
        && let Some(source) = pick.group()
        && section.is_some_and(|s| s != source)
    {
        pick.stop(state);
        state.setup_groups.armed = None;
    }
    state.setup_groups.focus_mill(section);
    if let Some(s) = section {
        state.setup_groups.reveal = None;
        state.setup_groups.set_open(s, true);
    }
}

/// Keep the selected Browser row and Delete target in step with the
/// inspector. The Machine node opens a separate library, so the Machine
/// tab uses the setup page itself. Workholding keeps any picked body.
pub(super) fn navigate(state: &mut State, ctx: Option<&str>, section: Option<HomeGroup>) {
    use crate::state::{SetupPage, UiTarget};
    let page = |page| UiTarget::SetupNode(ctx.unwrap_or_default().to_owned(), page);
    let target = match section {
        Some(HomeGroup::WorkZero) => UiTarget::Wcs,
        Some(HomeGroup::Stock) => UiTarget::Stock,
        Some(HomeGroup::Workholding) => page(SetupPage::Fixtures),
        Some(HomeGroup::Tools) => page(SetupPage::Tools),
        Some(HomeGroup::Machine) | None => page(SetupPage::Settings),
    };
    if section == Some(HomeGroup::Machine) {
        // Machine shares its Browser target with the whole setup. Register
        // that page's first prompt now, so it cannot replace the operator's
        // choice next frame. Review still offers any pending stock question.
        let _ = super::ask(state, &target, ctx);
    }
    crate::actions::target(state, target);
    focus(state, section);
}

/// None delegates to the complete, collapsible page, including its own
/// fold-to-fit, marks, explanations and advanced controls.
pub(super) fn strip(
    ui: &mut Ui,
    state: &mut State,
    ctx: Option<&str>,
    requested: Option<HomeGroup>,
    prompt: Option<HomeGroup>,
    pal: &Tokens,
) -> Option<HomeGroup> {
    if !milling::enabled(state)
        || ctx != setup::active(&state.world).as_deref()
        || part_in_spindle::work_kind(&state.world, ctx) != Kind::Mill
    {
        return None;
    }
    let _timer = crate::frame_cost::span("ui/milling.setup");
    if let Some(section) = requested {
        focus(state, Some(section));
    } else if let Some(next) = state.setup_groups.armed.or(prompt)
        && state.setup_groups.mill_focus().is_some_and(|s| s != next)
    {
        focus(state, Some(next));
    }
    let selected = state.setup_groups.mill_focus().map_or(MillTab::All, tab);
    if let Some(picked) = milling::strip(ui, pal, &TABS, selected) {
        let section = HomeGroup::ALL.into_iter().find(|&g| tab(g) == picked);
        navigate(state, ctx, section);
        ui.ctx().request_repaint();
    }
    if let Some(active) = state.setup_groups.mill_focus()
        && let Some(next) = review(ui, state, ctx, active)
    {
        navigate(state, ctx, Some(next));
        ui.ctx().request_repaint();
    }
    state.setup_groups.mill_focus()
}

/// Keep the checklist visible across tabs. Use the same explanations as
/// the expanded groups, including setup-specific post and offset refusals.
pub(super) fn review(
    ui: &mut Ui,
    state: &mut State,
    ctx: Option<&str>,
    active: HomeGroup,
) -> Option<HomeGroup> {
    let mut notes = Vec::new();
    for group in super::groups_for(Kind::Mill)
        .iter()
        .filter(|g| g.id != active)
    {
        let (check, summary) = (group.fact)(state, ctx);
        let lines = (group.says)(ui, state, ctx);
        if lines.is_empty() && !matches!(check, Check::Look | Check::Issue) {
            continue;
        }
        let hint = std::iter::once(summary)
            .chain(lines.into_iter().map(|l| l.text))
            .collect::<Vec<_>>()
            .join("\n");
        notes.push((group, hint));
    }
    if notes.is_empty() {
        return None;
    }
    let mut picked = None;
    let warn = crate::egui_app::colorvision::text_inks(ui, &state.session_prefs).warn;
    ui.horizontal_wrapped(|ui| {
        for (group, hint) in notes {
            let label = format!("Review {}", group.title);
            if ui
                .small_button(RichText::new(label).color(warn))
                .on_hover_text(hint)
                .clicked()
            {
                picked = Some(group.id);
            }
        }
    });
    picked
}

/// The same checklist fact as the folded heading, including the state in
/// words so the mark never depends on color.
pub(super) fn summary(
    ui: &mut Ui,
    group: &Group,
    check: Check,
    facts: &str,
    pal: &Tokens,
    warn: Color32,
) {
    let color = if matches!(check, Check::Issue | Check::Look) {
        warn
    } else {
        pal.text_dim
    };
    let text = format!("{} · {} · {facts}", group.title, check.words());
    layout::list_row(ui, RichText::new(&text).color(color)).on_hover_text(text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setup_tab_stops_a_hidden_pick_but_keeps_another_setup_independent() {
        let mut state = State::new();
        let target = crate::state::UiTarget::None;
        state.setup_groups.follow(&target, "Face");
        state.wcs_ui.pick_anchor = true;
        focus(&mut state, Some(HomeGroup::WorkZero));
        assert!(state.wcs_ui.pick_anchor);
        focus(&mut state, Some(HomeGroup::Stock));
        assert!(!state.wcs_ui.pick_anchor);
        state.setup_groups.follow(&target, "Reverse");
        assert_eq!(state.setup_groups.mill_focus(), Some(HomeGroup::Machine));
        focus(&mut state, None);
        state.setup_groups.follow(&target, "Face");
        assert_eq!(state.setup_groups.mill_focus(), Some(HomeGroup::Stock));
        state
            .setup_groups
            .follow(&crate::state::UiTarget::Wcs, "Face");
        assert_eq!(state.setup_groups.mill_focus(), Some(HomeGroup::WorkZero));
        state.setup_groups.follow(&target, "Reverse");
        assert_eq!(state.setup_groups.mill_focus(), None);
    }
}
