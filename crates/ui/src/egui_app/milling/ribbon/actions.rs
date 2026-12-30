//! The milling ribbon calls the same commands as the browser, menus and standard strip.
//! The drawings are original CamCraft miniatures. No operation depends on a registry index.

use crate::egui_app::{
    guided_setup,
    panes::{self, Cmd},
    viewport_bar::{self, Nav},
};
use crate::state::{CommandKind, SetupPage, State, UiTarget};
use camcraft_app::machine::Kind;
use camcraft_app::operation::{KindInfo, OpType};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Command(Cmd),
    Page(SetupPage),
    Sheets,
    NewSetup,
    Machine(Kind),
    Search,
}

use Action::*;

impl Action {
    pub(super) fn name(self, state: &State) -> String {
        match self {
            Command(Cmd::Nav(Nav::PickThrough)) => "Select through",
            Command(Cmd::Nav(Nav::Move)) => "Move part",
            Command(Cmd::Nav(Nav::Rotate)) => "Rotate part",
            Command(Cmd::Tools) => "Tool library",
            Command(Cmd::Origin) => "Work origin (WCS)",
            Command(Cmd::Post) => "Post process",
            Command(cmd) => return panes::row_text(cmd, state),
            Page(SetupPage::Settings) => "Setup",
            Page(SetupPage::Machine) => "Machines",
            Page(SetupPage::Fixtures) => "Workholding",
            Page(SetupPage::Tools) => "Setup tools",
            Page(SetupPage::Post) => "NC program settings",
            NewSetup => "Guided setup…",
            Sheets => "Export setup sheets…",
            Search => "Search commands",
            Machine(kind) => {
                return camcraft_app::machine_modes::mode_row(kind).map_or_else(
                    || kind.label().to_owned(),
                    |(_, name, machine)| format!("{name} · {machine}"),
                );
            }
        }
        .to_owned()
    }

