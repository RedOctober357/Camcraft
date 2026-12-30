//! Flat section disclosure for milling forms. Original egui drawing using
//! the common group state, field focus routing and theme tokens.

use super::{GroupOut, fold_open, group_id};
use egui::{
    Align2, CursorIcon, FontFamily, FontId, Rect, Role, Sense, Shape, Stroke, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};

pub(super) fn show<R>(
    ui: &mut Ui,
    title: &str,
    enabled: Option<&mut bool>,
    default_open: bool,
    switch_tip: Option<&str>,
    add: impl FnOnce(&mut Ui) -> R,
) -> GroupOut<R> {
    let id = group_id(ui, title);
    let mut open = fold_open(ui.ctx(), id, default_open);
    let t = solidcraft_theme::Tokens::get();
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), 27.0));
    let mut on = true;
    let mut toggled = false;
    let mut handle = rect;
    if let Some(e) = enabled {
        let slot = Rect::from_min_size(pos2(rect.right() - 25.0, rect.top()), vec2(25.0, 26.0));
        let mut row = ui.new_child(UiBuilder::new().id_salt(id.with("enable")).max_rect(slot));
        let label = format!("Use {title}");
        let r = row
            .checkbox(e, "")
            .on_hover_text(switch_tip.unwrap_or(&label));
        r.ctx
            .accesskit_node_builder(r.id, |node| node.set_label(label));
        toggled = r.changed();
        handle.max.x = slot.left();
        on = *e;
    }
    let hit = ui
        .interact(handle, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let label = solidcraft_ui_text::tr_label(title).to_string();
    if hit.clicked() {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_persisted(id, open));
    }
    hit.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &label));
    ui.ctx()
        .accesskit_node_builder(id, |node| node.set_expanded(open));

    let painter = ui.painter();
    if hit.hovered() || hit.has_focus() {
        painter.rect_filled(handle, 0, t.accent_soft);
    }
    painter.hline(rect.x_range(), rect.top(), Stroke::new(1.0, t.dialog_rule));
    let center = handle.left_center() + vec2(8.0, 1.0);
    let arrow = if open {
        [(-4.0, -2.5), (4.0, -2.5), (0.0, 2.5)]
    } else {
        [(-2.5, -4.0), (2.5, 0.0), (-2.5, 4.0)]
    };
    let points = arrow
        .into_iter()
        .map(|(x, y)| center + vec2(x, y))
        .collect();
    painter.add(Shape::convex_polygon(points, t.dialog_label, Stroke::NONE));
    let family = FontFamily::Name(solidcraft_ui_kit::type_face::SEMIBOLD_FAMILY.into());
    let font = if ui
        .ctx()
        .fonts(|f| f.definitions().families.contains_key(&family))
    {
        FontId::new(13.0, family)
    } else {
        FontId::proportional(13.0)
    };
    let text = painter
        .with_clip_rect(handle.intersect(ui.clip_rect()))
        .text(
            handle.left_center() + vec2(20.0, 0.0),
            Align2::LEFT_CENTER,
            &label,
            font,
            t.dialog_label,
        );
    if text.right() > handle.right() {
        hit.on_hover_text(label);
    }

    let inner = (open && on).then(|| {
        egui::Frame::NONE
            .inner_margin(egui::Margin {
                left: 6,
                right: 4,
                top: 0,
                bottom: 2,
            })
            .show(ui, |ui| super::super::field_ring::in_group(ui, id, add))
            .inner
    });
    GroupOut { toggled, inner }
}
