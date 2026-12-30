//! Flat navigation strip and line artwork for the milling workspace.
//! The standard bar still owns every button rectangle, hover and command.

use super::{DISPLAY_WORD, Nav};
use crate::egui_app::{milling::glyphs, theme::Tokens};
use egui::{Align2, FontId, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2, vec2};

/// The original padding remains part of the toolbar's hit rectangle.
pub(super) fn ground(ui: &Ui, bar: Rect, pal: &Tokens) {
    ui.painter()
        .rect_filled(bar.shrink2(vec2(2.0, 5.0)), 0.0, pal.ink_alt);
}

pub(super) fn button(
    ui: &Ui,
    pal: &Tokens,
    rect: Rect,
    hovered: bool,
    active: bool,
    live: bool,
) -> Stroke {
    let p = ui.painter();
    if active || hovered {
        p.rect_filled(
            rect,
            1.0,
            if active {
                pal.selection_bg
            } else {
                pal.field_hover
            },
        );
    }
    let tone = if active || hovered {
        pal.text
    } else {
        pal.text_dim
    };
    Stroke::new(
        1.05,
        if live {
            tone
        } else {
            tone.gamma_multiply(0.45)
        },
    )
}

/// Return false to use the existing CamCraft glyph for a standard view,
/// projection or wireframe. Custom toolbars keep their icons and ordering.
pub(super) fn glyph(ui: &Ui, nav: Nav, rect: Rect, stroke: Stroke, live: bool) -> bool {
    let p = ui.painter();
    let c = rect.center();
    match nav {
        Nav::Display => {
            let at = rect.left_center() + vec2(10.0, 0.0);
            p.rect_stroke(
                Rect::from_center_size(at - vec2(0.0, 1.5), vec2(14.0, 10.0)),
                1.0,
                stroke,
                egui::StrokeKind::Middle,
            );
            p.line_segment([at + vec2(0.0, 3.5), at + vec2(0.0, 6.0)], stroke);
            p.line_segment([at + vec2(-4.0, 6.0), at + vec2(4.0, 6.0)], stroke);
            p.text(
                at + vec2(11.0, 0.0),
                Align2::LEFT_CENTER,
                DISPLAY_WORD,
                FontId::proportional(11.0),
                stroke.color,
            );
            let dot = rect.right_center() - vec2(7.0, 0.0);
            p.add(Shape::convex_polygon(
                vec![
                    dot + vec2(-3.0, -1.5),
                    dot + vec2(3.0, -1.5),
                    dot + vec2(0.0, 2.0),
                ],
                stroke.color,
                Stroke::NONE,
            ));
        }
        Nav::Orbit => orbit(p, c, stroke),
        Nav::Pan => hand(p, c, stroke),
        Nav::Zoom | Nav::Frame => magnifier(p, c, stroke, nav == Nav::Frame),
        Nav::Iso => {
            let cap = c - vec2(0.0, 7.0);
            let shape = [
                (-7.0, -0.5),
                (0.0, -7.0),
                (7.0, -0.5),
                (4.8, -0.5),
                (4.8, 6.0),
                (1.5, 6.0),
                (1.5, 1.0),
                (-1.5, 1.0),
                (-1.5, 6.0),
                (-4.8, 6.0),
                (-4.8, -0.5),
                (-7.0, -0.5),
            ];
            line(p, c, &shape, stroke);
            p.circle_filled(cap, 0.65, stroke.color);
        }
        Nav::Paths => {
            line(
                p,
                c,
                &[
                    (-8.0, 0.0),
                    (-4.0, -3.0),
                    (0.0, -4.0),
                    (4.0, -3.0),
                    (8.0, 0.0),
                    (4.0, 3.0),
                    (0.0, 4.0),
                    (-4.0, 3.0),
                    (-8.0, 0.0),
                ],
                stroke,
            );
            p.circle_stroke(c, 2.3, stroke);
        }
        Nav::Generate | Nav::Simulate | Nav::Post => {
            let key = match nav {
                Nav::Generate => "generate",
                Nav::Simulate => "simulate",
                _ => "post",
            };
            glyphs::paint_enabled(ui, Rect::from_center_size(c, Vec2::splat(17.0)), key, live);
        }
        _ => return false,
    }
    true
}

fn line(p: &Painter, c: Pos2, path: &[(f32, f32)], stroke: Stroke) {
    p.add(Shape::line(
        path.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
        stroke,
    ));
}

fn hand(p: &Painter, c: Pos2, stroke: Stroke) {
    let shape = [
        (-2.0, 7.0),
        (-6.8, 0.5),
        (-6.2, -0.8),
        (-5.1, -0.8),
        (-3.0, 1.0),
        (-3.0, -5.0),
        (-2.0, -5.8),
        (-0.8, -5.0),
        (-0.8, -7.0),
        (0.3, -7.7),
        (1.5, -7.0),
        (1.5, -5.6),
        (2.7, -6.1),
        (3.7, -5.3),
        (3.7, -3.8),
        (5.0, -4.4),
        (6.0, -3.4),
        (6.0, 2.5),
        (4.0, 7.0),
        (-2.0, 7.0),
    ];
    line(p, c, &shape, stroke);
    for (x, y) in [(-0.8, -5.0), (1.5, -5.6), (3.7, -3.8)] {
        p.line_segment([c + vec2(x, y), c + vec2(x, -1.5)], stroke);
    }
}

fn orbit(p: &Painter, c: Pos2, stroke: Stroke) {
    for heading in [
        0.0_f32,
        std::f32::consts::FRAC_PI_3,
        2.0 * std::f32::consts::FRAC_PI_3,
    ] {
        let (sin, cos) = heading.sin_cos();
        let points = (0..24)
            .map(|i| {
                let (s, t) = (std::f32::consts::TAU * i as f32 / 24.0).sin_cos();
                c + vec2(7.5 * t * cos - 3.2 * s * sin, 7.5 * t * sin + 3.2 * s * cos)
            })
            .collect();
        p.add(Shape::closed_line(points, Stroke::new(0.85, stroke.color)));
    }
    p.circle_filled(c, 1.3, stroke.color);
}

fn magnifier(p: &Painter, c: Pos2, stroke: Stroke, frame: bool) {
    let lens = c - vec2(1.5, 1.5);
    p.circle_stroke(lens, if frame { 4.2 } else { 5.0 }, stroke);
    p.line_segment([c + vec2(1.8, 1.8), c + vec2(6.9, 6.9)], stroke);
    if frame {
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)] {
            line(
                p,
                c,
                &[(x * 3.7, y * 7.0), (x * 7.0, y * 7.0), (x * 7.0, y * 3.7)],
                stroke,
            );
        }
    } else {
        for arm in [vec2(2.8, 0.0), vec2(0.0, 2.8)] {
            p.line_segment([lens - arm, lens + arm], stroke);
        }
    }
}
