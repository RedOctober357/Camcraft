//! Compact milling tabs for operation controls and setup pages. Original fork design and glyphs.

use egui::{
    Align2, FontId, Key, Modifiers, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2,
    vec2,
};

use super::{Tokens, glyphs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum MillTab {
    Setup,
    Stock,
    Post,
    Machine,
    WorkZero,
    Tools,
    Holding,
    Tool,
    Axis,
    Geometry,
    Heights,
    Passes,
    Cycle,
    Linking,
    Accuracy,
    Results,
    All,
}

impl MillTab {
    /// The existing name is also the accessible name of an icon-only tab.
    fn appearance(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Setup => ("Setup", "wcs", "Machine, work coordinates and fixtures"),
            Self::Stock => ("Stock", "stock", "Stock dimensions and material"),
            Self::Post => ("Post Process", "ncprogram", "Output and work offset"),
            Self::Machine => ("Machine", "machine", "Machine and post"),
            Self::WorkZero => ("Work zero", "wcs", "Orientation, origin and work offset"),
            Self::Tools => ("Tools", "library", "Setup tools and tool library"),
            Self::Holding => ("Holding", "fixture", "Workholding and fixtures"),
            Self::Tool => ("Tool", "tool", "Cutter, coolant, speeds and feeds"),
            Self::Axis => (
                "Tool Orientation",
                "axis",
                "Indexed tool axis and plane origin (3+2)",
            ),
            Self::Geometry => ("Geometry", "geometry", "Source and selections"),
            Self::Heights => ("Heights", "heights", "Clearance, top and bottom references"),
            Self::Passes => ("Passes", "passes", "Cutting passes"),
            Self::Cycle => ("Cycle", "drill", "Cycle settings for drilling"),
            Self::Linking => ("Linking", "linking", "Entry, leads and exit"),
            Self::Accuracy => ("Accuracy", "measure", "Tolerance and output"),
            Self::Results => ("Results", "probe", "Probe action and tolerance"),
            Self::All => ("All", "dots", "Show the full list of groups"),
        }
    }

    fn setup(self) -> bool {
        matches!(
            self,
            Self::Setup
                | Self::Stock
                | Self::Post
                | Self::Machine
                | Self::WorkZero
                | Self::Tools
                | Self::Holding
        )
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
    let width = ui.available_width().max(1.0);
    let font = FontId::proportional(13.0);
    let named = tabs.iter().any(|tab| tab.setup());
    let measure = |tab: MillTab| {
        if !named {
            return 30.0;
        }
        let (title, _, _) = tab.appearance();
        let label = ui
            .painter()
            .layout_no_wrap(title.to_owned(), font.clone(), pal.text)
            .size()
            .x
            .ceil();
        label + 41.0
    };
    let widths: Vec<_> = tabs.iter().copied().map(measure).collect();
    let per_row = columns(&widths, width);
    let rows = tabs.len().div_ceil(per_row);
    let mut selected = None;
    let mut focus = None;
    let row_h = 29.0;
    let (area, _) = ui.allocate_exact_size(vec2(width, row_h * rows as f32), Sense::hover());
    let edge = Stroke::new(1.0, pal.border);
    ui.painter().rect_filled(area, 0.0, pal.ink_alt);
    for (n, line) in tabs.chunks(per_row).enumerate() {
        let top = area.top() + n as f32 * row_h;
        let first = n * per_row;
        let mut x = area.left();
        ui.painter().hline(area.x_range(), top + row_h - 0.5, edge);
        for (slot, tab) in line.iter().copied().enumerate() {
            let index = first + slot;
            let cell = widths.get(index).copied().unwrap_or(30.0).min(width);
            let rect = Rect::from_min_size(pos2(x, top), vec2(cell, row_h));
            x = rect.right();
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
            let p = ui.painter_at(rect);
            let line = rect.shrink(0.5);
            if current {
                p.rect_filled(rect, 0.0, pal.ink_alt);
                p.line_segment([line.left_bottom(), line.left_top()], edge);
                p.line_segment([line.left_top(), line.right_top()], edge);
                p.line_segment([line.right_top(), line.right_bottom()], edge);
            } else {
                let fill = if response.hovered() {
                    pal.field_hover
                } else {
                    pal.text.gamma_multiply(0.065)
                };
                p.rect_filled(rect.shrink2(vec2(0.5, 1.0)), 0.0, fill);
            }
            if response.has_focus() {
                p.rect_stroke(
                    rect.shrink(1.5),
                    1.0,
                    Stroke::new(1.0, pal.selection_stroke),
                    StrokeKind::Inside,
                );
            }
            let center = if named {
                p.text(
                    pos2(rect.left() + 31.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    font.clone(),
                    pal.text,
                );
                pos2(rect.left() + 15.5, rect.center().y)
            } else {
                rect.center()
            };
            if tab == MillTab::All {
                for dx in [-5.0, 0.0, 5.0] {
                    p.circle_filled(center + vec2(dx, 0.0), 1.5, pal.text);
                }
            } else if rect.width() >= 18.0 {
                glyphs::paint(ui, Rect::from_center_size(center, vec2(18.0, 18.0)), icon);
            }
            response.on_hover_text(format!("{label}\n{tip}"));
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
