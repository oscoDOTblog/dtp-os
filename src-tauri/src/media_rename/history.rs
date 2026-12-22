//! Carries out renames and keeps a log of them, so they can be undone even after
//! the app has been closed.

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{Problem, Rename};

/// How many renames can be undone. Older ones are forgotten.
const HISTORY_LIMIT: usize = 10;

/// The renames made by one click of the Rename button.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    pub id: u64,
    pub folder: PathBuf,
    pub renamed_at: DateTime<Utc>,
    pub renames: Vec<Rename>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    /// `None` if nothing could be renamed.
    pub batch: Option<Batch>,
    pub problems: Vec<Problem>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Undone {
    pub restored: usize,
    pub problems: Vec<Problem>,
}

pub struct History {
    /// Held while the log is in use, so that two commands can't overwrite each
    /// other's changes.
    log: Mutex<PathBuf>,
}

impl History {
    pub fn new(log: PathBuf) -> Self {
        Self {
            log: Mutex::new(log),
        }
    }

    /// Past renames that can be undone, oldest first.
    pub fn batches(&self) -> io::Result<Vec<Batch>> {
        load(&self.log.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Renames files inside `folder`. Never replaces an existing file.
    ///
    /// Fails without renaming anything if the log can't be written, because
    /// then there would be no way back.
    pub fn apply(&self, folder: PathBuf, renames: Vec<Rename>) -> io::Result<Applied> {
        let log = self.log.lock().unwrap_or_else(PoisonError::into_inner);
        let mut batches = load(&log)?;
        let mut batch = Batch {
            id: batches.last().map_or(1, |last| last.id + 1),
            folder,
            renamed_at: Utc::now(),
            renames,
        };
        // Logged before the first rename, so undo works even if the app is
        // closed halfway through.
        batches.push(batch.clone());
        save(&log, &batches)?;
        batches.pop();

        let mut problems = Vec::new();
        batch.renames.retain(|Rename { from, to }| {
            rename(&batch.folder, from, to)
                .map_err(|error| {
                    problems.push(Problem {
                        name: from.clone(),
                        reason: error.to_string(),
                    })
                })
                .is_ok()
        });

        let batch = (!batch.renames.is_empty()).then_some(batch);
        batches.extend(batch.clone());
        let excess = batches.len().saturating_sub(HISTORY_LIMIT);
        batches.drain(..excess);
        // If this fails, the log still lists the renames that didn't happen,
        // which undo copes with.
        let _ = save(&log, &batches);
        Ok(Applied { batch, problems })
    }

    /// Gives the files of a past rename their old names back.
    pub fn undo(&self, id: u64) -> io::Result<Undone> {
        let log = self.log.lock().unwrap_or_else(PoisonError::into_inner);
        let mut batches = load(&log)?;
        let index = batches
            .iter()
            .position(|batch| batch.id == id)
            .ok_or_else(|| io::Error::other("This rename has already been undone"))?;
        let Batch {
            folder, renames, ..
        } = &mut batches[index];
        if !folder.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!(
                    "{} can't be found. If it's on another drive, connect it and try again",
                    folder.display()
                ),
            ));
        }

        let mut undone = Undone {
            restored: 0,
            problems: Vec::new(),
        };
        // What stays in the log are the files that could still be restored.
        renames.retain(|Rename { from, to }| {
            if !exists(&folder.join(to)) {
                let never_renamed = exists(&folder.join(from));
                if !never_renamed {
                    undone.problems.push(Problem {
                        name: to.clone(),
                        reason: "No longer in the folder".into(),
                    });
                }
                return false;
            }
            match rename(folder, to, from) {
                Ok(()) => {
                    undone.restored += 1;
                    false
                }
                Err(error) => {
                    undone.problems.push(Problem {
                        name: to.clone(),
                        reason: error.to_string(),
                    });
                    true
                }
            }
        });
        if renames.is_empty() {
            batches.remove(index);
        }
        save(&log, &batches)?;
        Ok(undone)
    }
}

