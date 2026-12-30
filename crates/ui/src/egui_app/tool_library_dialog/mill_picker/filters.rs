//! Foldable filter controls for tool kinds genuinely present in the
//! selected source. The unit switch changes this inspection only.

use super::controls::{chevron, cutter, edge, hit, line, tab, take, text, wash};
use super::{Session, categories};
use crate::egui_app::{browser_tree::kind_name, theme};
use crate::state::{State, ToolSource};
use camcraft_app::{tools::ToolKind, units::Unit};
use egui::{Rect, RichText, Role, ScrollArea, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2};

const BAR: f32 = 37.0;

pub(super) fn tabs(ui: &Ui, right: Rect, session: &mut Session) {
    let mut head = right.with_max_y(right.top() + BAR).shrink(1.0);
    for (name, info) in [("Filters", false), ("Info", true)] {
        if tab(ui, take(&mut head, 61.0), name, session.info == info) {
            session.info = info;
        }
    }
}

pub(super) fn under_tabs(rect: Rect) -> Rect {
    rect.with_min_y(rect.top() + BAR + 5.0)
        .shrink2(vec2(2.0, 1.0))
}

fn section(ui: &mut Ui, label: &str, default: bool) -> bool {
    let p = theme::current();
    let id = ui.make_persistent_id(("picker-fold", label));
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(default);
    let mut rect = line(ui, 32.0);
    ui.painter().rect_filled(rect, 0.0, edge());
    let r = hit(ui, rect, id, label, open);
    if r.clicked() {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_temp(id, open));
    }
    chevron(ui, take(&mut rect, 21.0), open);
    text(
        ui,
        rect,
        super::controls::heading(RichText::new(label)).color(if r.hovered() {
            p.accent_hover
        } else {
            p.text
        }),
    );
    ui.add_space(3.0);
    open
}

/// Use static shop order, never the fluctuating order of search hits.
const KINDS: &[ToolKind] = {
    use ToolKind::*;
    &[
        BallNose,
        BullNose,
        EndMill,
        Taper,
        Dovetail,
        Lollipop,
        TSlot,
        Keyseat,
        ThreadMill,
        ThreadMillSingle,
        FormMill,
        SpotDrill,
        CenterDrill,
        Drill,
        Tap,
        Reamer,
        Counterbore,
        Bore,
        Probe,
        Turning,
        Groove,
        Thread,
        Form,
        Torch,
        Laser,
        Wire,
        Electrode,
        Waterjet,
    ]
};

pub(super) fn kind_label(kind: ToolKind) -> String {
    match kind {
        ToolKind::EndMill => "Flat end mill".into(),
        ToolKind::BallNose => "Ball end mill".into(),
        ToolKind::BullNose => "Bull nose end mill".into(),
        _ => {
            let mut s = kind_name(kind).to_owned();
            if let Some(c) = s.get_mut(..1) {
                c.make_ascii_uppercase();
            }
            s
        }
    }
}

pub(super) fn draw(ui: &mut Ui, state: &mut State, source: ToolSource) {
    let hits = state.tool_hits(source, &state.tool_search.clone());
    let filter = &mut state.tool_list.shelf.filter;
    ScrollArea::vertical()
        .id_salt("tool-filters")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if section(ui, "Tool category", true) {
                let families = std::iter::once((None, "All categories")).chain(
                    categories::GROUPS
                        .iter()
                        .enumerate()
                        .map(|(i, (name, _))| (Some(i), *name)),
                );
                for (group, name) in families {
                    if choice(ui, name, filter.family == group, None) && filter.family != group {
                        filter.family = group;
                        filter.kinds.clear();
                    }
                }
            }
            ui.add_space(5.0);
            if section(ui, "Type", true) {
                let mut any = false;
                for &kind in KINDS {
                    let enabled = filter.kinds.contains(&kind);
                    let in_group = filter.family.is_none_or(|n| {
                        categories::GROUPS.get(n).is_some_and(|(_, group)| {
                            group.contains(&categories::category_of(kind))
                        })
                    });
                    if !enabled && (!in_group || !hits.rows.iter().any(|r| r.tool.kind == kind)) {
                        continue;
                    }
                    any = true;
                    if choice(ui, &kind_label(kind), enabled, Some(kind)) {
                        if enabled {
                            filter.kinds.retain(|&k| k != kind);
                        } else {
                            filter.kinds.push(kind);
                        }
                    }
                }
                if !any {
                    crate::egui_app::layout::note(ui, "No tools in this category.");
                }
            }
            ui.add_space(5.0);
            if section(ui, "Unit", false) {
                for (unit, name) in [
                    (None, "Document units"),
                    (Some(Unit::Millimeters), "Millimeters"),
                    (Some(Unit::Inches), "Inches"),
                ] {
                    if choice(ui, name, unit == filter.unit, None) {
                        filter.unit = unit;
                    }
                }
                crate::egui_app::layout::note(ui, "Display in this library only.");
            }
        });
}

fn choice(ui: &mut Ui, label: &str, active: bool, kind: Option<ToolKind>) -> bool {
    let p = theme::current();
    let radio = kind.is_none();
    let mut row = line(ui, if radio { 19.0 } else { 26.0 });
    let id = ui.make_persistent_id(("tool-filter", label));
    let r = ui.interact(row, id, egui::Sense::click());
    let role = if radio {
        Role::RadioButton
    } else {
        Role::CheckBox
    };
    r.widget_info(|| WidgetInfo::selected(role, ui.is_enabled(), active, label));
    if r.gained_focus() {
        r.scroll_to_me(None);
    }
    wash(ui, &r, r.has_focus());
    let mark = take(&mut row, 23.0).center();
    let stroke = (1.0, if active { p.text } else { p.text_faint });
    if radio {
        ui.painter().circle_stroke(mark, 5.5, stroke);
        if active {
            ui.painter().circle_filled(mark, 3.2, p.text);
        }
    } else {
        let box_ = Rect::from_center_size(mark, Vec2::splat(11.0));
        ui.painter()
            .rect_stroke(box_, 0.0, stroke, StrokeKind::Inside);
        if active {
            ui.painter().rect_filled(box_, 0.0, p.text);
            let tick = (1.4, p.ink_alt);
            let low = pos2(mark.x - 1.0, mark.y + 2.5);
            ui.painter()
                .line_segment([mark + vec2(-3.5, -0.5), low], tick);
            ui.painter()
                .line_segment([low, mark + vec2(3.5, -3.0)], tick);
        }
    }
    if let Some(kind) = kind {
        cutter(ui, take(&mut row, 30.0), kind);
    }
    text(ui, row, label);
    r.on_hover_text(label).clicked()
}
