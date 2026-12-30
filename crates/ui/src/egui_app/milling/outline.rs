//! Milling tree extras. Original presentation over CamCraft's row model.
//! Row identities, undo/redo, drag targets, selection and menus stay native.

use std::sync::Arc;

use super::{Tokens, glyphs};
use crate::egui_app::{
    browser_tree::Leaf,
    theme,
    tree_rows::Row,
    viewport_bar::{self, Nav},
};
use crate::state::{CommandKind, State};
use camcraft_app::{model, op_time, units::Unit};
use egui::{Align2, FontId, Rect, Role, Sense, Ui, UiBuilder, UiStackInfo, WidgetInfo, vec2};

const ROWS: &str = "camcraft.mill.tree.rows";

#[derive(Default)]
pub(in crate::egui_app) struct Detail {
    pub caption: Option<String>,
    pub glyph: Option<&'static str>,
}

pub(in crate::egui_app) type Notes = Arc<Vec<Detail>>;

pub(in crate::egui_app) fn notes(ui: &Ui) -> Option<Notes> {
    ui.stack()
        .iter()
        .find_map(|s| s.tags().get_downcast::<Notes>(ROWS))
        .cloned()
}

fn detail(state: &State, leaf: &Leaf, row: &Row) -> Detail {
    use crate::egui_app::browser_setup_props::Prop;
    let mut result = Detail::default();
    let world = &state.world;
    result.glyph = Some(match leaf {
        Leaf::Setup(name) => {
            let offset = crate::gizmo_label::offset_words(
                world,
                (!name.is_empty()).then_some(name.as_str()),
            );
            if !offset.is_empty() && !row.label.contains(&offset) {
                result.caption = Some(format!("{}  ·  {offset}", row.label));
            }
            "setup"
        }
        Leaf::Op(name) => {
            let Some(e) = model::find_by_name(world, name) else {
                return result;
            };
            let Some(op) = model::operation_of(world, &e) else {
                return result;
            };
            let number = row.state.as_ref().and_then(|s| s.cutter.as_deref());
            // The same cached estimate as the tool table. Omit incomplete
            // rotary times instead of presenting a known underestimate.
            let time = op_time::estimate(world, &e)
                .filter(|t| !t.rotary_rate_missing)
                .map(|t| op_time::clock(t.secs()));
            let prefix = match (number, time) {
                (Some(num), Some(t)) => format!("[{num} ({t})] "),
                (Some(num), None) => format!("[{num}] "),
                (None, Some(t)) => format!("[{t}] "),
                _ => String::new(),
            };
            result.caption = Some(format!("{prefix}{}", row.label));
            super::ribbon::strategy(op.params.kind())
        }
        Leaf::Prop(_, Prop::Stock) => "stock",
        Leaf::Prop(_, Prop::WorkZero) => "wcs",
        Leaf::Prop(_, Prop::Tools) => "library",
        Leaf::Prop(_, Prop::Fixtures) => "fixture",
        Leaf::Tool(..) => "tool",
        Leaf::Model(_) | Leaf::ModelGroup(_) => "geometry",
        Leaf::Sketch(..) => "contour",
        Leaf::Parent(_) => {
            result.caption = Some("Models".into());
            "geometry"
        }
        _ => return result,
    });
    result
}

/// Attach the display-only details to this subtree. Keep the underlying
/// row labels, paths, menu indexes and accessible names unmodified.
pub(in crate::egui_app) fn tree<R>(
    ui: &mut Ui,
    state: &State,
    rows: &[Row],
    leaves: &[Leaf],
    draw: impl FnOnce(&mut Ui) -> R,
) -> R {
    if !super::in_browser(ui) {
        return draw(ui);
    }
    let data: Notes = Arc::new(
        leaves
            .iter()
            .zip(rows)
            .map(|(l, r)| detail(state, l, r))
            .collect(),
    );
    let info = UiStackInfo::default().with_tag_value(ROWS, data);
    let mut t = solidcraft_theme::Tokens::get();
    t.font_label = 12.5;
    t.font_small = 11.5;
    t.radius_sm = 1;
    let _token = solidcraft_theme::scoped_panel_tokens(t);
    ui.scope_builder(UiBuilder::new().ui_stack_info(info), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        draw(ui)
    })
    .inner
}

