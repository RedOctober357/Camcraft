//! Original milling view cube, projected from the same axes as the compass.
//! The kit's six signed-axis targets take priority over the larger face targets.
//! The parent HUD still handles all orbit gestures and camera actions.

use crate::egui_app::{
    contrast,
    theme::{self, Tokens},
};
use egui::{Align2, CursorIcon, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, vec2};
use solidcraft_ui_kit::view_compass::{self, Compass, Tip, ViewAction, ViewAxes};
use solidcraft_ui_registry::{publish_count, publish_handle, publish_target};

const HALF: f32 = 25.0;
const X: [f64; 3] = [1.0, 0.0, 0.0];
const Y: [f64; 3] = [0.0, 1.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

fn project(axes: &ViewAxes, direction: [f64; 3]) -> Vec2 {
    let ([x, y], _) = axes.pose(direction);
    vec2(x as f32, y as f32)
}

fn label(axis: &str) -> &'static str {
    match axis {
        "x" => "RIGHT",
        "-x" => "LEFT",
        "y" => "BACK",
        "-y" => "FRONT",
        "z" => "TOP",
        _ => "BOTTOM",
    }
}

struct Face {
    axis: &'static str,
    direction: [f64; 3],
    center: Pos2,
    u: Vec2,
    v: Vec2,
    shade: f32,
}

impl Face {
    fn visible(compass: &Compass, tip: &Tip) -> Option<Self> {
        let (axis, direction, _, depth) = *tip;
        if depth <= 0.001 {
            return None;
        }
        let (u, v, shade) = match axis {
            "z" | "-z" => (X, Y, 0.54),
            "y" | "-y" => (X, Z, 0.45),
            _ => (Y, Z, 0.39),
        };
        let project = |d| project(&compass.axes, d) * HALF;
        Some(Self {
            axis,
            direction,
            center: compass.centre + project(direction),
            u: project(u),
            v: project(v),
            shade,
        })
    }

    /// Solve the projected face's two coordinates, including views near edge-on.
    fn contains(&self, point: Pos2) -> bool {
        let d = point - self.center;
        let area = cross(self.u, self.v).abs();
        area > 0.1 && cross(d, self.v).abs() <= area && cross(d, self.u).abs() <= area
    }

    fn quad(&self, inset: f32) -> Vec<Pos2> {
        let (u, v, c) = (self.u * inset, self.v * inset, self.center);
        vec![c - u - v, c + u - v, c + u + v, c - u + v]
    }

    fn paint(&self, p: &Painter, pal: &Tokens, hot: bool) {
        let edge = pal.viewport.lerp_to_gamma(pal.text, 0.06);
        let fill = if hot {
            pal.accent_hover
        } else {
            pal.viewport.lerp_to_gamma(pal.text, self.shade)
        };
        let bevel = pal.viewport.lerp_to_gamma(pal.text, 0.27);
        p.add(Shape::convex_polygon(
            self.quad(1.0),
            bevel,
            Stroke::new(1.0, edge),
        ));
        p.add(Shape::convex_polygon(
            self.quad(0.84),
            fill,
            Stroke::new(0.8, edge),
        ));

        // Use the face's projected horizontal. Avoid upside-down or clipped
        // words as the eye crosses an edge or rolls into a side view.
        let mut row = if self.u.x.abs() >= self.v.x.abs() {
            self.u
        } else {
            self.v
        };
        if row.x < 0.0 {
            row = -row;
        }
        if row.length() < 10.0 {
            return;
        }
        let height = cross(self.u, self.v).abs() / row.length();
        if height < 5.7 {
            return;
        }
        let ink = contrast::on_fill(fill);
        let font = FontId::proportional((height * 0.68).clamp(7.5, 9.0));
        let galley = p.layout_no_wrap(label(self.axis).to_owned(), font, ink);
        if galley.size().x > row.length() * 1.65 {
            return;
        }
        let pos = self.center - galley.size() * 0.5;
        let text = egui::epaint::TextShape::new(pos, galley, ink)
            .with_angle_and_anchor(row.angle(), Align2::CENTER_CENTER);
        p.add(Shape::Text(text));
    }
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - b.x * a.y
}

