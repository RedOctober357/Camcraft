//! Provenance: our library's user folder and the cached shipped post scan.

use std::collections::HashSet;
use std::path::Path;

use super::{FolderScan, user_files};

/// A user file with a shipped name stays a distinct entry by path. A
/// missing user folder is normal. No script is read at this step.
pub(crate) fn include(scan: &mut FolderScan, dir: &Path) {
    let files = match user_files(dir) {
        Ok(files) => files,
        Err(why) => {
            scan.problem = Some(match scan.problem.take() {
                Some(other) => format!("{other}. {why}"),
                None => why,
            });
            return;
        }
    };
    let known: HashSet<_> = scan.extra.iter().map(|(_, path)| path.clone()).collect();
    for path in files {
        if known.contains(&path) {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
            scan.skipped
                .push(format!("not a UTF-8 post name: {}", path.display()));
            continue;
        };
        scan.extra.push((format!("{name} (user)"), path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_user_copy_cannot_replace_a_shipped_post_and_refresh_follows_the_files() {
        let folder = tempfile::tempdir().expect("test folder");
        let dir = folder.path();
        let path = dir.join("Fanuc.CPS");
        let shipped = || FolderScan {
            present: vec!["Fanuc"],
            ..Default::default()
        };
        let mut scan = shipped();
        include(&mut scan, &dir.join("no folder yet"));
        assert_eq!(scan, shipped());
        std::fs::write(&path, "this is invalid (").expect("test script");
        std::fs::write(dir.join("ignore.txt"), "").expect("other file");
        include(&mut scan, dir);
        include(&mut scan, dir);
        assert_eq!(scan.present, ["Fanuc"]);
        assert_eq!(scan.extra, [("Fanuc (user)".to_owned(), path.clone())]);
        let list = super::super::library(&scan);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "Fanuc");
        assert!(list[0].problem.is_none());
        assert_eq!(list[1].id, path.display().to_string());
        assert!(list[1].problem.is_some());
        std::fs::remove_file(path).expect("uninstall test post");
        let mut refreshed = shipped();
        include(&mut refreshed, dir);
        assert_eq!(refreshed, shipped());
    }
}
