//! Fixed section selectors for mill setup and operation pages. Original layout with CamCraft's bundled glyphs.

use egui::{
    Align2, FontId, Key, Modifiers, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2,
    vec2,
};

use super::super::icons::{Icon, IconSet};
use super::super::painted::UV_FULL;
use super::Tokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum MillTab {
    Machine,
    Stock,
    WorkZero,
    Tools,
    Holding,
    Tool,
    Geometry,
    Heights,
    Passes,
    Linking,
    Accuracy,
    Results,
    All,
}

impl MillTab {
    fn appearance(self) -> (&'static str, Icon, &'static str) {
        match self {
            Self::Machine => ("Machine", Icon::Machine, "Machine and post"),
            Self::Stock => ("Stock", Icon::Stock, "Stock dimensions and material"),
            Self::WorkZero => (
                "Work zero",
                Icon::WorkOffset,
                "Orientation, origin and work offset",
            ),
            Self::Tools => ("Tools", Icon::Tools, "Setup tools and tool library"),
            Self::Holding => ("Holding", Icon::Fixture, "Workholding and fixtures"),
            Self::Tool => (
                "Tool",
                Icon::ToolEndMill,
                "Cutter, coolant, speeds and feeds",
            ),
            Self::Geometry => ("Geometry", Icon::Model, "Geometry and selections"),
            Self::Heights => (
                "Heights",
                Icon::Stock,
                "Clearance, top and bottom references",
            ),
            Self::Passes => ("Passes", Icon::Pocket, "Cutting passes"),
            Self::Linking => ("Linking", Icon::Toolpaths, "Entry, leads and exit"),
            Self::Accuracy => ("Accuracy", Icon::FrameAll, "Accuracy and output"),
            Self::Results => ("Results", Icon::Probe, "Probe result and tolerance"),
            Self::All => ("All", Icon::OpGroup, "Show the original scrolling groups"),
        }
    }
}

/// Balance rows at the largest size that fits every title. A fixed
/// breakpoint can clip e.g. Geometry on a resized property pane.
fn columns(widths: &[f32], width: f32) -> usize {
    let n = widths.len();
    (1..=n)
        .map(|rows| n.div_ceil(rows))
        .find(|&per_row| {
            widths
                .chunks(per_row)
                .all(|row| row.iter().sum::<f32>() <= width)
        })
        .unwrap_or(1)
}

