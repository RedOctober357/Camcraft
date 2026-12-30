//! Place the milling cube above a floating editor only when the workspace
//! supplies an unobstructed corner. The actual 3D viewport never changes.

use super::{COMPASS_PX, COMPASS_RADIUS, Hud, MARGIN, Nav, State, mill_navigation};
use egui::{FontId, Pos2, Rect, TextStyle, Ui, UiBuilder, UiStackInfo, pos2, vec2};

const ROOM: &str = "camcraft.mill.free_corner";

/// Frame-local, shared by initial HUD layout and its refresh after a press.
/// The workspace already clipped this region against its own available area.
pub(in crate::egui_app) fn offer(builder: UiBuilder, free: Rect) -> UiBuilder {
    builder.ui_stack_info(UiStackInfo::default().with_tag_value(ROOM, free))
}

#[derive(Clone, Copy)]
pub(super) struct Corner {
    pub clip: Rect,
    pub cube: Rect,
    pub caption_y: f32,
}

impl Corner {
    fn fit(free: Rect, pane: Rect, caption_h: f32) -> Option<Self> {
        // The cube itself reaches at most 25√3 from its centre. Keep the
        // caption below that silhouette, even when the headroom is tight.
        let width = COMPASS_PX + 2.0 * MARGIN;
        let height = COMPASS_PX.max(COMPASS_PX * 0.5 + COMPASS_RADIUS + caption_h + 1.0);
        if free.left() < pane.right() || free.width() < width || free.height() < height {
            return None;
        }
        let y = free.top() + (free.height() - height).min(MARGIN);
        let clip = Rect::from_min_size(pos2(free.right() - width, y), vec2(width, height));
        let cube = Rect::from_min_size(clip.min + vec2(MARGIN, 0.0), vec2(COMPASS_PX, COMPASS_PX));
        Some(Self {
            clip,
            cube,
            caption_y: clip.bottom() - caption_h - 1.0,
        })
    }

    /// Only this child draws and interacts in the reserved space. The viewport
    /// UI and its ordinary notices/controls keep their original clip and IDs.
    pub(super) fn child(self, ui: &mut Ui) -> Ui {
        let mut child = ui.new_child(UiBuilder::new().max_rect(self.clip).id_salt(ROOM));
        child.set_clip_rect(self.clip);
        child
    }

    pub(super) fn hover(self, ui: &Ui, state: &State) -> Option<Pos2> {
        if !ui.is_enabled() || state.drag.is_some() || !ui.rect_contains_pointer(self.cube) {
            return None;
        }
        ui.input(|i| i.pointer.interact_pos()).filter(|&p| {
            self.cube.contains(p) && !crate::egui_app::view_notices::covers(ui.ctx(), p)
        })
    }
}