fn load(log: &Path) -> io::Result<Vec<Batch>> {
    match fs::read(log) {
        Ok(contents) => Ok(serde_json::from_slice(&contents)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

fn save(log: &Path, batches: &[Batch]) -> io::Result<()> {
    if let Some(folder) = log.parent() {
        fs::create_dir_all(folder)?;
    }
    // Written to one side first, so a crash can't leave half a log behind.
    let unfinished = log.with_extension("tmp");
    fs::write(&unfinished, serde_json::to_vec(batches)?)?;
    fs::rename(unfinished, log)
}

fn rename(folder: &Path, from: &str, to: &str) -> io::Result<()> {
    if !is_plain_file_name(from) || !is_plain_file_name(to) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Not a valid file name",
        ));
    }
    let to_path = folder.join(to);
    // `fs::rename` silently replaces the target, and the folder may have changed
    // since it was scanned.
    if exists(&to_path) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{to} already exists"),
        ));
    }
    fs::rename(folder.join(from), to_path)
}

/// Unlike [`Path::exists`], this also counts broken symlinks.
fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// Whether `name` is a bare file name, so that it can't point outside the folder.
fn is_plain_file_name(name: &str) -> bool {
    let mut components = Path::new(name).components();
    matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(only)), None) if only == name
    )
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::super::{plan, test_support::*};
    use super::*;

    fn history_in(folder: &TempDir) -> History {
        History::new(folder.path().join("data/history.json"))
    }

    fn renames(pairs: &[(&str, &str)]) -> Vec<Rename> {
        let to_rename = |&(from, to): &(&str, &str)| Rename {
            from: from.into(),
            to: to.into(),
        };
        pairs.iter().map(to_rename).collect()
    }

    #[test]
    fn undo_restores_every_name_after_a_restart() {
        let data = tempfile::tempdir().unwrap();
        let folder = folder_with(&[
            (PHOTO, "IMG_0001.HEIC"),
            (VIDEO, "IMG_0001.MOV"),
            (PHOTO, "IMG_0002.HEIC"),
            (PHOTO, "IMG_0002.AAE"),
        ]);
        let before = names_in(&folder);
        let shots = plan(folder.path(), None).unwrap().shots;
        let renames = shots.into_iter().flat_map(|shot| shot.files).collect();

        let applied = history_in(&data)
            .apply(folder.path().into(), renames)
            .unwrap();
        assert!(applied.problems.is_empty());
        assert_eq!(
            names_in(&folder),
            [
                "20240704_183012.HEIC",
                "20240704_183012.MOV",
                "20240704_183012_1.AAE",
                "20240704_183012_1.HEIC"
            ]
        );
        let again = plan(folder.path(), None).unwrap();
        assert!(again.shots.is_empty(), "running it twice changes nothing");
        assert_eq!(again.already_named, 3);

        let reopened = history_in(&data);
        let undone = reopened.undo(applied.batch.unwrap().id).unwrap();
        assert_eq!(undone.restored, 4);
        assert!(undone.problems.is_empty());
        assert_eq!(names_in(&folder), before);
        assert!(reopened.batches().unwrap().is_empty());
    }

    #[test]
    fn existing_files_are_never_replaced() {
        let data = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.jpg"), b"a").unwrap();
        fs::write(folder.path().join("b.jpg"), b"b").unwrap();
        let history = history_in(&data);
        let applied = history
            .apply(folder.path().into(), renames(&[("a.jpg", "b.jpg")]))
            .unwrap();
        assert!(applied.batch.is_none());
        assert_eq!(applied.problems.len(), 1);
        assert_eq!(fs::read(folder.path().join("b.jpg")).unwrap(), b"b");
        assert!(folder.path().join("a.jpg").exists());
        assert!(history.batches().unwrap().is_empty());
    }

    #[test]
    fn undo_copes_with_a_rename_that_was_cut_short() {
        let data = tempfile::tempdir().unwrap();
        let folder = folder_with(&[(PHOTO, "new_a.jpg"), (PHOTO, "b.jpg")]);
        let history = history_in(&data);
        // The log lists both files, but the app closed before renaming the second.
        let batch = Batch {
            id: 7,
            folder: folder.path().into(),
            renamed_at: Utc::now(),
            renames: renames(&[("a.jpg", "new_a.jpg"), ("b.jpg", "new_b.jpg")]),
        };
        save(&history.log.lock().unwrap(), &[batch]).unwrap();
        let undone = history.undo(7).unwrap();
        assert_eq!(undone.restored, 1);
        assert!(undone.problems.is_empty());
        assert_eq!(names_in(&folder), ["a.jpg", "b.jpg"]);
    }

    #[test]
    fn undo_can_be_retried_for_files_that_were_blocked() {
        let data = tempfile::tempdir().unwrap();
        let folder = folder_with(&[(PHOTO, "a.jpg"), (PHOTO, "b.jpg"), (PHOTO, "c.jpg")]);
        let history = history_in(&data);
        let pairs = [("a.jpg", "1.jpg"), ("b.jpg", "2.jpg"), ("c.jpg", "3.jpg")];
        let id = history
            .apply(folder.path().into(), renames(&pairs))
            .unwrap()
            .batch
            .unwrap()
            .id;
        fs::write(folder.path().join("a.jpg"), b"new file").unwrap();
        fs::remove_file(folder.path().join("2.jpg")).unwrap();

        let undone = history.undo(id).unwrap();
        assert_eq!(undone.restored, 1);
        assert_eq!(undone.problems.len(), 2);
        assert_eq!(fs::read(folder.path().join("a.jpg")).unwrap(), b"new file");

        fs::remove_file(folder.path().join("a.jpg")).unwrap();
        assert_eq!(history.undo(id).unwrap().restored, 1);
        assert_eq!(names_in(&folder), ["a.jpg", "c.jpg"]);
        assert!(history.undo(id).is_err());
    }

    #[test]
    fn a_missing_folder_keeps_its_undo() {
        let data = tempfile::tempdir().unwrap();
        let folder = folder_with(&[(PHOTO, "a.jpg")]);
        let history = history_in(&data);
        history
            .apply(folder.path().into(), renames(&[("a.jpg", "b.jpg")]))
            .unwrap();
        folder.close().unwrap();
        assert!(history.undo(1).is_err());
        assert_eq!(history.batches().unwrap().len(), 1);
    }

    #[test]
    fn nothing_is_renamed_when_the_log_cannot_be_saved() {
        let folder = folder_with(&[(PHOTO, "a.jpg")]);
        // A file where the log's folder should be.
        let history = History::new(folder.path().join("a.jpg/history.json"));
        let result = history.apply(folder.path().into(), renames(&[("a.jpg", "b.jpg")]));
        assert!(result.is_err());
        assert_eq!(names_in(&folder), ["a.jpg"]);
    }

    #[test]
    fn only_recent_renames_are_kept() {
        let data = tempfile::tempdir().unwrap();
        let folder = folder_with(&[(PHOTO, "0.jpg")]);
        let history = history_in(&data);
        for i in 0..HISTORY_LIMIT + 2 {
            let (from, to) = (format!("{i}.jpg"), format!("{}.jpg", i + 1));
            history
                .apply(folder.path().into(), renames(&[(&from, &to)]))
                .unwrap();
        }
        let batches = history.batches().unwrap();
        assert_eq!(batches.len(), HISTORY_LIMIT);
        assert_eq!(batches[0].id, 3);
    }

    #[test]
    fn names_cannot_escape_the_folder() {
        for name in ["", ".", "..", "../a.jpg", "sub/a.jpg", "a.jpg/", "/a.jpg"] {
            assert!(!is_plain_file_name(name), "{name:?}");
        }
        assert!(is_plain_file_name("a.jpg"));
    }
}