pub(in crate::egui_app) fn plate(
    ui: &Ui,
    rect: Rect,
    label: Rect,
    row: &Row,
    text: &str,
) -> egui::Shape {
    let pal = theme::current();
    let mut back = rect.shrink2(vec2(0.0, 1.5));
    back.min.x += (row.depth as f32 + 1.0) * 14.0;
    if row.state.is_none() && row.live.is_none() && row.suffix.is_empty() {
        let name =
            ui.painter()
                .layout_no_wrap(text.to_owned(), FontId::proportional(12.5), pal.text);
        back.max.x = (label.left() + name.rect.width() + 12.0).min(back.max.x);
    }
    egui::Shape::rect_filled(back, 0, pal.ink_alt)
}

fn branch(ui: &mut Ui, depth: usize, label: &str, glyph: &str, open: &mut bool, pal: &Tokens) {
    let font = FontId::proportional(13.0);
    let words = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), pal.text);
    let (_, line) = ui.allocate_space(vec2(ui.available_width(), 23.0));
    let rect = Rect::from_min_size(
        line.left_top() + vec2(depth as f32 * 14.0, 0.0),
        vec2(words.size().x + 52.0, 21.0),
    );
    let r = ui.interact(
        rect,
        ui.scope_id().with(("mill.node", label)),
        Sense::click(),
    );
    if r.clicked() {
        *open = !*open;
    }
    r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    r.ctx
        .accesskit_node_builder(r.id, |node| node.set_expanded(*open));
    ui.painter().rect_filled(
        rect,
        0,
        if r.hovered() || r.has_focus() {
            pal.field_hover
        } else {
            pal.ink_alt
        },
    );
    solidcraft_ui_kit::disclosure(
        ui.painter(),
        rect.left_center() + vec2(9.0, 0.0),
        *open,
        pal.text_dim,
    );
    glyphs::paint(
        ui,
        Rect::from_center_size(rect.left_center() + vec2(28.0, 0.0), vec2(16.0, 16.0)),
        glyph,
    );
    ui.painter().text(
        rect.left_center() + vec2(42.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        font,
        pal.text,
    );
}

#[derive(Clone)]
struct Open {
    root: bool,
    views: bool,
    setups: bool,
}

impl Default for Open {
    fn default() -> Self {
        Self {
            root: true,
            views: false,
            setups: true,
        }
    }
}

/// Return the visibility of the complete tree and its setup subtree.
pub(in crate::egui_app) fn roots(ui: &mut Ui, state: &mut State, pal: &Tokens) -> (bool, bool) {
    let id = ui.make_persistent_id("mill.browser.roots");
    let mut open = ui
        .ctx()
        .data(|d| d.get_temp::<Open>(id))
        .unwrap_or_default();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.spacing_mut().interact_size.y = 21.0;
        ui.spacing_mut().button_padding = vec2(5.0, 1.0);
        branch(ui, 0, "CAM Root", "setup", &mut open.root, pal);
        if !open.root {
            return;
        }
        ui.indent("mill.root", |ui| {
            ui.menu_button(format!("Units: {}", state.units().suffix()), |ui| {
                for unit in [Unit::Millimeters, Unit::Inches] {
                    if ui
                        .selectable_label(state.units() == unit, unit.label())
                        .clicked()
                    {
                        if state.units() != unit {
                            state.pending.push_back(CommandKind::SetUnits(unit));
                        }
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("Change program units");
            branch(ui, 0, "Named Views", "geometry", &mut open.views, pal);
            if open.views {
                ui.indent("mill.views", |ui| {
                    for (label, action) in [
                        ("Top", Nav::Top),
                        ("Front", Nav::Front),
                        ("Right", Nav::Right),
                        ("Back", Nav::Back),
                        ("Left", Nav::Left),
                        ("Bottom", Nav::Bottom),
                        ("Isometric", Nav::Iso),
                    ] {
                        if ui.button(label).clicked() {
                            viewport_bar::act(state, action);
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                let (_, rect) = ui.allocate_space(vec2(16.0, 16.0));
                glyphs::paint(ui, rect, "origin");
                ui.toggle_value(&mut state.show_world_axes, "Origin")
                    .on_hover_text("Show world origin axes");
            });
            branch(ui, 0, "Setups", "ncprogram", &mut open.setups, pal);
        });
    });
    let result = (open.root, open.setups);
    ui.ctx().data_mut(|d| d.insert_temp(id, open));
    result
}