    pub(super) fn glyph(self) -> &'static str {
        match self {
            Command(Cmd::Create(i)) => KindInfo::ALL.get(i).map_or("tool", |k| strategy(k.ty)),
            Command(Cmd::Tools) | Page(SetupPage::Tools) => "library",
            Command(Cmd::Stock) => "stock",
            Command(Cmd::Origin) => "origin",
            Command(Cmd::Delete) => "delete",
            Command(Cmd::Copy) => "duplicate",
            Command(Cmd::Paste) => "paste",
            Command(Cmd::Undo) => "undo",
            Command(Cmd::Redo) => "redo",
            Command(Cmd::Paths) => "passes",
            Command(Cmd::Deviate) => "deviate",
            Command(Cmd::Run | Cmd::RegenerateAll | Cmd::RegenerateStale) => "generate",
            Command(Cmd::Post) => "post",
            Command(Cmd::Simulate) => "simulate",
            Command(Cmd::Measure) => "measure",
            Command(Cmd::Frame) => "frame",
            Command(Cmd::ApplyCutRecipe) => "templates",
            Command(Cmd::Settings | Cmd::Theme | Cmd::View) => "manage",
            Command(Cmd::Nav(Nav::Move)) => "move",
            Command(Cmd::Nav(Nav::Rotate)) => "rotate",
            Command(Cmd::Nav(Nav::PickThrough)) | Search => "select",
            Page(SetupPage::Machine) | Machine(_) => "machine",
            Page(SetupPage::Post) => "ncprogram",
            Page(SetupPage::Fixtures) => "fixture",
            Sheets => "sheet",
            _ => "setup",
        }
    }

    pub(super) fn key(self) -> Option<String> {
        match self {
            Search => Some("S".into()),
            Command(cmd) => panes::table::key_hint(cmd),
            _ => None,
        }
    }

    pub(super) fn tip(self, state: &State) -> String {
        match self {
            Command(cmd) => {
                return panes::disabled_reason(cmd, state)
                    .map_or_else(|| panes::tip_of(cmd, state), str::to_owned);
            }
            Machine(kind) if camcraft_app::machine::kind_of(&state.world) == kind => {
                "Current machine type"
            }
            Machine(_) => {
                return format!(
                    "Switch this setup’s machine to {} (undoable)",
                    self.name(state)
                );
            }
            Search => "Search commands (S)",
            Page(SetupPage::Machine) => "Machines and machine library",
            Page(SetupPage::Fixtures) => "Setup fixtures and workholding",
            Page(SetupPage::Post) => "Post processor and work offset for the active setup",
            Sheets => state
                .browser_refusal_of(&CommandKind::SetupSheetDialog)
                .unwrap_or("Export setup sheets"),
            _ => return self.name(state),
        }
        .to_owned()
    }

    pub(super) fn enabled(self, state: &State) -> bool {
        match self {
            Command(cmd) => panes::enabled(cmd, state),
            Sheets => state
                .browser_refusal_of(&CommandKind::SetupSheetDialog)
                .is_none(),
            _ => true,
        }
    }

    pub(super) fn checked(self, state: &State) -> Option<bool> {
        match self {
            Command(Cmd::Nav(nav)) => Some(viewport_bar::is_active(state, nav)),
            Command(Cmd::Measure) => Some(crate::measure_pick::collecting(state)),
            Command(cmd @ (Cmd::Simulate | Cmd::Deviate | Cmd::Paths | Cmd::Activate(_))) => {
                Some(panes::toggled(cmd, state))
            }
            Machine(k) => Some(camcraft_app::machine::kind_of(&state.world) == k),
            _ => None,
        }
    }

    pub(super) fn pinned(self, pins: &[usize]) -> bool {
        matches!(self, Command(Cmd::Create(i)) if pins.contains(&i))
    }

    /// Check availability again when invoked, including from a menu left open.
    pub(super) fn activate(self, state: &mut State, secondary: bool) {
        if secondary {
            if let Command(Cmd::Create(i)) = self {
                panes::toggle_pin(state, i);
            }
            return;
        }
        if !self.enabled(state) {
            if let Command(cmd @ Cmd::Create(_)) = self {
                panes::follow_gate(cmd, state);
            }
            return;
        }
        state.ribbon_more = None;
        state.ribbon_view.mode_open = false;
        match self {
            Command(cmd) => panes::run_cmd(cmd, state),
            Search => state.ribbon_view.open_search(),
            _ if state.hold_for_typing(move |s| self.activate(s, false)) => {}
            Machine(kind) => crate::machine_modes::set_machine_mode(state, kind),
            NewSetup => guided_setup::open(state),
            Sheets => state.pending.push_back(CommandKind::SetupSheetDialog),
            Page(page) => {
                let name = camcraft_app::setup::active(&state.world).unwrap_or_default();
                crate::actions::target(state, UiTarget::SetupNode(name, page));
            }
        }
    }
}

pub(crate) fn strategy(ty: OpType) -> &'static str {
    use OpType::*;
    match ty {
        Face => "face",
        Pocket => "pocket",
        Slot | SlotUndercut | TrochoidalSlot => "slot",
        Adaptive2D | MultiAxisRough => "adaptive",
        Contour | Trace | Contour5D | MultiAxisContour => "contour",
        Offset2D => "horizontal",
        Engrave | VCarve => "tool",
        Chamfer2D | Deburr | MultiAxisDeburr => "chamfer",
        Drill => "drill",
        Bore | Circular => "bore",
        Thread => "thread",
        Probe => "probe",
        Pocket3D => "pocket3d",
        Finish3D | Parallel5D => "parallel",
        Swarf | AdvancedSwarf => "swarf",
        Flow5D | RotaryFlow => "flow",
        RotaryContour | RotaryParallel | RotaryOffset | RotaryGuided => "rotary",
        _ => "tool",
    }
}
