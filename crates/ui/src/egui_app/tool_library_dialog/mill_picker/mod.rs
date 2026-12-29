//! Original milling picker filters over CamCraft's tool rows and setup membership.
//! Filtering retains the original row indices, including when names coincide.

use std::rc::Rc;

use camcraft_app::{model, setup, tools::ToolKind};
use crate::state::{State, ToolHits, ToolSource};
use super::categories;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Filter {
    pub family: Option<usize>,
    pub kinds: Vec<ToolKind>,
    pub setup: Option<String>,
}

impl Filter {
    /// A setup only restricts the document page. Match operations with the
    /// app's own rules, including the implicit first setup.
    pub(super) fn setup_tools(&self, state: &State, source: ToolSource) -> Option<Vec<String>> {
        let name = self.setup.as_deref().filter(|_| source == ToolSource::Document)?;
        let world = &state.world;
        Some(setup::operation_order(world)
            .into_iter()
            .filter_map(|(_, e)| model::operation_of(world, &e))
            .filter(|op| setup::belongs(world, op.setup.as_deref(), name))
            .map(|op| op.tool)
            .collect())
    }

    /// Build only when a shelf input changes. The original complete record
    /// set remains the source of the selected tool and its comparison.
    pub(super) fn subset(&self, hits: &ToolHits, names: Option<&[String]>) -> Option<ToolHits> {
        if self.family.is_none() && self.kinds.is_empty() && names.is_none() {
            return None;
        }
        let matches = hits.hits.iter().copied().filter(|&index| {
            let Some(row) = hits.rows.get(index) else { return false };
            let kind = row.tool.kind;
            names.is_none_or(|names| names.contains(&row.name))
                && (self.kinds.is_empty() || self.kinds.contains(&kind))
                && self.family.is_none_or(|i| categories::GROUPS.get(i)
                    .is_some_and(|(_, group)| group.contains(&categories::category_of(kind))))
        }).collect();
        Some(ToolHits { rows: Rc::clone(&hits.rows), hits: matches })
    }
}