/// Keep every section reachable without horizontal scrolling. At narrow
/// widths wrap before shortening a label or shrinking text.
pub(crate) fn strip(
    ui: &mut Ui,
    pal: &Tokens,
    tabs: &[MillTab],
    active: MillTab,
) -> Option<MillTab> {
    if tabs.is_empty() {
        return None;
    }
    let _timer = crate::frame_cost::span("ui/milling.tabs");
    let icons = IconSet::from_ctx(ui.ctx());
    let width = ui.available_width().max(1.0);
    let font = FontId::proportional(11.5);
    let measure = |tab: MillTab| {
        let (title, _, _) = tab.appearance();
        (ui.painter()
            .layout_no_wrap(title.to_owned(), font.clone(), pal.text)
            .size()
            .x
            .ceil()
            + 9.0)
            .max(32.0)
    };
    let widths: Vec<_> = tabs.iter().copied().map(measure).collect();
    let per_row = columns(&widths, width);
    let rows = tabs.len().div_ceil(per_row);
    let mut selected = None;
    let mut focus = None;
    let row_h = if icons.is_some() && rows == 1 {
        48.0
    } else {
        28.0
    };
    let (area, _) = ui.allocate_exact_size(vec2(width, row_h * rows as f32), Sense::hover());
    ui.painter().rect_filled(area, pal.radius_widget, pal.well);
    for (n, line) in tabs.chunks(per_row).enumerate() {
        let first = n * per_row;
        let sum: f32 = widths.iter().skip(first).take(line.len()).sum();
        let extra = (width - sum) / line.len() as f32;
        let mut x = area.left();
        for (slot, tab) in line.iter().copied().enumerate() {
            let index = first + slot;
            let cell = widths.get(index).copied().unwrap_or_default() + extra;
            let right = if slot + 1 == line.len() {
                area.right()
            } else {
                x + cell
            };
            let rect = Rect::from_min_size(
                pos2(x, area.top() + n as f32 * row_h),
                vec2(right - x, row_h),
            );
            x = right;
            let (label, icon, tip) = tab.appearance();
            let id = ui.make_persistent_id(("mill_section", tab));
            let response = ui.interact(rect, id, Sense::click());
            let current = tab == active;
            let name = format!("{label} tab");
            response.widget_info(|| {
                WidgetInfo::selected(Role::Button, ui.is_enabled(), current, name.as_str())
            });
            ui.ctx().accesskit_node_builder(id, |node| {
                node.set_role(egui::accesskit::Role::Tab);
                node.set_selected(current);
                node.set_label(name);
            });
            if response.clicked() {
                response.request_focus();
                selected = Some(tab);
            }
            if response.has_focus() {
                let next = ui.input_mut(|i| {
                    if i.consume_key(Modifiers::NONE, Key::ArrowRight) {
                        Some((index + 1) % tabs.len())
                    } else if i.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                        Some(if index == 0 {
                            tabs.len() - 1
                        } else {
                            index - 1
                        })
                    } else {
                        None
                    }
                });
                if let Some(new_tab) = next.and_then(|i| tabs.get(i)).copied() {
                    selected = Some(new_tab);
                    focus = Some(ui.make_persistent_id(("mill_section", new_tab)));
                }
            }
            let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            if current || response.hovered() {
                p.rect_filled(
                    rect,
                    pal.radius_widget,
                    if current {
                        pal.selection_bg
                    } else {
                        pal.field_hover
                    },
                );
            }
            if current {
                p.hline(
                    rect.x_range(),
                    rect.bottom() - 1.0,
                    Stroke::new(2.0, pal.selection_stroke),
                );
            }
            if response.has_focus() {
                p.rect_stroke(
                    rect.shrink(1.0),
                    2.0,
                    Stroke::new(1.0, pal.text),
                    StrokeKind::Inside,
                );
            }
            let ink = if current || response.hovered() {
                pal.text
            } else {
                pal.text_dim
            };
            let mut center = rect.center();
            if row_h > 30.0
                && let Some(texture) = icons.as_ref().and_then(|set| set.texture(icon))
            {
                p.image(
                    texture.id(),
                    Rect::from_center_size(center - vec2(0.0, 8.0), vec2(19.0, 19.0)),
                    UV_FULL,
                    ink,
                );
                center.y += 11.0;
            }
            p.text(center, Align2::CENTER_CENTER, label, font.clone(), ink);
            response.on_hover_text(tip);
        }
    }
    if let Some(id) = focus {
        // Consuming an arrow does not cancel the directional focus search
        // queued at frame start. Move once, even on consecutive key repeats.
        ui.memory_mut(|m| {
            m.move_focus(egui::FocusDirection::None);
            m.request_focus(id);
        });
    }
    ui.add_space(3.0);
    selected
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_app::test_harness::Harness;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn narrow_mill_tabs_wrap_and_keep_keyboard_navigation() {
        use MillTab::*;
        let tabs = [Tool, Geometry, Heights, Passes, Linking, Accuracy, All];
        assert_eq!(
            columns(&[36.0, 67.0, 56.0, 50.0, 48.0, 57.0, 32.0], 205.0),
            3
        );
        let mut h = Harness::builder()
            .with_size(vec2(216.0, 240.0))
            .build_ui_state(
                move |ui, active: &mut MillTab| {
                    if let Some(next) = strip(ui, &Tokens::DARK, &tabs, *active) {
                        *active = next;
                    }
                },
                Tool,
            );
        h.run_steps(3);
        for tab in tabs {
            let name = format!("{} tab", tab.appearance().0);
            h.get_by_role_and_label(egui::accesskit::Role::Tab, &name)
                .click();
            h.run_steps(2);
            assert_eq!(*h.state(), tab);
        }
        for (arrow, tab) in [
            (Key::ArrowRight, Tool),
            (Key::ArrowLeft, All),
            (Key::ArrowLeft, Accuracy),
        ] {
            h.key_press(arrow);
            h.run_steps(2);
            assert_eq!(*h.state(), tab);
        }
        for tab in [All, Tool, Geometry, Heights, Passes] {
            h.event(egui::Event::Key {
                key: Key::ArrowRight,
                physical_key: None,
                pressed: true,
                repeat: tab != All,
                modifiers: Modifiers::NONE,
            });
            h.step();
            assert_eq!(*h.state(), tab);
        }
    }
}
