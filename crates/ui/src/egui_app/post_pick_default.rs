//! The library's initial post on a new document. Provenance: our picker and setup rules.

use camcraft_app::commands::SelectPost;
use camcraft_app::post_source::{self, PostSource};
use camcraft_app::schema::PostRef;
use camcraft_app::{machine, posting, setup, setup_mount};

use super::{MachineFilter, extra, folder_scan, matching};
use crate::state::State;
use crate::status_reasons::DEFAULT_POST;

impl State {
    /// A choice on one setup cannot resolve another's missing post. The
    /// Issues card reads the actual references, also after a reopen or undo.
    pub(crate) fn clear_resolved_post_notice(&mut self) {
        if self.issues_view.reasons.get(DEFAULT_POST).is_some()
            && !posting::needs_post(&posting::post_of(&self.world))
            && !setup::names(&self.world)
                .iter()
                .any(|name| posting::needs_post(&setup_mount::post_of(&self.world, Some(name))))
        {
            self.clear_reason(DEFAULT_POST);
        }
    }

    /// The machine had first choice. A later mount can still provide its own
    /// post because the library choice is a default, not a manual selection.
    pub(crate) fn start_with_default_post(&mut self) {
        let Some(id) = self.session_prefs.library.default_post.as_deref() else {
            return;
        };
        if post_source::document(&self.world) != PostSource::Default
            || posting::post_of(&self.world) != PostRef::Builtin
        {
            return;
        }
        let scan = folder_scan();
        let (_, mounted) = machine::of(&self.world);
        let filter = MachineFilter::from_machine(mounted.as_ref());
        let name = posting::aliases::current_name(id);
        let mismatch = if scan.present.contains(&name) {
            matching::why_not_builtin(name, &filter)
        } else {
            scan.extra
                .iter()
                .find(|(_, path)| path.to_str() == Some(id))
                .and_then(|(_, path)| extra::why_not_default(path, &filter))
        };
        let result = match mismatch {
            Some(why) => Err(why.words()),
            None => {
                SelectPost::library_default(&self.world, &scan, id).map_err(|err| err.to_string())
            }
        };
        match result {
            Ok(Some(command)) => self.history.execute(&self.world, command),
            Ok(None) => {}
            Err(why) => {
                if let Some(command) = SelectPost::unresolved_default(&self.world) {
                    self.history.execute(&self.world, command);
                    let reason = format!("Could not use the default post '{id}' ({why}).");
                    self.fail(DEFAULT_POST, "default post not applied", reason);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "post_pick_default_tests.rs"]
mod tests;
