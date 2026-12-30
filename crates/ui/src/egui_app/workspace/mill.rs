//! Floating milling editor and transparent browser. Original presentation over
//! CamCraft's workspace seam. The same engine owns layout, folds and widths.

use egui::{
    Align2, CursorIcon, FontId, Rect, Role, Sense, Ui, UiBuilder, UiStackInfo, WidgetInfo, pos2,
    vec2,
};
use solidcraft_panel_layout::{Mutation, Zone};

use super::{PaneBody, PaneRect, Tab, Tokens, Workspace, cards, places};
use crate::egui_app::milling;

const TITLE: f32 = 25.0;
const PAD: f32 = 6.0;
const GAP: f32 = 5.0;
const MIN_VIEW: f32 = 255.0;

#[derive(Default)]
pub(super) struct Desk {
    standard: bool,
    top: Option<f32>,
    pub(super) rects: Option<Vec<PaneRect>>,
}

impl Desk {
    pub(super) fn standard() -> Self {
        Self {
            standard: true,
            ..Self::default()
        }
    }
}

impl Workspace {
    /// Use only the unstacked side layout. More complex configurations,
    /// restored setups, Issues, and small screens retain the full dock.
    fn sides(&self, area: Rect) -> Option<[f32; 2]> {
        if !self.desk.standard || area.height() < 260.0 || area.width() < 830.0 {
            return None;
        }
        let layout = self.layout()?;
        let mut widths = [0.0; 2];
        let mut count = 0;
        for (i, (tab, zone)) in [(Tab::Browser, Zone::Left), (Tab::Properties, Zone::Right)]
            .iter()
            .enumerate()
        {
            if let Some(section) = places::section_of(layout, tab) {
                if section.tabs.len() != 1 || section.location.zone() != *zone {
                    return None;
                }
                count += 1;
                widths[i] = places::column_width(layout, section)?;
            }
        }
        if count != layout.sections.len() || widths.iter().sum::<f32>() + MIN_VIEW > area.width() {
            return None;
        }
        Some(widths)
    }

