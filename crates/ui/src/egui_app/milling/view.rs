//! Desktop mill view defaults and orthographic fit. Original projection of
//! CamCraft's existing world bounds through the active camera basis.

use crate::state::State;
use crate::viewport::{Camera, ProjectionMode};
use egui::{Id, Ui};

/// Material is independent from the path, selection and verification
/// palettes. Respect light/custom themes and color-vision remapping.
pub(in crate::egui_app) fn surface(state: &State) -> [f32; 4] {
    use camcraft_app::{commands, schema::ColorVision};
    if state.sim.is_none()
        && state.program_sim.is_none()
        && super::slate_active(state, &commands::theme_of(&state.session_prefs))
        && commands::color_vision_of(&state.session_prefs) == ColorVision::Off
    {
        [0.56, 0.56, 0.565, 1.0]
    } else {
        [0.0; 4]
    }
}

/// Avoid carrying an old operation's selected contour over the setup.
/// Keep source and cutting planes visible together for geometry and
/// height work. The other tabs can inspect the generated path clearly.
pub(crate) fn show_source(state: &State, name: &str) -> bool {
    use crate::egui_app::{
        op_page,
        op_tabs::{SEC_GEO, SEC_HEIGHTS},
    };
    if state.sim.is_some()
        || state.program_sim.is_some()
        || !super::enabled(state)
        || !op_page::mill_target(state, name)
    {
        return true;
    }
    if !matches!(state.pane_target(), crate::state::UiTarget::Operation(ref target) if target == name)
    {
        return state.selected_names().len() > 1;
    }
    state.section_shown(SEC_GEO) || state.section_shown(SEC_HEIGHTS) || state.boundary_view.shown
}

/// Per document, like the orbit camera. No project or post data.
#[derive(Debug, Default)]
pub(crate) struct View {
    projection: Option<ProjectionMode>,
    pending: Option<(Camera, [f64; 3])>,
}

/// Defer fitting until the layout is known. This also covers a file
/// opened before the first window frame has been measured.
pub(crate) fn frame(state: &mut State, half: [f64; 3]) {
    state.mill_view.pending = super::enabled(state).then_some((state.cam, half));
}

fn fit(camera: &Camera, half: [f64; 3], aspect: f64) -> Option<f64> {
    if !aspect.is_finite() || aspect <= 0.0 || half.iter().any(|x| !x.is_finite() || *x < 0.0) {
        return None;
    }
    let (right, up, _) = camera.view_basis();
    let extent =
        |(x, y, z): (f64, f64, f64)| x.abs() * half[0] + y.abs() * half[1] + z.abs() * half[2];
    let height = (extent(right) / aspect).max(extent(up));
    let scale = camera.ortho_half_height() / camera.dist;
    // Five percent framing margin on either side of the limiting dimension.
    let d = height / (0.90 * scale);
    (d.is_finite() && d > 0.0).then(|| d.clamp(1.0, 50_000.0))
}

/// Apply defaults once. The user can freely change projection and Grid in
/// Display. Leave the previous layout's choices intact on changing modes.
pub(in crate::egui_app) fn sync(ui: &Ui, state: &mut State) {
    let mill = super::enabled(state);
    // Grid is shared across documents, while the camera lives on one.
    let grid_id = Id::unique("camcraft.mill.viewport.grid");
    let grid = ui.ctx().data(|d| d.get_temp::<bool>(grid_id));
    if mill && grid.is_none() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(grid_id, state.show_grid));
        state.show_grid = false;
        ui.ctx().request_repaint();
    } else if !mill && let Some(old) = grid {
        state.show_grid = old;
        ui.ctx().data_mut(|d| d.remove::<bool>(grid_id));
        ui.ctx().request_repaint();
    }
    if !mill {
        state.mill_view.pending = None;
        if let Some(old) = state.mill_view.projection.take() {
            state.cam.projection = old;
            ui.ctx().request_repaint();
        }
        return;
    }
    if state.mill_view.projection.is_none() {
        state.mill_view.projection = Some(state.cam.projection);
        state.cam.projection = ProjectionMode::Orthographic;
        ui.ctx().request_repaint();
    }
    let ([x0, y0], [x1, y1]) = state.viewport_rect;
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    if let Some((original, half)) = state.mill_view.pending.take()
        && state.cam.projection == ProjectionMode::Orthographic
        && original.target == state.cam.target
        && original.dist == state.cam.dist
        && original.yaw == state.cam.yaw
        && original.pitch == state.cam.pitch
        && let Some(d) = fit(&state.cam, half, f64::from(x1 - x0) / f64::from(y1 - y0))
    {
        state.cam.dist = d;
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_keeps_all_eight_corners_on_screen_for_wide_and_tall_mills() {
        for aspect in [0.45, 1.0, 1.72, 3.0] {
            for extents in [[10.0, 2.0, 6.0], [1.0, 80.0, 1.2], [75.0, 50.0, 3.0]] {
                let mut c = Camera {
                    projection: ProjectionMode::Orthographic,
                    ..Camera::default()
                };
                c.dist = fit(&c, extents, aspect).expect("valid box");
                let (r, u, _) = c.view_basis();
                let mut limit = 0.0_f64;
                for i in 0..8 {
                    let [x, y, z] = std::array::from_fn(|j| {
                        if i & (1 << j) == 0 {
                            extents[j]
                        } else {
                            -extents[j]
                        }
                    });
                    let horizontal = (x * r.0 + y * r.1 + z * r.2).abs() / aspect;
                    let vertical = (x * u.0 + y * u.1 + z * u.2).abs();
                    limit = limit.max(horizontal.max(vertical) / c.ortho_half_height());
                }
                assert!((limit - 0.90).abs() < 1e-8);
            }
        }
        assert!(fit(&Camera::default(), [0.0; 3], 1.0).is_none());
        assert!(fit(&Camera::default(), [1.0; 3], f64::NAN).is_none());
    }
}
