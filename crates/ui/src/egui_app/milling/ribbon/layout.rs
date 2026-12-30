//! Cache only the presentation of the machine-filtered plan. Gates, toggle
//! states, setup names, key hints and refusal text are read when a control draws.

use super::{Action, Door, Group, arrange, groups};
use crate::egui_app::panes::{Cmd, RowFacts};
use crate::state::State;
use egui::{Rect, Ui, pos2, vec2};
use std::sync::Arc;

pub(super) struct Workflow {
    pub title: &'static str,
    pub items: Vec<Action>,
    pub rect: Rect,
    pub style: Door,
}

pub(super) struct Plan {
    facts: RowFacts,
    width: u32,
    pub pins: Vec<usize>,
    pub start: f32,
    pub groups: Vec<Group>,
    pub workflows: Vec<Workflow>,
}

#[cfg(test)]
pub(super) const FITS: &str = "milling.ribbon.layout.fits";

pub(super) fn plan(ui: &Ui, state: &State, width: f32) -> Arc<Plan> {
    let key = ui.make_persistent_id("mill-ribbon-fit");
    let mut facts = RowFacts::read(state);
    arrange(&mut facts.families);
    let pins = camcraft_app::ribbon::pinned_of(&state.world);
    if let Some(last) = ui.data(|d| d.get_temp::<Arc<Plan>>(key))
        && last.width == width.to_bits()
        && last.facts == facts
        && last.pins == pins
    {
        return last;
    }
    let mut groups = groups::groups(&facts, &pins);
    let wide = width >= 700.0;
    let start = if wide { 135.0 } else { 5.0 };
    let mut left = start;
    let mut workflows = Vec::new();
    for (title, mut items) in groups::workflows(&groups) {
        let (rect, style) = if title == "MANUFACTURE" {
            let rect = if wide {
                Rect::from_min_size(pos2(10.0, 12.0), vec2(115.0, 62.0))
            } else {
                left += 125.0;
                items.extend([
                    Action::Search,
                    Action::Command(Cmd::View),
                    Action::Command(Cmd::Theme),
                    Action::Command(Cmd::Settings),
                ]);
                Rect::from_min_size(pos2(5.0, 1.0), vec2(119.0, 22.0))
            };
            (rect, Door::Workspace)
        } else {
            let w = title.len() as f32 * 7.5 + 24.0;
            if left + w > width {
                break;
            }
            let rect = Rect::from_min_size(pos2(left, 1.0), vec2(w, 22.0));
            left += w;
            (rect, Door::Workflow)
        };
        workflows.push(Workflow {
            title,
            items,
            rect,
            style,
        });
    }
    groups::fit(&mut groups, width - start - 5.0);
    let plan = Arc::new(Plan {
        facts,
        pins,
        groups,
        start,
        workflows,
        width: width.to_bits(),
    });
    #[cfg(test)]
    ui.data_mut(|d| *d.get_temp_mut_or_default::<u64>(egui::Id::unique(FITS)) += 1);
    ui.data_mut(|d| d.insert_temp(key, Arc::clone(&plan)));
    plan
}
