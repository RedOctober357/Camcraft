//! Find work offsets by programming number or by their controller label. Original UI over the selected post's names.
// Modified for RedOctober357/Camcraft to support the tabbed milling workspace.
use super::{Ui, WorkOffsets, entries, entry_text, normalized, offset_of};
use crate::egui_app::layout::{SearchItem, searchable_combo_by};
use std::cell::LazyCell;

fn compact(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// A bare integer is always an offset number, not digits inside a
/// controller label. A label may include spaces, punctuation and letters.
fn matches(slots: &[usize], table: &WorkOffsets, query: &str) -> Vec<usize> {
    let text = compact(query);
    let numeric = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let number = text.parse::<u32>().ok();
    slots
        .iter()
        .enumerate()
        .filter_map(|(row, &slot)| {
            let include = if numeric {
                number == Some(offset_of(Some(slot)))
            } else {
                text.is_empty()
                    || table
                        .names
                        .get(slot)
                        .is_some_and(|name| compact(name).contains(&text))
            };
            include.then_some(row)
        })
        .collect()
}

/// The row already says Work offset. Put the actual controller word first
/// so a narrow field still distinguishes P5, P55 and P59.
fn closed(table: &WorkOffsets, slot: Option<usize>) -> String {
    let n = offset_of(slot);
    if n > table.max {
        return format!("{n} - unavailable on this post");
    }
    match table
        .names
        .get(slot.unwrap_or(0))
        .filter(|s| !s.trim().is_empty())
    {
        Some(name) => format!("{name} · {n}"),
        None => n.to_string(),
    }
}

/// The combo never changes the selected value while filtering. The original
/// picker queues SetSetupWorkOffset / SetDocumentWorkOffset on selection.
pub(super) fn dropdown(
    ui: &mut Ui,
    setup: Option<&str>,
    table: &WorkOffsets,
    width: f32,
    chosen: &mut Option<usize>,
) -> egui::Response {
    let current = *chosen;
    let slots = LazyCell::new(|| entries(table, current));
    let rows = || {
        slots
            .iter()
            .map(|&i| {
                let mut row =
                    SearchItem::new(entry_text(table, Some(i)), normalized(Some(i)) == current);
                row.enabled = offset_of(Some(i)) <= table.max;
                row
            })
            .collect::<Vec<_>>()
    };
    let id = format!("mill_offsets_{}", setup.unwrap_or_default());
    let (response, picked) =
        searchable_combo_by(ui, &id, &closed(table, current), width, rows, |_, query| {
            matches(&slots, table, query)
        });
    if let Some(&slot) = picked.and_then(|row| slots.get(row)) {
        *chosen = normalized(Some(slot));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_app::test_harness::Harness;
    use egui::{Event, Key, accesskit::Role};
    use egui_kittest::kittest::Queryable;

    fn table() -> WorkOffsets {
        let names = (1..=105)
            .map(|n| {
                if n <= 6 {
                    format!("G{}", 53 + n)
                } else {
                    format!("G54 P{}", n - 6)
                }
            })
            .collect();
        WorkOffsets {
            indexed: true,
            max: 105,
            names,
        }
    }

    #[test]
    fn milling_offset_filter_distinguishes_number_from_controller_word() {
        let t = table();
        let slots = entries(&t, Some(108));
        assert_eq!(closed(&t, None), "G54 · 1");
        assert_eq!(closed(&t, Some(60)), "G54 P55 · 61");
        assert_eq!(closed(&t, Some(104)), "G54 P99 · 105");
        assert!(closed(&t, Some(108)).starts_with("109 - unavailable"));
        assert_eq!(matches(&slots, &t, "61"), [60]);
        assert_eq!(matches(&slots, &t, "P55"), [60]);
        assert_eq!(matches(&slots, &t, "g54p55"), [60]);
        assert_eq!(matches(&slots, &t, "G54 P55"), [60]);
        assert_eq!(matches(&slots, &t, "55"), [54]);
        assert!(matches(&slots, &t, "0").is_empty());
        assert!(matches(&slots, &t, "P100").is_empty());
        assert_eq!(matches(&slots, &t, "").len(), 106);
        assert_eq!(matches(&slots, &t, "109"), [105]);
        assert_eq!(
            matches(&slots, &t, "999999999999999999999"),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn milling_offset_filter_keeps_the_choice_until_the_operator_selects() {
        let t = table();
        let mut h = Harness::builder().build_ui_state(
            move |ui, chosen: &mut Option<usize>| {
                let response = dropdown(ui, Some("Top"), &t, 230.0, chosen);
                crate::egui_app::fields::named(response, "Work offset");
            },
            None,
        );
        h.run_steps(3);
        for key in [Key::Escape, Key::Enter] {
            h.get_by_role_and_label(Role::ComboBox, "Work offset")
                .click();
            h.run_steps(3);
            h.event(Event::Text("p55".to_owned()));
            h.run_steps(3);
            assert!(h.query_by_label("Work offset 61 (G54 P55)").is_some());
            assert_eq!(*h.state(), None);
            h.key_press(key);
            h.run_steps(3);
            assert_eq!(*h.state(), (key == Key::Enter).then_some(60));
        }
    }
}
