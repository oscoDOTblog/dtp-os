//! Renames the photos and videos in a folder to `IMG_YYYYMMDD_HHMMSS` and
//! `VID_YYYYMMDD_HHMMSS`.
//!
//! This happens in two steps so the user can check the result first: [`plan`]
//! works out the new names without touching anything, and [`apply`] carries out
//! the renames the user confirmed.

use std::{
    collections::HashSet,
    fs, io,
    path::{Component, Path},
};

use chrono::{DateTime, Datelike, FixedOffset, Local, NaiveDateTime};
use nom_exif::{EntryValue, Exif, ExifTag, MediaKind, MediaParser, MediaSource, TrackInfoTag};
use serde::{Deserialize, Serialize};

const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "heic", "heif", "avif", "jxl",
    "dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2",
];
const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mov", "m4v", "avi", "mkv", "webm", "3gp", "3g2", "mpg", "mpeg", "mts", "m2ts", "wmv",
];

const TIMESTAMP_FORMAT: &str = "%Y%m%d_%H%M%S";
const TIMESTAMP_LEN: usize = "YYYYMMDD_HHMMSS".len();

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Image,
    Video,
}

impl Kind {
    fn of(extension: &str) -> Option<Self> {
        let extension = extension.to_ascii_lowercase();
        if IMAGE_EXTENSIONS.contains(&extension.as_str()) {
            Some(Self::Image)
        } else if VIDEO_EXTENSIONS.contains(&extension.as_str()) {
            Some(Self::Video)
        } else {
            None
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::Image => "IMG_",
            Self::Video => "VID_",
        }
    }
}

/// Where a file's date came from, most trustworthy first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DateSource {
    /// Recorded in the file by the camera.
    Metadata,
    /// Written in the original file name, as in `Screenshot_20240704-183012.png`.
    FileName,
    /// The file system's modified time, which copying or editing can change.
    Modified,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedRename {
    pub from: String,
    pub to: String,
    pub kind: Kind,
    pub date_source: DateSource,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub renames: Vec<PlannedRename>,
    /// How many photos and videos already have the right kind of name.
    pub already_named: usize,
}

#[derive(Debug, Deserialize)]
pub struct Rename {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Serialize)]
pub struct Failure {
    pub from: String,
    pub reason: String,
}

/// Works out new names for the photos and videos directly inside `folder`.
///
/// Subfolders, hidden files and symlinks are left out. So are files that are
/// already named correctly, which makes it safe to run on the same folder again.
pub fn plan(folder: &Path) -> io::Result<Plan> {
    let mut names = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        // Names that aren't valid Unicode can't make the round trip to the UI.
        if let Ok(name) = entry.file_name().into_string() {
            names.push((name, entry.file_type()?.is_file()));
        }
    }
    // Files sharing a timestamp are numbered in name order, as cameras count up.
    names.sort();

    // Compared in lowercase because macOS and Windows ignore case in names.
    let mut taken: HashSet<String> = names.iter().map(|(name, _)| name.to_lowercase()).collect();
    let mut parser = MediaParser::new();
    let mut plan = Plan::default();

    for (name, is_file) in names {
        if !is_file || name.starts_with('.') {
            continue;
        }
        let Some((stem, extension)) = name.rsplit_once('.') else {
            continue;
        };
        let Some(kind) = Kind::of(extension) else {
            continue;
        };
        if is_already_named(stem, kind) {
            plan.already_named += 1;
            continue;
        }

        let path = folder.join(&name);
        let (date, date_source) = match date_from_metadata(&mut parser, &path) {
            Some(date) => (date, DateSource::Metadata),
            None => match date_from_name(stem) {
                Some(date) => (date, DateSource::FileName),
                None => (date_modified(&path)?, DateSource::Modified),
            },
        };

        let new_stem = format!("{}{}", kind.prefix(), date.format(TIMESTAMP_FORMAT));
        let mut to = format!("{new_stem}.{extension}");
        let mut number = 1;
        while !taken.insert(to.to_lowercase()) {
            to = format!("{new_stem}_{number}.{extension}");
            number += 1;
        }

        plan.renames.push(PlannedRename {
            from: name,
            to,
            kind,
            date_source,
        });
    }
    Ok(plan)
}

