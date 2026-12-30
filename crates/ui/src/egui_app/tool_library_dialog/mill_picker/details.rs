//! The Info tab uses the stored record of the selected source, including
//! its own cutter profile and holder when it has one. The projected mesh
//! shares the editor's cache; the operation's small thumbnail has its own.

use super::super::{
    list,
    model::{self, ToolModel},
    my_tools, preview, tool_card,
};
use super::{
    Filter,
    filters::kind_label,
    project, rows,
    table::{self, length},
};
use crate::egui_app::{layout, library_view::star, theme, tool_model_view::View};
use crate::state::{Orbit, State, ToolRow, ToolSource};
use camcraft_app::units::Unit;
use egui::{Align, Align2, FontId, Layout, Rect, RichText, ScrollArea, Shape, Ui, pos2, vec2};

pub(super) fn draw(ui: &mut Ui, state: &mut State, source: ToolSource, selected: Option<&ToolRow>) {
    let _cost = crate::frame_cost::span("ui/tool_library.mill.info");
    let Some(r) = selected else {
        layout::note(ui, tool_card::NOTHING);
        return;
    };
    let height = (ui.available_height() * 0.43).clamp(169.0, 306.0);
    let key = (source == ToolSource::Document, r.id());
    ScrollArea::vertical()
        .id_salt(("tool-details", key))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 7.0).max(100.0));
            ui.spacing_mut().item_spacing.y = 4.0;
            let u = Filter::unit(state);
            let from = if source == ToolSource::Document {
                format!("Documents  ›  {}", project(state))
            } else if r.mine {
                "Local  ›  My tools".into()
            } else {
                "CamCraft library  ›  Shipped".into()
            };
            layout::list_row_truncated(
                ui,
                RichText::new(&from)
                    .size(11.5)
                    .color(theme::current().text_dim),
            )
            .on_hover_text(from);
            layout::list_row_wrapped(ui, super::controls::heading(table::title(r, u)).size(15.0));
            let model = model::stored(state, r, source);
            if !model.as_deref().is_some_and(|m| drawing(ui, m, u, height)) {
                layout::note(ui, tool_card::NO_DRAWING);
            }
            ui.spacing_mut().item_spacing = vec2(12.0, 6.0);
            info(ui, state, source, r, u, model.as_deref());
            if source == ToolSource::Catalog {
                let id = my_tools::star_id(&r.name, r.mine);
                let favorite = state.session_prefs.library.tool_is_favorite(&id);
                if layout::small_button(ui, if favorite { star::REMOVE } else { star::ADD })
                    .clicked()
                {
                    my_tools::toggle(state, &id);
                }
            }
        });
}

fn info(
    ui: &mut Ui,
    state: &State,
    source: ToolSource,
    row: &ToolRow,
    u: Unit,
    model: Option<&ToolModel>,
) {
    let t = &row.tool;
    let mm = |v| length(v, u);
    let catalog = &t.catalog;
    field(ui, "Description", &row.name);
    if let Some(s) = &catalog.vendor {
        field(ui, "Vendor", s);
    }
    if let Some(s) = &catalog.part_number {
        field(ui, "Product ID", s);
    }
    field(ui, "Diameter", &mm(t.diameter));
    if t.shank_d > 0.0 {
        field(ui, "Shaft diameter", &mm(t.shank_d));
    }
    field(ui, "Overall length", &mm(t.flute_len + t.shank_len));
    if let Some(m) = model.filter(|m| row.holder.is_some() && m.dims.holder.is_some()) {
        field(ui, "Length below holder", &mm(m.dims.stick_out));
    }
    if t.flute_len > 0.0 {
        field(ui, "Flute length", &mm(t.flute_len));
    }
    field(ui, "Type", &kind_label(t.kind));
    if let Some(z) = t.flutes {
        field(ui, "Flutes", &z.to_string());
    }
    if t.corner_r > 0.0 {
        field(ui, "Corner radius", &mm(t.corner_r));
    }
    if t.pitch > 0.0 {
        field(ui, "Pitch", &mm(t.pitch));
    }
    if t.tip_angle > 0.0 {
        field(ui, "Tip angle", &format!("{}°", t.tip_angle));
    }
    if let Some(m) = t.tool_material {
        field(ui, "Material", m.label());
    }
    if let Some(s) = &catalog.coating {
        field(ui, "Coating", s);
    }
    if let Some(angle) = catalog.helix_deg {
        field(ui, "Helix", &format!("{angle}°"));
    }
    if source == ToolSource::Document || row.mine {
        let [(holder, checks), (gauge, why)] = list::holder_words(row, u);
        field(ui, "Holder", &holder);
        if row.holder.is_some() {
            field(ui, "Gauge length", &gauge);
            layout::note(ui, checks).on_hover_text(why);
        } else if let Some((diameter, height)) = model.and_then(|m| m.dims.holder) {
            // Without a linked or imported holder the renderer shows the
            // same simple collision cylinder as the rest of the library.
            let size = format!("Ø{} × {}", list::compact(diameter, u), mm(height));
            field_hint(ui, "Collision envelope", &size, Some(&checks));
        } else {
            layout::note(ui, checks).on_hover_text(why);
        }
    }
    let fit = rows::target(state);
    let verdict = if rows::fits(row, &fit) {
        "Compatible kind"
    } else {
        "Incompatible kind"
    };
    field(ui, &fit.words, verdict);
    if row.name_taken() {
        layout::note(ui, "A different tool has this name in the document.");
    } else if row.in_document {
        if let Some(n) = row.number {
            field(ui, "Document", &format!("T{n}"));
        }
        let users = tool_card::users(state, &row.name);
        let names = if users.is_empty() {
            "No operation".to_owned()
        } else {
            users.join("\n")
        };
        field(ui, "Used by", &names);
    } else {
        layout::note(ui, tool_card::NOT_YET);
    }
    if let Some(s) = &catalog.notes {
        layout::note(ui, s.clone());
    }
}

