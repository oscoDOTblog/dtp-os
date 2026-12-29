//! Renames the photos and videos in a folder to `YYYYMMDD_HHMMSS`.
//!
//! [`plan`] works out the new names without touching anything, so the user can
//! check them first. [`History`] then carries out the renames they confirmed and
//! remembers them, so they can be undone later.

mod dates;
mod history;
mod plan;

use serde::{Deserialize, Serialize};

pub use history::{Applied, Batch, History, Undone};
pub use plan::{Plan, plan};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rename {
    pub from: String,
    pub to: String,
}

/// A file that was left as it is, and why.
#[derive(Debug, Serialize)]
pub struct Problem {
    pub name: String,
    pub reason: String,
}

#[cfg(test)]
mod test_support {
    use std::{fs, path::Path};

    use tempfile::TempDir;

    pub const PHOTO: &str = "photo_with_exif.jpg";
    pub const PHOTO_NO_DATE: &str = "photo_without_exif.jpg";
    /// Taken in the same second as [`PHOTO`], like the video half of a Live Photo.
    pub const VIDEO: &str = "video_with_offset.mov";
    pub const VIDEO_UTC: &str = "video_utc.mp4";
    pub const VIDEO_NO_DATE: &str = "video_without_date.mp4";

    /// Makes a folder of `(fixture, name)` copies.
    pub fn folder_with(files: &[(&str, &str)]) -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        for (fixture, name) in files {
            fs::copy(fixtures.join(fixture), folder.path().join(name)).unwrap();
        }
        folder
    }

    pub fn names_in(folder: &TempDir) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}