/// Renames files inside `folder` and returns the ones that couldn't be renamed.
/// Never replaces an existing file.
pub fn apply(folder: &Path, renames: Vec<Rename>) -> Vec<Failure> {
    renames
        .into_iter()
        .filter_map(|Rename { from, to }| {
            let reason = rename_one(folder, &from, &to).err()?.to_string();
            Some(Failure { from, reason })
        })
        .collect()
}

fn rename_one(folder: &Path, from: &str, to: &str) -> io::Result<()> {
    if !is_plain_file_name(from) || !is_plain_file_name(to) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Not a valid file name",
        ));
    }
    let to_path = folder.join(to);
    // `fs::rename` silently replaces the target, and the folder may have changed
    // since it was scanned.
    if to_path.symlink_metadata().is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{to} already exists"),
        ));
    }
    fs::rename(folder.join(from), to_path)
}

/// Whether `name` is a bare file name, so that it can't point outside the folder.
fn is_plain_file_name(name: &str) -> bool {
    let mut components = Path::new(name).components();
    matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(only)), None) if only == name
    )
}

/// Matches `IMG_YYYYMMDD_HHMMSS`, with an optional `_1` style number at the end.
fn is_already_named(stem: &str, kind: Kind) -> bool {
    let Some((timestamp, rest)) = stem
        .strip_prefix(kind.prefix())
        .and_then(|s| s.split_at_checked(TIMESTAMP_LEN))
    else {
        return false;
    };
    let is_numbered = || {
        rest.strip_prefix('_')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    parse_timestamp(timestamp).is_some() && (rest.is_empty() || is_numbered())
}

fn date_from_metadata(parser: &mut MediaParser, path: &Path) -> Option<NaiveDateTime> {
    let source = MediaSource::open(path).ok()?;
    let date = match source.kind() {
        MediaKind::Image => {
            let exif: Exif = parser.parse_exif(source).ok()?.into();
            [ExifTag::DateTimeOriginal, ExifTag::CreateDate]
                .into_iter()
                .find_map(|tag| match exif.get(tag)? {
                    // Cameras record the time on the clock where the photo was taken.
                    EntryValue::DateTime(date) => Some(date.naive_local()),
                    EntryValue::NaiveDateTime(date) => Some(*date),
                    _ => None,
                })?
        }
        MediaKind::Track => {
            let info = parser.parse_track(source).ok()?;
            match info.get(TrackInfoTag::CreateDate)? {
                EntryValue::DateTime(date) => video_wall_clock(*date),
                EntryValue::NaiveDateTime(date) => *date,
                _ => return None,
            }
        }
    };
    is_plausible(&date).then_some(date)
}

/// iPhones record the local time and its offset, but most video files only hold
/// a UTC time. Those are converted to this computer's time zone.
fn video_wall_clock(date: DateTime<FixedOffset>) -> NaiveDateTime {
    if date.offset().local_minus_utc() == 0 {
        date.with_timezone(&Local).naive_local()
    } else {
        date.naive_local()
    }
}

/// Finds a date and time such as `20240704_183012` or `20240704-183012`.
fn date_from_name(stem: &str) -> Option<NaiveDateTime> {
    let bytes = stem.as_bytes();
    (0..bytes.len()).find_map(|start| {
        let follows_digit = start > 0 && bytes[start - 1].is_ascii_digit();
        if follows_digit {
            return None;
        }
        let candidate = stem.get(start..start + TIMESTAMP_LEN)?;
        parse_timestamp(&candidate.replace('-', "_"))
    })
}

fn parse_timestamp(text: &str) -> Option<NaiveDateTime> {
    let is_timestamp = text.len() == TIMESTAMP_LEN
        && text.bytes().enumerate().all(|(i, b)| match i {
            8 => b == b'_',
            _ => b.is_ascii_digit(),
        });
    if !is_timestamp {
        return None;
    }
    NaiveDateTime::parse_from_str(text, TIMESTAMP_FORMAT)
        .ok()
        .filter(is_plausible)
}

/// Rejects the placeholder dates (1904, 1970) written when no date is known.
fn is_plausible(date: &NaiveDateTime) -> bool {
    (1971..=2100).contains(&date.year())
}

fn date_modified(path: &Path) -> io::Result<NaiveDateTime> {
    let modified = fs::metadata(path)?.modified()?;
    Ok(DateTime::<Local>::from(modified).naive_local())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};
    use tempfile::TempDir;

    fn folder_with(files: &[(&str, &str)]) -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (fixture, name) in files {
            let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(fixture);
            fs::copy(fixture, folder.path().join(name)).unwrap();
        }
        folder
    }

    fn planned(folder: &TempDir) -> Vec<(String, String, DateSource)> {
        plan(folder.path())
            .unwrap()
            .renames
            .into_iter()
            .map(|r| (r.from, r.to, r.date_source))
            .collect()
    }

    fn row(from: &str, to: &str, source: DateSource) -> (String, String, DateSource) {
        (from.into(), to.into(), source)
    }

    fn apply_plan(folder: &TempDir) -> Vec<Failure> {
        let renames = plan(folder.path())
            .unwrap()
            .renames
            .into_iter()
            .map(|r| Rename {
                from: r.from,
                to: r.to,
            })
            .collect();
        apply(folder.path(), renames)
    }

    fn names_in(folder: &TempDir) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn photos_use_the_date_taken() {
        let folder = folder_with(&[("photo_with_exif.jpg", "DSC_0412.JPG")]);
        assert_eq!(
            planned(&folder),
            [row(
                "DSC_0412.JPG",
                "IMG_20240704_183012.JPG",
                DateSource::Metadata
            )]
        );
    }

    #[test]
    fn videos_keep_the_recorded_offset_when_there_is_one() {
        let folder = folder_with(&[("video_with_offset.mov", "IMG_0001.MOV")]);
        assert_eq!(
            planned(&folder),
            [row(
                "IMG_0001.MOV",
                "VID_20240704_183012.MOV",
                DateSource::Metadata
            )]
        );
    }

    #[test]
    fn utc_videos_are_converted_to_local_time() {
        let folder = folder_with(&[("video_utc.mp4", "clip.mp4")]);
        let local = DateTime::parse_from_rfc3339("2024-07-05T01:30:12Z")
            .unwrap()
            .with_timezone(&Local);
        let expected = format!("VID_{}.mp4", local.format(TIMESTAMP_FORMAT));
        assert_eq!(
            planned(&folder),
            [row("clip.mp4", &expected, DateSource::Metadata)]
        );
    }

    #[test]
    fn falls_back_to_the_file_name_then_the_modified_date() {
        let folder = folder_with(&[
            ("photo_without_exif.jpg", "Screenshot_20240704-183012.jpg"),
            ("video_without_date.mp4", "clip.mp4"),
        ]);
        let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        fs::File::options()
            .write(true)
            .open(folder.path().join("clip.mp4"))
            .unwrap()
            .set_modified(modified)
            .unwrap();
        let expected = format!(
            "VID_{}.mp4",
            DateTime::<Local>::from(modified).format(TIMESTAMP_FORMAT)
        );
        assert_eq!(
            planned(&folder),
            [
                row(
                    "Screenshot_20240704-183012.jpg",
                    "IMG_20240704_183012.jpg",
                    DateSource::FileName
                ),
                row("clip.mp4", &expected, DateSource::Modified),
            ]
        );
    }

    #[test]
    fn files_from_the_same_second_are_numbered() {
        let folder = folder_with(&[
            ("photo_with_exif.jpg", "a.jpg"),
            // Differs only by case, so it would collide on macOS and Windows.
            ("photo_with_exif.jpg", "b.JPG"),
            ("photo_with_exif.jpg", "c.jpg"),
        ]);
        assert!(apply_plan(&folder).is_empty());
        assert_eq!(
            names_in(&folder),
            [
                "IMG_20240704_183012.jpg",
                "IMG_20240704_183012_1.JPG",
                "IMG_20240704_183012_2.jpg"
            ]
        );
    }

    #[test]
    fn running_again_changes_nothing() {
        let folder = folder_with(&[
            ("photo_with_exif.jpg", "a.jpg"),
            ("photo_with_exif.jpg", "b.jpg"),
            ("video_with_offset.mov", "c.mov"),
        ]);
        assert!(apply_plan(&folder).is_empty());
        let second = plan(folder.path()).unwrap();
        assert!(second.renames.is_empty());
        assert_eq!(second.already_named, 3);
    }

    #[test]
    fn new_files_do_not_displace_renamed_ones() {
        let folder = folder_with(&[
            ("photo_without_exif.jpg", "IMG_20240704_183012.jpg"),
            ("photo_with_exif.jpg", "new.jpg"),
        ]);
        assert_eq!(
            planned(&folder),
            [row(
                "new.jpg",
                "IMG_20240704_183012_1.jpg",
                DateSource::Metadata
            )]
        );
    }

    #[test]
    fn other_files_hidden_files_and_subfolders_are_ignored() {
        let folder = folder_with(&[
            ("photo_with_exif.jpg", "notes.txt"),
            ("photo_with_exif.jpg", "._DSC_0412.jpg"),
            ("photo_with_exif.jpg", "no_extension"),
        ]);
        fs::create_dir(folder.path().join("trip.jpg")).unwrap();
        assert!(planned(&folder).is_empty());
    }

    #[test]
    fn unreadable_media_still_gets_a_name() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("empty.jpg"), b"").unwrap();
        fs::write(folder.path().join("broken.mp4"), b"not really a video").unwrap();
        let sources: Vec<_> = planned(&folder).into_iter().map(|r| r.2).collect();
        assert_eq!(sources, [DateSource::Modified, DateSource::Modified]);
    }

    #[test]
    fn existing_files_are_never_replaced() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.jpg"), b"a").unwrap();
        fs::write(folder.path().join("b.jpg"), b"b").unwrap();
        let failures = apply(
            folder.path(),
            vec![Rename {
                from: "a.jpg".into(),
                to: "b.jpg".into(),
            }],
        );
        assert_eq!(failures.len(), 1);
        assert_eq!(fs::read(folder.path().join("b.jpg")).unwrap(), b"b");
        assert!(folder.path().join("a.jpg").exists());
    }

    #[test]
    fn names_cannot_escape_the_folder() {
        for name in ["", ".", "..", "../a.jpg", "sub/a.jpg", "a.jpg/", "/a.jpg"] {
            assert!(!is_plain_file_name(name), "{name:?}");
        }
        assert!(is_plain_file_name("a.jpg"));
    }

    #[test]
    fn recognises_only_correct_names_as_already_done() {
        assert!(is_already_named("IMG_20240704_183012", Kind::Image));
        assert!(is_already_named("IMG_20240704_183012_12", Kind::Image));
        assert!(!is_already_named("IMG_20240704_183012", Kind::Video));
        assert!(!is_already_named("IMG_20241304_183012", Kind::Image));
        assert!(!is_already_named("IMG_20240704_183012_", Kind::Image));
        assert!(!is_already_named("IMG_20240704_183012123", Kind::Image));
        assert!(!is_already_named("IMG_0412", Kind::Image));
        assert!(!is_already_named("IMG_日本語の写真です", Kind::Image));
    }
}
