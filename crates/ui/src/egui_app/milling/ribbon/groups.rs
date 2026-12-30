//! Group and size the existing machine-filtered ribbon plan. The caption always
//! opens the full group, even when not all of its shortcuts fit on the strip.

use super::actions::Action::{self, Command as C, Machine, NewSetup, Page, Search, Sheets};
use crate::egui_app::panes::{Cmd, RowFacts};
use crate::egui_app::viewport_bar::Nav;
use crate::state::SetupPage;
use camcraft_app::machine::Kind;
use camcraft_app::operation::{KindInfo, OpType, Section};

pub(super) struct Group {
    pub title: &'static str,
    pub menu: Vec<Action>,
    pub buttons: Vec<Action>,
    pub width: f32,
}

impl Group {
    fn new(title: &'static str, width: f32, buttons: &[Action], more: &[Action]) -> Self {
        let mut menu = buttons.to_vec();
        menu.extend_from_slice(more);
        Self {
            title,
            menu,
            buttons: buttons.to_vec(),
            width,
        }
    }

    fn minimum(&self) -> f32 {
        // Reserve lettering and the arrow before distributing space to icons.
        (self.title.len() as f32 * 7.2 + 22.0).max(44.0)
    }
}

fn kind(action: Action) -> Option<OpType> {
    if let C(Cmd::Create(i)) = action {
        return KindInfo::ALL.get(i).map(|k| k.ty);
    }
    None
}

/// Keep every kind in CamCraft's registry. A primary shortcut just moves a
/// kind toward the front on wide screens. Explicit user pins take precedence.
fn prefer(actions: &mut [Action], preferred: &[OpType], pins: &[usize]) {
    actions.sort_by_key(|a| {
        if let C(Cmd::Create(i)) = a
            && let Some(pos) = pins.iter().position(|p| p == i)
        {
            return pos;
        }
        let priority = preferred
            .iter()
            .position(|t| Some(*t) == kind(*a))
            .unwrap_or(preferred.len());
        pins.len() + priority
    });
}

pub(super) fn groups(facts: &RowFacts, pins: &[usize]) -> Vec<Group> {
    use OpType::*;
    let probe = facts
        .families
        .iter()
        .filter(|f| f.section == Section::Probing)
        .flat_map(|f| f.kinds.iter().copied())
        .map(|i| C(Cmd::Create(i)))
        .collect::<Vec<_>>();
    let mut setup = Group::new(
        "SETUP",
        131.0,
        &[C(Cmd::Setups), Page(SetupPage::Post), C(Cmd::Origin)],
        &[
            NewSetup,
            C(Cmd::Stock),
            Page(SetupPage::Fixtures),
            C(Cmd::Tools),
        ],
    );
    setup.menu.extend_from_slice(&probe);
    if facts.setups > 1 {
        setup
            .menu
            .extend((0..facts.setups).map(|n| C(Cmd::Activate(n))));
    }
    let mut result = vec![setup];
    for family in &facts.families {
        let (title, width, count, primary): (_, f32, usize, &[OpType]) = match family.section {
            Section::Mill2D => ("2D", 97.0, 2, &[Face, Contour]),
            Section::Mill3D => ("3D", 144.0, 3, &[Pocket3D, Finish3D]),
            Section::Drilling => ("DRILLING", 97.0, 2, &[Drill, Bore]),
            Section::MultiAxis => ("MULTI-AXIS", 105.0, 2, &[Swarf, RotaryContour]),
            Section::Probing => continue,
            other => (other.label(), 97.0, 2, &[]),
        };
        let mut menu: Vec<_> = family.kinds.iter().map(|&i| C(Cmd::Create(i))).collect();
        let mut buttons = menu.clone();
        prefer(&mut buttons, primary, pins);
        let pinned = buttons.iter().take_while(|a| a.pinned(pins)).count();
        buttons.truncate(count.max(pinned));
        if family.section == Section::Mill2D {
            prefer(
                &mut menu,
                &[Adaptive2D, Pocket, Face, Contour, Slot, Trace],
                pins,
            );
        } else if family.section == Section::Drilling {
            menu.extend_from_slice(&probe);
        }
        let width = width.max(44.0 * buttons.len() as f32);
        result.push(Group {
            title,
            menu,
            buttons,
            width,
        });
    }

    result.push(Group::new(
        "MODIFY",
        226.0,
        &[
            C(Cmd::Nav(Nav::Move)),
            C(Cmd::Delete),
            C(Cmd::Nav(Nav::Rotate)),
            C(Cmd::Copy),
            C(Cmd::Paste),
        ],
        &[C(Cmd::Undo), C(Cmd::Redo)],
    ));
    result.push(Group::new(
        "ACTIONS",
        184.0,
        &[C(Cmd::Run), C(Cmd::Simulate), Sheets, C(Cmd::Post)],
        &[
            C(Cmd::RegenerateStale),
            C(Cmd::RegenerateAll),
            C(Cmd::Deviate),
            C(Cmd::Paths),
        ],
    ));
    let mut manage = Group::new(
        "MANAGE",
        267.0,
        &[
            C(Cmd::Tools),
            Page(SetupPage::Machine),
            C(Cmd::ApplyCutRecipe),
            Page(SetupPage::Post),
            Page(SetupPage::Fixtures),
        ],
        &[Page(SetupPage::Tools), C(Cmd::Settings)],
    );
    manage.buttons.extend_from_slice(&probe);
    manage.menu.extend_from_slice(&probe);
    prefer(&mut manage.buttons, &[], pins);
    result.push(manage);
    let mut inspect = Group::new(
        "INSPECT",
        85.0,
        &[C(Cmd::Measure)],
        &[C(Cmd::Deviate), C(Cmd::Paths)],
    );
    inspect.menu.extend_from_slice(&probe);
    result.push(inspect);
    result.push(Group::new(
        "SELECT",
        73.0,
        &[C(Cmd::Nav(Nav::PickThrough))],
        &[
            C(Cmd::Frame),
            C(Cmd::Nav(Nav::Move)),
            C(Cmd::Nav(Nav::Rotate)),
        ],
    ));
    result
}

