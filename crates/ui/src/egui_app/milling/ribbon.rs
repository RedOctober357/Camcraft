//! Milling ribbon presentation. Original fork layout using CamCraft's machine-filtered commands, menus and pin order.

use crate::ribbon_tabs::Family;
use camcraft_app::operation::Section;

use crate::egui_app::{panes, theme};
use crate::state::State;
use egui::{
    Align2, FontId, Popup, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

mod actions;
#[cfg(test)]
mod behavior;
mod controls;
mod groups;
mod layout;

use actions::Action;
pub(crate) use actions::strategy;
use controls::Controls;
use groups::Group;

/// Expanded desktop milling strip. The standard and folded presentations
/// retain their own layout and share the same machine and command model.
pub(crate) fn show(ui: &mut Ui, state: &mut State) {
    let _span = crate::frame_cost::span("ui/milling.ribbon");
    panes::take_search_key(ui, state);
    let pal = theme::current();
    let panel = Rect::from_min_size(ui.cursor().min, ui.available_size());
    let p = ui.painter();
    p.rect_filled(panel, 0.0, pal.ink_alt);
    p.line_segment(
        [panel.left_bottom(), panel.right_bottom()],
        Stroke::new(1.0, pal.border),
    );

    let plan = layout::plan(ui, state, panel.width());
    let controls = Controls {
        pal: &pal,
        pins: &plan.pins,
    };
    for workflow in &plan.workflows {
        let rect = workflow.rect.translate(panel.min.to_vec2());
        controls.door(
            ui,
            state,
            rect,
            workflow.title,
            &workflow.items,
            workflow.style,
        );
    }
    let mut x = panel.left() + plan.start;
    for (index, group) in plan.groups.iter().enumerate() {
        let rect = Rect::from_min_max(
            pos2(x, panel.top() + 24.0),
            pos2(x + group.width, panel.bottom() - 1.0),
        );
        if index != 0 {
            p.line_segment(
                [
                    rect.left_top() + vec2(0.0, 3.0),
                    rect.left_bottom() - vec2(0.0, 4.0),
                ],
                Stroke::new(1.0, pal.border),
            );
        }
        controls.group(ui, state, rect, group);
        x += group.width;
    }
    ui.allocate_rect(panel, Sense::hover());
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Door {
    Workspace,
    Workflow,
    Group,
}

impl Controls<'_> {
    fn group(&self, ui: &Ui, state: &mut State, rect: Rect, group: &Group) {
        let split = rect.bottom() - 20.0;
        let width = (rect.width() - 6.0) / group.buttons.len().max(1) as f32;
        for (i, &action) in group.buttons.iter().enumerate() {
            let x = rect.left() + 3.0 + width * i as f32;
            let target = Rect::from_min_max(pos2(x, rect.top()), pos2(x + width, split));
            let id = ui.make_persistent_id(("mill-button", group.title, i));
            self.button(ui, state, action, target, id);
        }
        let caption = if group.buttons.is_empty() {
            rect
        } else {
            Rect::from_min_max(pos2(rect.left() + 1.0, split), rect.max)
        };
        self.door(ui, state, caption, group.title, &group.menu, Door::Group);
    }

    fn door(
        &self,
        ui: &Ui,
        state: &mut State,
        rect: Rect,
        title: &str,
        items: &[Action],
        style: Door,
    ) {
        let pal = self.pal;
        let response = ui.interact(
            rect,
            ui.make_persistent_id(("mill-menu", title)),
            Sense::click(),
        );
        let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
        let name = if style == Door::Workspace {
            "Machine mode: Milling"
        } else {
            title
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        self.highlight(ui, &response, open);
        let p = ui.painter_at(rect);
        if style == Door::Workspace {
            p.rect_stroke(
                rect,
                2.0,
                Stroke::new(1.0, pal.text_faint),
                StrokeKind::Inside,
            );
        }
        let arrow = style != Door::Workflow;
        let font = FontId::proportional(if arrow { 11.5 } else { 12.0 });
        let label = p.text(
            rect.center() - vec2(if arrow { 5.5 } else { 0.0 }, 0.0),
            Align2::CENTER_CENTER,
            title,
            font,
            pal.text,
        );
        if arrow {
            let dot = pos2(label.right() + 7.0, rect.center().y);
            p.add(egui::Shape::convex_polygon(
                vec![
                    dot + vec2(-3.2, -1.5),
                    dot + vec2(3.2, -1.5),
                    dot + vec2(0.0, 2.0),
                ],
                pal.text_dim,
                Stroke::NONE,
            ));
        } else if title == "MILLING" {
            let y = rect.bottom() - 1.0;
            p.line_segment(
                [pos2(label.left() - 3.0, y), pos2(label.right() + 3.0, y)],
                Stroke::new(2.0, pal.text),
            );
        }
        self.menu(ui, state, &response, title, items);
        if style == Door::Workspace {
            response.on_hover_text("Milling · choose the active setup’s machine type");
        }
    }
}

/// Reorder whole families, never their commands. Pinned commands stay
/// first. Do not introduce rotary commands when the machine hides them.
pub(in crate::egui_app) fn arrange(families: &mut [Family]) {
    families.sort_by_key(|f| match f.section {
        Section::Mill2D => 0,
        Section::Mill3D => 1,
        Section::Drilling => 2,
        Section::MultiAxis => 3,
        Section::Probing => 4,
        _ => 5,
    });
}

/// Leave a predictable set of primary cutters on a wide monitor. The
/// original fit still wins on small displays, and the menu keeps every
/// available operation. A single extra command takes the place of More.
pub(in crate::egui_app) fn limit(families: &[Family], pinned: &[usize], counts: &mut [usize]) {
    for (family, shown) in families.iter().zip(counts.iter_mut()) {
        let primary = match family.section {
            Section::Mill2D => 4,
            Section::Mill3D => 2,
            Section::Drilling => 3,
            Section::MultiAxis => 2,
            Section::Probing => 1,
            _ => continue,
        };
        let first = family
            .kinds
            .iter()
            .take_while(|id| pinned.contains(id))
            .count()
            .max(primary);
        if family.kinds.len() > first + 1 {
            *shown = (*shown).min(first);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ribbon_tabs::families;
    use camcraft_app::machine::Kind;

    #[test]
    fn mill_groups_keep_pinned_commands_and_rotary_availability() {
        let mut wide = families(Kind::Mill, true, &[]);
        let before = wide.clone();
        arrange(&mut wide);
        assert_eq!(wide.len(), before.len());
        assert!(before.iter().all(|f| wide.contains(f)));
        let order: Vec<_> = wide.iter().map(|f| f.section).collect();
        assert_eq!(
            order,
            [
                Section::Mill2D,
                Section::Mill3D,
                Section::Drilling,
                Section::MultiAxis,
                Section::Probing
            ]
        );
        let pins: Vec<_> = wide
            .first()
            .expect("2D")
            .kinds
            .iter()
            .copied()
            .take(6)
            .collect();
        let mut counts: Vec<_> = wide.iter().map(|f| f.kinds.len()).collect();
        limit(&wide, &pins, &mut counts);
        assert_eq!(counts.first(), Some(&6));
        let mut narrow = families(Kind::Mill, false, &pins);
        arrange(&mut narrow);
        assert!(narrow.iter().all(|f| f.section != Section::MultiAxis));
        let mut fitted = vec![1; narrow.len()];
        limit(&narrow, &pins, &mut fitted);
        assert!(fitted.iter().all(|n| *n == 1));
    }
}
