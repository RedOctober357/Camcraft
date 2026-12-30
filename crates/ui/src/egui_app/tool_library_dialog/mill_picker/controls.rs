//! Shared painting and accessible controls for the original milling tool window.
//! All custom rows have one focus stop. Cells use the form seam for readable
//! text, with the unabridged value available even in narrow panels.

use crate::egui_app::{layout, library_view, theme};
use egui::{
    Align, Color32, Layout, Rect, Response, RichText, Role, Sense, StrokeKind, Ui, UiBuilder,
    WidgetInfo, vec2,
};

pub(super) fn surface() -> Color32 {
    let p = theme::current();
    p.ink_alt.lerp_to_gamma(p.text, 0.065)
}

pub(super) fn edge() -> Color32 {
    let p = theme::current();
    p.border.lerp_to_gamma(p.text, 0.10)
}

pub(super) fn slab(ui: &Ui, rect: Rect) {
    ui.painter()
        .rect(rect, 0.0, surface(), (1.0, edge()), StrokeKind::Inside);
}

/// An independent pane must not paint outside its allocated space, even
/// when it contains an existing kit widget with a preferred minimum size.
pub(super) fn place<R>(ui: &mut Ui, id: &str, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    library_view::place(ui, id, rect, |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(rect));
        add(ui)
    })
}

pub(super) fn line(ui: &mut Ui, height: f32) -> Rect {
    ui.allocate_space(vec2(ui.available_width().max(1.0), height))
        .1
}

/// The next column bounded by the row. Any cell outside its scroll
/// viewport retains its allocated width, including when the last one clips.
pub(super) fn take(row: &mut Rect, width: f32) -> Rect {
    let cell = row.with_max_x((row.left() + width).min(row.right()));
    row.min.x = cell.max.x;
    cell
}

pub(super) fn text(ui: &mut Ui, rect: Rect, words: impl Into<RichText>) {
    if rect.width() <= 2.0 || !ui.is_rect_visible(rect) {
        return;
    }
    let mut label = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    label.set_clip_rect(ui.clip_rect().intersect(rect));
    label.style_mut().interaction.selectable_labels = false;
    layout::list_row_truncated(&mut label, words.into().size(13.0));
}

/// Native kit weight for tree branches and the two grid headers. In the
/// slate palette a strong text color alone barely differs from body text.
pub(super) fn heading(words: impl Into<RichText>) -> RichText {
    words
        .into()
        .font(solidcraft_ui_kit::type_face::semibold(13.0))
        .strong()
}

/// A single action may fill an entire table row or tree line.
pub(super) fn hit(ui: &Ui, rect: Rect, id: egui::Id, name: &str, selected: bool) -> Response {
    let r = ui.interact(rect, id, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, name));
    if r.clicked() {
        r.request_focus();
    }
    if r.gained_focus() {
        r.scroll_to_me(None);
    }
    if r.has_focus() {
        ui.painter().rect_stroke(
            rect,
            0.0,
            (1.0, theme::current().selection_stroke),
            StrokeKind::Inside,
        );
    }
    r
}

pub(super) fn wash(ui: &Ui, r: &Response, selected: bool) {
    let p = theme::current();
    if selected || r.hovered() {
        let fill = if selected {
            p.selection_bg
        } else {
            surface().lerp_to_gamma(p.text, 0.085)
        };
        ui.painter().rect_filled(r.rect.shrink(1.0), 0.0, fill);
    }
}

pub(super) fn chevron(ui: &Ui, rect: Rect, open: bool) {
    let c = rect.center();
    let points = if open {
        [
            c + vec2(-3.0, -1.5),
            c + vec2(0.0, 1.5),
            c + vec2(3.0, -1.5),
        ]
    } else {
        [
            c + vec2(-1.5, -3.0),
            c + vec2(1.5, 0.0),
            c + vec2(-1.5, 3.0),
        ]
    };
    for edge in points.windows(2) {
        ui.painter()
            .line_segment([edge[0], edge[1]], (1.1, theme::current().text_dim));
    }
}

pub(super) fn tab(ui: &Ui, rect: Rect, name: &str, selected: bool) -> bool {
    let p = theme::current();
    let rect = rect.shrink(0.5);
    let r = hit(
        ui,
        rect,
        ui.make_persistent_id(("mill-picker-tab", name)),
        name,
        selected,
    );
    ui.ctx().accesskit_node_builder(r.id, |node| {
        node.set_role(egui::accesskit::Role::Tab);
        node.set_selected(selected);
        node.set_label(name);
    });
    if selected {
        ui.painter()
            .hline(rect.x_range(), rect.top() + 1.0, (2.0, p.accent));
    } else {
        ui.painter().rect_filled(
            rect.shrink(1.0),
            0.0,
            if r.hovered() {
                p.field_hover
            } else {
                p.ink_alt
            },
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        name,
        egui::FontId::proportional(13.0),
        p.text,
    );
    r.clicked()
}

/// Keep the short visible verb and the operation-specific accessible
/// name together. Disabled actions do not take pointer or keyboard input.
pub(super) fn button(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    words: &str,
    enabled: bool,
    primary: bool,
) -> Response {
    let p = theme::current();
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    if !enabled {
        child.disable();
    }
    let r = hit(
        &child,
        rect,
        ui.make_persistent_id(("mill-action", name)),
        name,
        false,
    );
    let (bg, fg) = if primary && enabled {
        (
            if r.hovered() {
                p.accent_hover
            } else {
                p.accent
            },
            p.well,
        )
    } else {
        (
            if r.hovered() {
                p.field_hover
            } else {
                surface()
            },
            if enabled { p.text } else { p.text_faint },
        )
    };
    let border = if primary && enabled {
        bg
    } else {
        p.border.lerp_to_gamma(p.text, 0.35)
    };
    child
        .painter()
        .rect(rect.shrink(0.5), 2.0, bg, (1.0, border), StrokeKind::Inside);
    child.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        words,
        egui::FontId::proportional(12.5),
        fg,
    );
    r
}

/// A read-only grid of cells uses light rules rather than individual
/// bordered fields. The header has a stronger baseline.
pub(super) fn grid_line(ui: &Ui, row: Rect, head: bool) {
    let p = theme::current();
    if head {
        ui.painter().rect_filled(row, 0.0, p.viewport);
    }
    let color = if head { p.text_dim } else { edge() };
    ui.painter().hline(
        row.x_range(),
        row.bottom() - 0.5,
        (if head { 1.0 } else { 0.6 }, color),
    );
}

pub(super) use super::art::cutter;