/// Each workflow menu is a live set of commands. Merely opening a workflow
/// never changes machines. A user must pick a particular machine to switch.
pub(super) fn workflows(groups: &[Group]) -> Vec<(&'static str, Vec<Action>)> {
    let modes: Vec<_> = crate::machine_modes::MACHINE_MODES
        .iter()
        .map(|&(k, ..)| Machine(k))
        .collect();
    let (turning, fabrication) = modes
        .iter()
        .copied()
        .filter(|m| *m != Machine(Kind::Mill))
        .partition(|m| matches!(m, Machine(Kind::Lathe | Kind::MillTurn)));
    let inspection = groups
        .iter()
        .find(|g| g.title == "INSPECT")
        .map(|g| g.menu.clone())
        .unwrap_or_default();
    vec![
        ("MANUFACTURE", modes),
        (
            "MILLING",
            vec![
                C(Cmd::Setups),
                NewSetup,
                C(Cmd::Stock),
                C(Cmd::Origin),
                C(Cmd::Tools),
                C(Cmd::Run),
                C(Cmd::Simulate),
                C(Cmd::Post),
            ],
        ),
        ("TURNING", turning),
        ("INSPECTION", inspection),
        ("FABRICATION", fabrication),
        (
            "UTILITIES",
            vec![
                Search,
                C(Cmd::Tools),
                Page(SetupPage::Machine),
                C(Cmd::View),
                C(Cmd::Theme),
                C(Cmd::Settings),
            ],
        ),
        (
            "AUTOMATION",
            vec![
                C(Cmd::ApplyCutRecipe),
                C(Cmd::RegenerateStale),
                C(Cmd::RegenerateAll),
            ],
        ),
    ]
}

/// The narrowest windows get a More menu. No command is lost in a resize.
pub(super) fn fit(groups: &mut Vec<Group>, space: f32) {
    let mut min = groups.iter().map(Group::minimum).sum::<f32>();
    if space < min {
        let mut tail = Group::new("MORE", 62.0, &[], &[]);
        min += tail.minimum();
        while min > space
            && let Some(group) = groups.pop()
        {
            min -= group.minimum();
            tail.menu.splice(0..0, group.menu);
        }
        let mut seen = Vec::new();
        tail.menu.retain(|a| {
            if seen.contains(a) {
                return false;
            }
            seen.push(*a);
            true
        });
        groups.push(tail);
    }
    let ideal = groups.iter().map(|g| g.width).sum::<f32>();
    let fraction = ((space - min) / (ideal - min).max(1.0)).clamp(0.0, 1.0);
    for group in groups {
        let width = group.minimum() + fraction * (group.width - group.minimum());
        group.width = width.floor().min(space.max(1.0));
        let count = ((group.width - 4.0) / 33.0).floor().max(1.0) as usize;
        if group.title == "ACTIONS" && count < group.buttons.len() {
            group.buttons.retain(|a| *a != Sheets);
        }
        group.buttons.truncate(count);
    }
}
