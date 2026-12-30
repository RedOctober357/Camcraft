//! Original front-elevation miniatures for milling and hole-making tools.
//! Each is an icon for a kind. Only the Info pane depicts actual sizes.

use crate::egui_app::{icons::IconSet, painted::UV_FULL, theme, tool_icons};
use camcraft_app::tools::ToolKind::{self, *};
use egui::{Color32, Rect, Shape, Ui, pos2, vec2};

pub(super) fn cutter(ui: &Ui, rect: Rect, kind: ToolKind) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let c = rect.center();
    let paint = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let p = theme::current();
    let steel = p
        .text_dim
        .lerp_to_gamma(Color32::from_rgb(233, 205, 158), 0.53);
    let edge = Color32::from_rgb(43, 43, 42);
    let shadow = Color32::from_rgb(92, 87, 80);
    let light = Color32::from_rgb(248, 243, 226);
    let xy = |x, y| c + vec2(x, y);
    let shaft = |from: f32, to: f32, half: f32| {
        let center = c.x;
        let span = from + c.y..=to + c.y;
        paint.vline(center, span.clone(), (half * 2.0 + 1.2, edge));
        for (dx, width, fill) in [
            (0.0, 2.0, shadow),
            (-0.18, 1.4, steel),
            (-0.36, 0.45, light),
        ] {
            paint.vline(center + dx * half, span.clone(), (width * half, fill));
        }
    };
    let point = |y: f32, radius: f32| {
        paint.add(Shape::convex_polygon(
            vec![xy(-radius, y), xy(radius, y), xy(0.0, 11.0)],
            steel,
            (0.55, edge),
        ));
        paint.line_segment([xy(radius - 0.8, y), xy(0.0, 10.5)], (0.95, shadow));
    };
    let flutes = |y: f32| {
        let part = Rect::from_min_max(xy(-3.0, -3.0), xy(3.0, y));
        let p = paint.with_clip_rect(part.intersect(paint.clip_rect()));
        for offset in [-6.0, 0.0, 6.0, 12.0] {
            p.line_segment(
                [xy(-3.0, offset + 3.0), xy(3.0, offset - 5.0)],
                (2.1, shadow),
            );
            p.line_segment(
                [xy(-3.0, offset + 4.5), xy(3.0, offset - 3.5)],
                (0.8, light),
            );
        }
    };
    match kind {
        EndMill | BallNose | BullNose | Reamer | Drill => {
            let round = matches!(kind, BallNose | BullNose);
            let end = if kind == Drill || round { 8.0 } else { 10.0 };
            if round {
                paint.circle_filled(xy(0.0, 8.0), 3.0, steel);
                if kind == BullNose {
                    shaft(8.0, 10.0, 2.55);
                }
            }
            shaft(-10.0, end, 3.0);
            if kind == Drill {
                point(8.0, 3.0);
            }
            flutes(end);
        }
        SpotDrill | CenterDrill | Taper => {
            shaft(-10.0, 7.0, 3.4);
            if kind == CenterDrill {
                shaft(5.0, 10.0, 1.1);
            }
            point(if kind == Taper { 6.0 } else { 7.0 }, 3.4);
        }
        ThreadMill | ThreadMillSingle | Tap => {
            shaft(-10.0, -1.0, 3.3);
            shaft(-1.0, 10.0, 1.6);
            for y in [1.0, 3.0, 5.0, 7.0, 9.0] {
                if kind == ThreadMillSingle && y < 9.0 {
                    continue;
                }
                paint.hline(c.x - 2.7..=c.x + 2.7, c.y + y, (1.2, steel));
            }
        }
        TSlot | Keyseat | Dovetail | Lollipop | FormMill | Counterbore | Bore => {
            shaft(-10.0, 0.0, 3.3);
            shaft(0.0, 9.0, 1.4);
            match kind {
                Lollipop => {
                    paint.circle(xy(0.0, 7.0), 3.8, steel, (0.7, edge));
                }
                Dovetail => {
                    paint.add(Shape::convex_polygon(
                        vec![xy(-2.0, 4.0), xy(2.0, 4.0), xy(6.0, 10.0), xy(-6.0, 10.0)],
                        steel,
                        (0.7, edge),
                    ));
                }
                TSlot | Keyseat => shaft(7.0, 10.0, 5.5),
                _ => shaft(3.0, 8.0, 3.5),
            }
        }
        Probe => {
            shaft(-10.0, -3.0, 4.5);
            shaft(-3.0, 8.0, 0.9);
            paint.circle(
                xy(0.0, 8.5),
                2.2,
                Color32::from_rgb(235, 100, 88),
                (0.65, edge),
            );
        }
        _ => {
            if let Some(set) = IconSet::from_ctx(ui.ctx())
                && let Some(tex) = set.texture(tool_icons::tool_icon(kind))
            {
                let area = Rect::from_center_size(pos2(c.x, c.y), vec2(18.0, 18.0));
                paint.image(tex.id(), area, UV_FULL, p.ribbon_ink);
            }
        }
    }
}
