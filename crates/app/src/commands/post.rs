//! SelectPost: set the document's post script (M3.3 A).
//! Modified for RedOctober357/Camcraft to honor the default post on new jobs.
//! Setup furniture, like `LoadMachine`: no geometry changes, the
//! command writes only the world singleton and its inverse writes the
//! previous value back. A manual pick validates a file on an empty
//! stream. Starting a blank project only reads the library manifest.
//! Provenance: our document post selection and library preference rules.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::post::engine;
use crate::post_library::{PostEntry, PostSource as LibrarySource};
use crate::post_source::{self, PostSource};
use crate::posting;
use crate::schema::PostRef;

#[derive(Debug)]
pub struct SelectPost {
    prev: PostRef,
    prev_source: PostSource,
    next: PostRef,
    next_source: PostSource,
}

impl SelectPost {
    /// Choose a post script. A `File` reference must be readable and
    /// must run: an unreadable path or a script that throws at open
    /// names itself in the refusal (the Prime Directive has no
    /// "we'll find out when we post" clause). A `Named` reference must
    /// exist in the shipped registry (M3.3 B): the picker only offers
    /// real names, so a stranger is a corrupt project, and a corrupt
    /// project's post choice is refused the same way.
    pub fn new(world: &World, next: PostRef) -> Result<Self, CommandError> {
        let next = posting::aliases::current_ref(next);
        validate(&next)?;
        let prev = posting::document_post_of(world);
        let prev_source = post_source::document(world);
        // A deliberate pick of the machine's or library's choice pins
        // that post, so a later machine change cannot replace it.
        if prev == next && !Self::can_pin(world) {
            return Err(CommandError::Invalid(
                "that post is already selected".to_owned(),
            ));
        }
        Ok(Self { prev, prev_source, next, next_source: PostSource::User })
    }

    /// Whether explicitly picking the document's post again would pin it.
    #[must_use]
    pub fn can_pin(world: &World) -> bool {
        match post_source::document(world) {
            PostSource::Machine => true,
            PostSource::Default => {
                let current = posting::document_post_of(world);
                current != PostRef::Builtin && !posting::needs_post(&current)
            }
            PostSource::User => false,
        }
    }

    /// Hold a blank project whose configured post was refused. Keeping the
    /// source Default lets a compatible machine choose its own post later.
    #[must_use]
    pub fn unresolved_default(world: &World) -> Option<Self> {
        let prev = posting::document_post_of(world);
        let prev_source = post_source::document(world);
        (prev == PostRef::Builtin && prev_source == PostSource::Default).then(|| Self {
            prev,
            prev_source,
            next: PostRef::Named(posting::REQUIRED_POST.into()),
            next_source: PostSource::Default,
        })
    }

    /// Seed a blank document from one persistent entry of the picker scan.
    /// Never open a path supplied by preferences alone. Read just this
    /// manifest afresh, without calling onOpen, onClose or posting a job.
    /// The ordinary post gate still validates the actual program at use.
    pub fn library_default(
        world: &World,
        scan: &posting::FolderScan,
        id: &str,
    ) -> Result<Option<Self>, CommandError> {
        let prev = posting::document_post_of(world);
        let prev_source = post_source::document(world);
        if prev_source != PostSource::Default || prev != PostRef::Builtin {
            return Ok(None);
        }
        let name = posting::aliases::current_name(id);
        let (next, row, source) = if scan.present.contains(&name) {
            (PostRef::Named(name.into()), crate::post_store::builtin_row(name), LibrarySource::Builtin)
        } else if let Some((_, path)) = scan.extra.iter().find(|(_, p)| p.to_str() == Some(id)) {
            (PostRef::File(id.into()), crate::post_store::user_row(path), LibrarySource::File(path.clone()))
        } else {
            return Err(CommandError::Invalid(scan.problem.clone().unwrap_or_else(|| "not in the post library".into())));
        };
        let entry = PostEntry::from_row(&row, name.into(), name.into(), source);
        if let Some(why) = entry.problem.as_ref() {
            return Err(CommandError::Invalid(why.clone()));
        }
        let kind = crate::machine::kind_of(world);
        match entry.serves_kind(kind, posting::post_serves) {
            Some(true) => {}
            Some(false) => return Err(CommandError::Invalid(format!("does not serve {} machines", kind.label()))),
            None => return Err(CommandError::Invalid("the script does not declare which machines it serves".into())),
        }
        if posting::post_name(&next) == posting::post_name(&prev) {
            return Ok(None);
        }
        Ok(Some(Self { prev, prev_source, next, next_source: PostSource::Default }))
    }
}

/// The front-door check every manual post choice passes (`SelectPost`, and a
/// setup's own post, #343): a file must read and run, a registry name
/// must exist.
pub(crate) fn validate(next: &PostRef) -> Result<(), CommandError> {
    match next {
        PostRef::File(path) => {
            let text = crate::session_files::read_post(path)
                .map_err(|e| CommandError::Invalid(format!("post script {path}: {e}")))?;
            engine::run(&text, &serde_json::Value::Null, "")
                .map_err(|e| CommandError::Invalid(format!("post script {path} does not run: {e}")))?;
        }
        PostRef::Named(name) => {
            if !posting::BUILTINS.iter().any(|(n, _)| n == name) {
                return Err(CommandError::Invalid(format!(
                    "built-in post {name} is not in the registry"
                )));
            }
        }
        PostRef::Builtin => {}
    }
    Ok(())
}

impl Command for SelectPost {
    fn apply(&self, world: &World) {
        posting::post_set(world, &self.next);
        post_source::document_set(world, self.next_source);
    }

    fn invert(&self, world: &World) {
        posting::post_set(world, &self.prev);
        post_source::document_set(world, self.prev_source);
    }
}