fn target(compass: &Compass, tips: &[Tip], faces: &[Face]) -> Option<(&'static str, [f64; 3])> {
    let p = compass.hover.filter(|_| !compass.orbiting)?;
    if let Some(&(axis, direction, _, _)) = view_compass::hit(tips, p).and_then(|i| tips.get(i)) {
        return Some((axis, direction));
    }
    faces
        .iter()
        .find(|face| face.contains(p))
        .map(|f| (f.axis, f.direction))
}

/// Small local indicator made from the same projected basis as the face artwork.
fn axes(p: &Painter, compass: &Compass, pal: &Tokens) {
    let origin = compass.centre + vec2(-38.0, 35.0);
    for (d, word, tone) in [
        (X, "X", pal.axis_x),
        (Y, "Y", pal.axis_y),
        (Z, "Z", pal.axis_z),
    ] {
        let step = project(&compass.axes, d);
        if step.length() < 0.2 {
            continue;
        }
        let line = tone.lerp_to_gamma(pal.text, 0.18);
        p.line_segment([origin, origin + step * 12.0], Stroke::new(1.3, line));
        p.text(
            compass.clip.shrink(4.5).clamp(origin + step * 16.0),
            Align2::CENTER_CENTER,
            word,
            FontId::proportional(8.0),
            line,
        );
    }
    p.circle_filled(origin, 1.8, pal.text_dim);
}

