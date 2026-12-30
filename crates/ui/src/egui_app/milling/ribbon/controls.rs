//! Native, keyboard-focusable ribbon controls and their menus. Both presentations
//! share the same availability, explanatory text and right-click pin gesture.

use super::actions::Action;
use crate::egui_app::{
    milling::glyphs,
    painted,
    panes::{self, Cmd},
    theme::Tokens,
};
use crate::state::State;
use egui::{
    Align2, FontId, Frame, Popup, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

pub(super) struct Controls<'a> {
    pub pal: &'a Tokens,
    pub pins: &'a [usize],
}

impl Controls<'_> {
    pub(super) fn highlight(&self, ui: &Ui, r: &Response, active: bool) {
        let p = ui.painter();
        if active || r.is_pointer_button_down_on() {
            p.rect_filled(r.rect, 1.0, self.pal.selection_bg);
        } else if r.hovered() {
            p.rect_filled(r.rect, 1.0, self.pal.field_hover);
        }
        if r.has_focus() {
            p.rect_stroke(
                r.rect,
                1.0,
                Stroke::new(1.0, self.pal.selection_stroke),
                StrokeKind::Inside,
            );
        }
    }

    fn item(&self, ui: &Ui, state: &mut State, action: Action, response: Response, row: bool) {
        let pal = self.pal;
        let enabled = action.enabled(state);
        let checked = action.checked(state);
        let pinned = action.pinned(self.pins);
        let label = action.name(state);
        let rect = response.rect;
        let center = if row {
            pos2(rect.left() + 13.0, rect.center().y)
        } else {
            rect.center()
        };
        self.highlight(ui, &response, checked == Some(true));
        if row {
            painted::menu_item(&response, &label, enabled, checked);
            self.row_text(ui, rect, &label, action, enabled);
        } else {
            let name = if action == Action::Command(Cmd::Run) {
                panes::GENERATE_NAME
            } else {
                &label
            };
            response.widget_info(|| match checked {
                Some(active) => WidgetInfo::selected(Role::Button, enabled, active, name),
                None => WidgetInfo::labeled(Role::Button, enabled, name),
            });
        }
        let size = if row {
            17.0
        } else {
            (rect.width() - 2.0).clamp(14.0, 32.0)
        };
        let icon = Rect::from_center_size(center, Vec2::splat(size));
        glyphs::paint_enabled(ui, icon, action.glyph(), enabled);
        if pinned {
            let dot = if row {
                rect.right_center() - vec2(9.0, 0.0)
            } else {
                rect.right_top() + vec2(-4.0, 4.0)
            };
            ui.painter()
                .circle(dot, 2.5, pal.accent_hover, Stroke::new(0.8, pal.ink_alt));
        }
        let secondary = response.secondary_clicked();
        let clicked = response.clicked();
        if response.hovered() {
            let tip = action.tip(state);
            let hint = if tip.starts_with(&label) {
                tip
            } else {
                format!("{label}\n{tip}")
            };
            response.on_hover_text(hint);
        }
        if clicked || secondary {
            if row {
                ui.close();
            }
            action.activate(state, secondary);
        }
    }

    fn row_text(&self, ui: &Ui, rect: Rect, label: &str, action: Action, enabled: bool) {
        let pal = self.pal;
        let color = if enabled { pal.text } else { pal.text_faint };
        let key_width = action.key().map_or(0.0, |hint| {
            ui.painter()
                .text(
                    rect.right_center() - vec2(7.0, 0.0),
                    Align2::RIGHT_CENTER,
                    hint,
                    FontId::proportional(11.5),
                    pal.text_dim,
                )
                .width()
                + 8.0
        });
        let mut job = egui::text::LayoutJob::single_section(
            label.to_owned(),
            egui::TextFormat::simple(FontId::proportional(12.5), color),
        );
        job.wrap =
            egui::text::TextWrapping::truncate_at_width((rect.width() - 43.0 - key_width).max(1.0));
        let galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job));
        let pos = rect.left_center() + vec2(27.0, -galley.size().y * 0.5);
        ui.painter().galley(pos, galley, color);
    }

    pub(super) fn button(
        &self,
        ui: &Ui,
        state: &mut State,
        action: Action,
        rect: Rect,
        id: egui::Id,
    ) {
        let response = ui.interact(rect, id, Sense::click());
        self.item(ui, state, action, response, false);
    }

    pub(super) fn menu(
        &self,
        ui: &Ui,
        state: &mut State,
        response: &Response,
        title: &str,
        items: &[Action],
    ) {
        let frame = Frame::popup(ui.style())
            .fill(self.pal.ink_alt)
            .stroke(Stroke::new(1.0, self.pal.border))
            .corner_radius(1)
            .inner_margin(3);
        let screen = ui.ctx().content_rect();
        let width = match title {
            "TURNING" | "FABRICATION" | "MANUFACTURE" => 300.0,
            "SETUP" | "MORE" | "UTILITIES" => 254.0,
            _ => 208.0,
        };
        let width = f32::min(width, (screen.width() - 16.0).max(1.0));
        let height = (screen.bottom() - response.rect.bottom() - 15.0).max(50.0);
        Popup::menu(response)
            .frame(frame)
            .accessible_name(title)
            .width(width)
            .show(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .max_height(height)
                    .show(ui, |ui| {
                        for (n, &action) in items.iter().enumerate() {
                            if separates(title, n) {
                                let (r, _) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 6.0),
                                    Sense::hover(),
                                );
                                ui.painter().line_segment(
                                    [r.left_center(), r.right_center()],
                                    Stroke::new(1.0, self.pal.border),
                                );
                            }
                            let (_, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 21.0),
                                Sense::click(),
                            );
                            self.item(ui, state, action, response, true);
                        }
                    });
            });
    }
}

fn separates(title: &str, index: usize) -> bool {
    matches!(
        (title, index),
        ("2D", 2 | 6) | ("SETUP", 3 | 8) | ("ACTIONS", 4) | ("MODIFY", 5) | ("UTILITIES", 3)
    )
}