    pub(super) fn mill_workspace<B: PaneBody + ?Sized>(
        &mut self,
        ui: &mut Ui,
        pal: &Tokens,
        body: &mut B,
        caption: &str,
    ) -> bool {
        let area = ui.max_rect();
        let Some(widths) = self.sides(area) else {
            return false;
        };
        if !ui.ctx().fonts(|f| super::weights_bound(f.definitions())) {
            return false;
        }
        let Some(engine) = self.engine.as_mut() else {
            return false;
        };
        if let Err(why) = engine.prepare(ui.ctx(), area, cards::CARD_GAP) {
            self.note(Err(why));
            return false;
        }
        let ground = cards::ground_of(ui);
        ui.painter().rect_filled(ground, 0, pal.viewport);
        if let Some(tex) = body.ground() {
            egui::Image::from_texture(egui::load::SizedTexture::new(tex, ground.size()))
                .paint_at(ui, ground);
        }

        let mut room = area;
        let mut rects = Vec::with_capacity(3);
        for (i, tab) in [Tab::Browser, Tab::Properties].into_iter().enumerate() {
            let w = widths[i];
            if w <= 0.0 {
                continue;
            }
            let folded = self.is_folded(&tab);
            let left = i == 0;
            let h = if folded {
                TITLE
            } else if left {
                area.height()
            } else {
                (TITLE + PAD + milling::measured(ui) + 2.0).min(area.height())
            };
            let x = if left { area.left() } else { area.right() - w };
            let y = if left || folded {
                0.0
            } else {
                self.desk
                    .top
                    .unwrap_or_else(|| (area.height() * 0.14).round())
                    .clamp(0.0, area.height() - h)
            };
            let card = Rect::from_min_size(pos2(x, area.top() + y), vec2(w, h));
            if folded {
                room.min.y = area.top() + TITLE + GAP;
            } else if left {
                room.min.x = card.right() + GAP;
            } else {
                room.max.x = card.left() - GAP;
            }
            let mut inner = card;
            if !folded {
                inner.min.y += TITLE;
                if left {
                    inner.min.y += 3.0;
                    inner.min.x += 3.0;
                } else {
                    inner.min.x += PAD;
                    inner.max.x -= PAD;
                    inner.max.y -= PAD;
                }
            }
            rects.push(PaneRect {
                tab,
                card,
                body: inner,
                folded,
            });
        }

        self.view = room;
        let mut builder = UiBuilder::new().max_rect(room).id_salt("workspace.view");
        if let Some(editor) = rects.iter().find(|p| p.tab == Tab::Properties && !p.folded) {
            let free = Rect::from_min_max(
                pos2(editor.card.left(), area.top()),
                pos2(editor.card.right(), editor.card.top() - GAP),
            );
            builder = crate::egui_app::viewport_hud::offer_mill_corner(
                builder,
                free.intersect(ui.clip_rect()),
            );
        }
        let mut view = ui.new_child(builder);
        view.set_clip_rect(room.intersect(ui.clip_rect()));
        body.draw(&mut view, &Tab::Viewport);
        for p in &rects {
            let left = p.tab == Tab::Browser;
            let label = if left { "BROWSER" } else { caption };
            if !left && !p.folded {
                ui.painter().add(cards::shadow(pal).as_shape(p.card, 0));
                ui.painter().rect_filled(p.card, 0, pal.ink_alt);
            }
            self.header(ui, pal, p, label, body);
            if p.folded {
                continue;
            }
            let mut card = ui.new_child(
                UiBuilder::new()
                    .max_rect(p.body)
                    .id_salt(("mill.pane", &p.tab)),
            );
            card.set_clip_rect(p.body.intersect(ui.clip_rect()));
            if left {
                let info = UiStackInfo::default().with_tag(milling::BROWSER);
                card.scope_builder(UiBuilder::new().ui_stack_info(info), |ui| {
                    ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            body.draw(ui, &p.tab);
                        });
                });
            } else {
                milling::editor(&mut card, pal, |ui| body.draw(ui, &p.tab));
            }
            self.resize_side(ui, p, widths, pal);
        }
        rects.push(PaneRect {
            tab: Tab::Viewport,
            card: room,
            body: room,
            folded: false,
        });
        self.desk.rects = Some(rects);
        true
    }

    fn header<B: PaneBody + ?Sized>(
        &mut self,
        ui: &mut Ui,
        pal: &Tokens,
        p: &PaneRect,
        label: &str,
        body: &mut B,
    ) {
        let left = p.tab == Tab::Browser;
        let mut head = p.card;
        head.set_height(TITLE);
        ui.painter().rect_filled(head, 0, pal.ink_alt);
        let id = ui.scope_id().with(("mill.header", &p.tab));
        let mut title = head;
        title.min.x += TITLE + 2.0;
        title.max.x -= if left { TITLE * 2.0 } else { TITLE };
        let action = ui.interact(title, id, Sense::click_and_drag());
        let title_paint = ui.painter().with_clip_rect(title);
        title_paint.text(
            title.left_center(),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.0),
            pal.text,
        );
        if !left && !p.folded {
            if action.double_clicked() {
                self.desk.top = None;
                ui.ctx().request_repaint();
            } else if action.dragged() {
                self.desk.top = Some(
                    (head.top() - ui.max_rect().top() + action.drag_delta().y)
                        .clamp(0.0, ui.max_rect().height() - p.card.height()),
                );
                ui.ctx().request_repaint();
            }
            action
                .on_hover_cursor(CursorIcon::Grab)
                .on_hover_text(format!(
                    "{label}\nDrag vertically to move. Double-click to restore."
                ));
        }
        if left {
            let anchor = Rect::from_min_size(
                head.right_top() - vec2(2.0 * TITLE, 0.0),
                vec2(TITLE, TITLE),
            );
            let mut menu = ui.new_child(
                UiBuilder::new()
                    .id_salt("mill.browser.menu")
                    .max_rect(anchor),
            );
            menu.spacing_mut().interact_size = vec2(21.0, 21.0);
            menu.spacing_mut().button_padding = vec2(2.0, 1.0);
            menu.add_space(2.0);
            body.browser_menu(&mut menu);
        }

        let name = if left { "Browser" } else { "Properties" };
        let verb = if p.folded { "Expand" } else { "Collapse" };
        for (i, x) in [head.left(), head.right() - TITLE].into_iter().enumerate() {
            let bounds = Rect::from_min_size(pos2(x, head.top()), vec2(TITLE, TITLE));
            let response = ui.interact(bounds, id.with(i), Sense::click());
            let action = if (i == 0) == left {
                verb
            } else if p.folded {
                "Restore"
            } else {
                "Minimize"
            };
            let label = format!("{action} {name}");
            response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &label));
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(bounds, 0, pal.field_hover);
            }
            let symbol = if (i == 0) == left {
                if left ^ p.folded { "«" } else { "»" }
            } else if p.folded {
                "+"
            } else {
                "−"
            };
            ui.painter().text(
                bounds.center(),
                Align2::CENTER_CENTER,
                symbol,
                FontId::proportional(16.0),
                pal.text_dim,
            );
            if response.on_hover_text(label).clicked() {
                if p.folded {
                    self.unfold(&p.tab)
                } else {
                    self.fold(&p.tab);
                }
                ui.ctx().request_repaint();
            }
        }
    }

    fn resize_side(&mut self, ui: &mut Ui, p: &PaneRect, widths: [f32; 2], pal: &Tokens) {
        let left = p.tab == Tab::Browser;
        let center = if left {
            p.card.right_center()
        } else {
            p.card.left_center()
        };
        let rail = Rect::from_center_size(center, vec2(5.0, p.card.height()));
        let response = ui
            .interact(
                rail,
                ui.scope_id().with(("mill.width", &p.tab)),
                Sense::drag(),
            )
            .on_hover_cursor(CursorIcon::ResizeHorizontal);
        if response.hovered() || response.dragged() {
            ui.painter().rect_filled(rail, 0, pal.accent);
        }
        if !response.dragged() {
            return;
        }
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        let Some(column) =
            places::section_of(engine.layout(), &p.tab).and_then(|s| s.column.clone())
        else {
            return;
        };
        let min = places::NATIVE_SIDES[usize::from(!left)];
        let max = ui.max_rect().width() - widths[usize::from(left)] - MIN_VIEW;
        let delta = if left {
            response.drag_delta().x
        } else {
            -response.drag_delta().x
        };
        let width = (p.card.width() + delta).clamp(min, max.max(min));
        let result = engine.apply(vec![Mutation::SetColumnWidth { column, width }]);
        if result.is_ok() {
            self.auto_sides = None;
        }
        self.note(result);
        ui.ctx().request_repaint();
    }
}
