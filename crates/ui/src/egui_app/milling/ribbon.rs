//! Milling ribbon presentation. Original fork layout using CamCraft's machine-filtered commands, menus and pin order.

use crate::ribbon_tabs::Family;
use camcraft_app::operation::Section;

/// Reorder whole families, never their commands. Pinned commands stay
/// first. Do not introduce rotary commands when the machine hides them.
pub(in crate::egui_app) fn arrange(families: &mut [Family]) {
    families.sort_by_key(|f| match f.section {
        Section::Mill2D => 0,
        Section::Mill3D => 1,
        Section::Drilling => 2,
        Section::MultiAxis => 3,
        Section::Probing => 4,
        _ => 5,
    });
}

/// Leave a predictable set of primary cutters on a wide monitor. The
/// original fit still wins on small displays, and the menu keeps every
/// available operation. A single extra command takes the place of More.
pub(in crate::egui_app) fn limit(families: &[Family], pinned: &[usize], counts: &mut [usize]) {
    for (family, shown) in families.iter().zip(counts.iter_mut()) {
        let primary = match family.section {
            Section::Mill2D => 4,
            Section::Mill3D => 2,
            Section::Drilling => 3,
            Section::MultiAxis => 2,
            Section::Probing => 1,
            _ => continue,
        };
        let first = family
            .kinds
            .iter()
            .take_while(|id| pinned.contains(id))
            .count()
            .max(primary);
        if family.kinds.len() > first + 1 {
            *shown = (*shown).min(first);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ribbon_tabs::families;
    use camcraft_app::machine::Kind;

    #[test]
    fn mill_groups_keep_pinned_commands_and_rotary_availability() {
        let mut wide = families(Kind::Mill, true, &[]);
        let before = wide.clone();
        arrange(&mut wide);
        assert_eq!(wide.len(), before.len());
        assert!(before.iter().all(|f| wide.contains(f)));
        let order: Vec<_> = wide.iter().map(|f| f.section).collect();
        assert_eq!(
            order,
            [
                Section::Mill2D,
                Section::Mill3D,
                Section::Drilling,
                Section::MultiAxis,
                Section::Probing
            ]
        );
        let pins: Vec<_> = wide
            .first()
            .expect("2D")
            .kinds
            .iter()
            .copied()
            .take(6)
            .collect();
        let mut counts: Vec<_> = wide.iter().map(|f| f.kinds.len()).collect();
        limit(&wide, &pins, &mut counts);
        assert_eq!(counts.first(), Some(&6));
        let mut narrow = families(Kind::Mill, false, &pins);
        arrange(&mut narrow);
        assert!(narrow.iter().all(|f| f.section != Section::MultiAxis));
        let mut fitted = vec![1; narrow.len()];
        limit(&narrow, &pins, &mut fitted);
        assert!(fitted.iter().all(|n| *n == 1));
    }
}