impl Hud {
    pub(in crate::egui_app) fn for_view(
        ui: &Ui,
        state: &State,
        pane: Rect,
        items: &[Nav],
    ) -> Option<Self> {
        let mut hud = Self::with_items(pane, state.move_handles || state.rotate_handles, items)?;
        if let Some(&free) = ui
            .stack()
            .iter()
            .find_map(|s| s.tags().get_downcast::<Rect>(ROOM))
            && mill_navigation(state)
        {
            let font = ui
                .style()
                .text_styles
                .get(&TextStyle::Small)
                .cloned()
                .unwrap_or_else(|| FontId::proportional(11.0));
            let caption_h = ui
                .painter()
                .layout_no_wrap("Xg".into(), font, ui.visuals().text_color())
                .size()
                .y
                .ceil();
            if let Some(corner) = Corner::fit(free, pane, caption_h) {
                hud.compass = corner.cube;
                hud.corner = Some(corner);
            }
        }
        Some(hud)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_app::{milling, test_harness::Harness, viewport_hud, viewport_toolbar};
    use egui::{Event, Modifiers, PointerButton, accesskit::Role};
    use egui_kittest::kittest::Queryable;
    use solidcraft_ui_kit::view_compass::{self, ViewAction};

    struct Frame {
        state: State,
        height: f32,
        hud: Option<Hud>,
        picked: Option<ViewAction>,
    }

    fn build() -> Harness<'static, Frame> {
        let mut state = State::new();
        milling::desktop_defaults(&mut state);
        let start = Frame {
            state,
            height: 123.0,
            hud: None,
            picked: None,
        };
        Harness::builder()
            .with_size(vec2(1120.0, 760.0))
            .build_ui_state(
                |ui: &mut Ui, f: &mut Frame| {
                    let mut pane = ui.max_rect();
                    pane.max.x -= 395.0;
                    let free = Rect::from_min_size(
                        pane.right_top() + vec2(5.0, 0.0),
                        vec2(390.0, f.height),
                    );
                    let mut view = ui.new_child(offer(UiBuilder::new().max_rect(pane), free));
                    view.set_clip_rect(pane);
                    let hud = Hud::for_view(&view, &f.state, pane, &viewport_toolbar::DEFAULT)
                        .expect("wide enough");
                    let normal = Hud::new(pane).expect("ordinary view");
                    assert_eq!(hud.bar, normal.bar);
                    assert_eq!(hud.nav_rect(Nav::Display), normal.nav_rect(Nav::Display));
                    if let Some(corner) = hud.corner {
                        assert!(free.contains_rect(corner.clip));
                        assert!(!corner.clip.intersects(pane));
                        assert!(!hud.contains(normal.centre()));
                        assert!(hud.contains(hud.centre()));
                        assert!(corner.caption_y < free.bottom());
                    }
                    if let Some(pick) = viewport_hud::draw(
                        &mut view,
                        &hud,
                        &mut f.state,
                        None,
                        FontId::proportional(11.0),
                    ) {
                        f.picked = Some(pick);
                    }
                    assert_eq!(
                        view.clip_rect(),
                        pane,
                        "height overlays and notices keep the original clip"
                    );
                    f.hud = Some(hud);
                },
                start,
            )
    }

    fn press(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn floating_corner_keeps_click_and_drag_off_the_viewport() {
        let mut h = build();
        h.run_steps(3);
        let hud = h.state().hud.as_ref().expect("hud");
        assert!(hud.corner.is_some());
        let center = hud.centre();
        let axes = viewport_hud::view_axes(&h.state().state.cam);
        let tips = view_compass::tips(&axes, center);
        let &(axis, direction, point, _) = tips.last().expect("nearest axis");
        for event in [
            Event::PointerMoved(point),
            press(point, true),
            press(point, false),
        ] {
            h.input_mut().events.push(event);
            h.run_steps(2);
        }
        assert_eq!(h.state().picked, Some(ViewAction::Snap { axis, direction }));
        h.get_by_role_and_label(Role::Button, "Home").click();
        h.run_steps(3);
        assert_eq!(h.state().picked, Some(ViewAction::Home));
        h.get_by_role_and_label(Role::Button, "Turn around").click();
        h.run_steps(3);
        assert_eq!(h.state().picked, Some(ViewAction::TurnAround));
        h.state_mut().picked = None;
        let yaw = h.state().state.cam.yaw;
        let to = center - vec2(70.0, 5.0);
        for event in [
            Event::PointerMoved(center),
            press(center, true),
            Event::PointerMoved(to),
            press(to, false),
        ] {
            h.input_mut().events.push(event);
            h.run_steps(2);
        }
        assert_ne!(h.state().state.cam.yaw, yaw);
        assert_eq!(
            h.state().picked,
            None,
            "dragging past the edge must not snap"
        );
    }

    #[test]
    fn tall_dialog_playback_and_standard_ui_leave_the_cube_inside_the_view() {
        let mut h = build();
        h.state_mut().height = 86.0;
        h.run_steps(3);
        assert!(h.state().hud.as_ref().expect("hud").corner.is_none());
        h.state_mut().height = 140.0;
        h.state_mut().state.sim = Some(crate::state::Sim::new());
        h.run_steps(3);
        assert!(h.state().hud.as_ref().expect("hud").corner.is_none());
        h.state_mut().state.sim = None;
        h.state_mut().state.session_prefs.library.tabbed_milling = Some(false);
        h.run_steps(3);
        assert!(h.state().hud.as_ref().expect("hud").corner.is_none());
    }
}