fn chip(ui: &Ui, compass: &Compass, pal: &Tokens, name: &str, icon: &str, offset: f32) -> bool {
    let rect = Rect::from_center_size(compass.centre + vec2(offset, -37.0), Vec2::splat(18.0));
    publish_target(&format!("axis_view:{icon}"), rect);
    let response = ui.interact(
        rect,
        ui.scope_id().with(format!("axis_view_{icon}")),
        Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let hot = response.hovered() && compass.hover.is_some() && !compass.orbiting;
    if hot || response.has_focus() {
        ui.painter().rect_filled(rect, 1.0, pal.selection_bg);
    }
    if hot {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    solidcraft_ui_kit::icons::paint_ink(
        ui.painter(),
        rect,
        icon,
        if hot { pal.text } else { pal.text_faint },
    );
    let clicked = response.clicked() && !compass.orbiting;
    if hot {
        response.on_hover_text(name);
    }
    clicked
}

pub(super) fn show(ui: &Ui, compass: &Compass) -> Option<ViewAction> {
    let pal = theme::current();
    let tips = view_compass::tips(&compass.axes, compass.centre);
    let faces: Vec<_> = tips
        .iter()
        .filter_map(|t| Face::visible(compass, t))
        .collect();
    let snap = target(compass, &tips, &faces);
    let p = ui.painter_at(compass.clip);
    for face in &faces {
        face.paint(&p, &pal, snap.is_some_and(|(axis, _)| face.axis == axis));
    }
    axes(&p, compass, &pal);
    // Back-facing tips are still reachable at their original positions.
    // Show those shortcuts while pointing at the cube, above the faces.
    for &(name, _, at, depth) in &tips {
        publish_handle(&format!("axis_view:{name}"), at);
        if depth <= 0.0 && !compass.orbiting && compass.hover.is_some() {
            let hot = snap.is_some_and(|(axis, _)| axis == name);
            p.circle(
                at,
                if hot { 4.0 } else { 2.6 },
                if hot { pal.accent_hover } else { pal.ink_alt },
                Stroke::new(0.9, pal.text_dim),
            );
        }
    }
    publish_count("axis_view_highlights", f64::from(u8::from(snap.is_some())));
    let mut action = None;
    if let Some((axis, direction)) = snap {
        let at = compass.hover.unwrap_or(compass.centre);
        publish_handle(&format!("axis_view_hover:{axis}"), at);
        let text = format!(
            "{} view ({}) · click the active view to reverse",
            label(axis),
            axis.to_uppercase()
        );
        ui.interact(
            Rect::from_center_size(at, Vec2::splat(2.0)),
            ui.scope_id().with("axis_view_tip"),
            Sense::hover(),
        )
        .on_hover_text(text);
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        if ui.input(|i| i.pointer.primary_clicked()) {
            action = Some(ViewAction::Snap { axis, direction });
        }
    } else if !compass.orbiting
        && compass
            .hover
            .is_some_and(|pt| pt.distance(compass.centre) <= super::COMPASS_RADIUS)
    {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    if chip(ui, compass, &pal, &compass.home_label, "home", -37.0) {
        return Some(ViewAction::Home);
    }
    if let Some(name) = &compass.turn_around_label
        && chip(ui, compass, &pal, name, "turn_around", 37.0)
        && compass.hover.is_some()
    {
        return Some(ViewAction::TurnAround);
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_app::test_harness::Harness;
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;

    fn iso() -> Compass {
        let a = std::f64::consts::FRAC_1_SQRT_2;
        let b = 1.0 / 6.0_f64.sqrt();
        let c = 1.0 / 3.0_f64.sqrt();
        Compass {
            clip: Rect::from_min_size(egui::pos2(10.0, 10.0), Vec2::splat(108.0)),
            centre: egui::pos2(64.0, 64.0),
            axes: ViewAxes {
                right: [a, a, 0.0],
                up: [-b, b, 2.0 * b],
                back: [c, -c, c],
            },
            hover: None,
            orbiting: false,
            snap_hint: false,
            home_label: "Home".into(),
            turn_around_label: Some("Turn around".into()),
        }
    }

    #[test]
    fn six_existing_tip_targets_and_three_faces_match_their_world_directions() {
        let mut compass = iso();
        let tips = view_compass::tips(&compass.axes, compass.centre);
        let faces: Vec<_> = tips
            .iter()
            .filter_map(|tip| Face::visible(&compass, tip))
            .collect();
        assert_eq!(faces.len(), 3);
        for &(name, direction, point, _) in &tips {
            compass.hover = Some(point);
            assert_eq!(target(&compass, &tips, &faces), Some((name, direction)));
        }
        for face in &faces {
            assert!(matches!(label(face.axis), "RIGHT" | "FRONT" | "TOP"));
            assert!(face.quad(1.0).iter().all(|p| compass.clip.contains(*p)));
            // On the inner part of the face, outside the compass tips.
            let point = compass.centre + (face.center - compass.centre) * 0.4;
            assert!(view_compass::hit(&tips, point).is_none());
            compass.hover = Some(point);
            assert_eq!(
                target(&compass, &tips, &faces),
                Some((face.axis, face.direction))
            );
        }
        compass.orbiting = true;
        assert_eq!(target(&compass, &tips, &faces), None);
    }

    #[test]
    fn home_and_turn_around_keep_their_commands() {
        let mut h = Harness::builder()
            .with_size(vec2(240.0, 180.0))
            .build_ui_state(
                |ui: &mut Ui, last: &mut Option<ViewAction>| {
                    let mut compass = iso();
                    compass.hover = ui.input(|i| i.pointer.hover_pos());
                    if let Some(action) = show(ui, &compass) {
                        *last = Some(action);
                    }
                },
                None,
            );
        for (word, expected) in [
            ("Home", ViewAction::Home),
            ("Turn around", ViewAction::TurnAround),
        ] {
            h.get_by_role_and_label(Role::Button, word).click();
            h.run_steps(3);
            assert_eq!(*h.state(), Some(expected));
        }
    }
}