fn field(ui: &mut Ui, label: &str, value: &str) {
    field_hint(ui, label, value, None);
}

fn field_hint(ui: &mut Ui, label: &str, value: &str, hint: Option<&str>) {
    let p = theme::current();
    let start = ui.cursor().top();
    ui.columns(2, |columns| {
        columns[0].with_layout(Layout::top_down(Align::RIGHT), |ui| {
            layout::list_row_wrapped(ui, RichText::new(label).size(12.4));
        });
        // egui's default columns are justified. Give both cells ordinary
        // wrapping so narrow words retain their natural letter spacing.
        columns[1].with_layout(Layout::top_down(Align::LEFT), |ui| {
            let row = layout::list_row_wrapped(ui, super::controls::heading(value).size(12.4));
            if let Some(hint) = hint {
                row.on_hover_text(hint);
            }
        });
    });
    let end = ui.cursor().top();
    let area = ui.max_rect();
    let rule = (0.65, p.border.lerp_to_gamma(p.text, 0.28));
    let gap = ui.spacing().item_spacing.y * 0.5;
    ui.painter().hline(area.x_range(), end - gap, rule);
    ui.painter()
        .vline(area.center().x, start - gap..=end - gap, rule);
}

/// Orthographic front elevation. Scale the complete model, including a
/// non-revolved body, and derive the ruler from the same camera.
fn drawing(ui: &mut Ui, model: &ToolModel, unit: Unit, height: f32) -> bool {
    let (mesh, parts, (lo, hi)) = model.shown(true, true);
    if mesh.is_empty() {
        return false;
    }
    let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
    let target = rect.shrink2(vec2(9.0, height * 0.15));
    let mut orbit = Orbit {
        pitch: -0.45,
        yaw: 0.9 - std::f32::consts::FRAC_PI_2,
        ..Default::default()
    };
    let Some(base) = View::fit(lo, hi, target, &orbit) else {
        return false;
    };
    let span = (base.screen(hi) - base.screen(lo)).abs();
    let fit = (target.width() / span.x.max(1.0)).min(target.height() / span.y.max(1.0));
    orbit.zoom = fit.log2();
    let Some(view) = View::fit(lo, hi, target, &orbit) else {
        return false;
    };
    let (response, painter) = ui.allocate_painter(rect.size(), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return true;
    }
    let p = theme::current();
    painter.rect_filled(rect, 0.0, p.ink);
    let origin = view.screen([0.0; 3]);
    let grid = p.field_hover.lerp_to_gamma(p.accent, 0.28);
    for i in 0..=(rect.width() / 16.0) as usize {
        painter.vline(rect.left() + i as f32 * 16.0, rect.y_range(), (0.55, grid));
    }
    for i in 0..=(rect.height() / 16.0) as usize {
        painter.hline(rect.x_range(), rect.top() + i as f32 * 16.0, (0.55, grid));
    }
    painter.hline(rect.x_range(), origin.y, (1.0, p.well));
    painter.vline(origin.x, rect.y_range(), (0.8, p.accent));
    painter.add(Shape::Mesh(preview::projected(
        &view, mesh, parts, target, &orbit,
    )));
    painter.circle_filled(origin, 2.0, p.text);
    let font = FontId::proportional(10.5);
    painter.text(
        rect.left_top() + vec2(5.0, 5.0),
        Align2::LEFT_TOP,
        "FRONT",
        font.clone(),
        p.text_dim,
    );
    painter.text(
        pos2(origin.x + 4.0, rect.top() + 5.0),
        Align2::LEFT_TOP,
        "Z",
        font.clone(),
        p.accent,
    );
    let scale = view.screen([1.0, 0.0, 0.0]).distance(origin);
    let mm = if unit == Unit::Inches { 25.4 } else { 1.0 };
    let size = 10.0_f32.powf((45.0 / scale / mm).log10().floor());
    let bar = size * mm * scale;
    if bar.is_finite() && bar > 0.0 {
        let x = rect.left() + 8.0;
        let y = rect.bottom() - 12.0;
        painter.hline(x..=x + bar, y, (1.0, p.text));
        for x in [x, x + bar] {
            painter.vline(x, y - 5.0..=y, (1.0, p.text));
        }
        painter.text(
            pos2(x + bar + 5.0, y),
            Align2::LEFT_CENTER,
            format!("{size} {}", unit.suffix()),
            font,
            p.text,
        );
    }
    response.on_hover_text(preview::caption(model));
    true
}
