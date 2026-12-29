//! Works out new names for the photos and videos in a folder.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::Path,
};

use chrono::TimeDelta;
use chrono_tz::Tz;
use serde::Serialize;

use super::{
    Problem, Rename,
    dates::{DateReader, DateSource, TIMESTAMP_FORMAT, TIMESTAMP_LEN, TakenAt, parse_timestamp},
};

const PHOTO_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "heic", "heif", "avif", "jxl",
    "dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2",
];
const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mov", "m4v", "avi", "mkv", "webm", "3gp", "3g2", "mpg", "mpeg", "mts", "m2ts", "wmv",
];
/// Files that hold the edits made to a photo, matched to it by name.
const SIDECAR_EXTENSIONS: &[&str] = &["xmp", "aae"];

/// The two halves of a Live Photo can be recorded a moment apart.
const SAME_SHOT: TimeDelta = TimeDelta::seconds(5);

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub shots: Vec<Shot>,
    /// How many photos and videos already have the right kind of name.
    pub already_named: usize,
    /// Photos and videos that couldn't be read, so they are left alone.
    pub unreadable: Vec<Problem>,
    /// How many videos depend on the time zone.
    pub utc_videos: usize,
}

/// Files that belong together and are renamed together: a Live Photo's photo and
/// video, a RAW and its JPEG, and any sidecar files.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shot {
    pub files: Vec<Rename>,
    pub date_source: DateSource,
}

struct MediaFile {
    stem: String,
    extension: String,
    is_video: bool,
    taken: TakenAt,
}

/// Works out new names for the photos and videos directly inside `folder`.
///
/// Subfolders, hidden files and symlinks are left out. So are files that are
/// already named correctly, which makes it safe to run on the same folder again.
pub fn plan(folder: &Path, time_zone: Option<Tz>) -> io::Result<Plan> {
    let mut plan = Plan::default();
    let mut dates = DateReader::new(time_zone);
    // Sorted, because shots from the same second are numbered in name order.
    let mut media: BTreeMap<String, Vec<MediaFile>> = BTreeMap::new();
    let mut sidecars = Vec::new();
    let mut taken_stems = HashSet::new();

    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        // Names that aren't valid Unicode can't make the round trip to the UI.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        // Everything before the first dot, so that `a.jpg` and `a.jpg.xmp` both
        // reserve `a`. Lowercase because macOS and Windows ignore case.
        let reserved = name.split('.').next().unwrap_or_default();
        taken_stems.insert(reserved.to_lowercase());

        let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
        if !is_file || name.starts_with('.') {
            continue;
        }
        let Some((stem, extension)) = name.rsplit_once('.') else {
            continue;
        };
        let is_video = has_extension(VIDEO_EXTENSIONS, extension);
        if is_video || has_extension(PHOTO_EXTENSIONS, extension) {
            if is_already_named(stem) {
                plan.already_named += 1;
                continue;
            }
            match dates.read(&entry.path(), stem) {
                Ok(taken) => media.entry(stem.into()).or_default().push(MediaFile {
                    stem: stem.into(),
                    extension: extension.into(),
                    is_video,
                    taken,
                }),
                Err(error) => plan.unreadable.push(Problem {
                    reason: error.to_string(),
                    name,
                }),
            }
        } else if has_extension(SIDECAR_EXTENSIONS, extension) {
            sidecars.push((stem.to_owned(), extension.to_owned()));
        }
    }

    // What each old name, with and without its extension, turns into, and the
    // shot it belongs to.
    let mut renamed: HashMap<String, (String, usize)> = HashMap::new();

    for files in media.into_values().flat_map(split_into_shots) {
        plan.utc_videos += files.iter().filter(|file| file.taken.from_utc).count();
        let first = &files[0].taken;
        let date_source = first.source;
        let new_stem = unused_stem(
            &first.date.format(TIMESTAMP_FORMAT).to_string(),
            &mut taken_stems,
        );
        let shot = plan.shots.len();

        let files = files
            .into_iter()
            .map(
                |MediaFile {
                     stem, extension, ..
                 }| {
                    let from = format!("{stem}.{extension}");
                    let to = format!("{new_stem}.{extension}");
                    renamed.insert(from.clone(), (to.clone(), shot));
                    renamed
                        .entry(stem)
                        .or_insert_with(|| (new_stem.clone(), shot));
                    Rename { from, to }
                },
            )
            .collect();
        plan.shots.push(Shot { files, date_source });
    }

    sidecars.sort();
    for (stem, extension) in sidecars {
        // Either `DSC_0001.xmp` or `DSC_0001.NEF.xmp`, depending on the app.
        if let Some((new_stem, shot)) = renamed.get(&stem) {
            plan.shots[*shot].files.push(Rename {
                from: format!("{stem}.{extension}"),
                to: format!("{new_stem}.{extension}"),
            });
        }
    }
    plan.unreadable.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(plan)
}

/// Groups files that share a name into shots, best date first.
fn split_into_shots(mut files: Vec<MediaFile>) -> Vec<Vec<MediaFile>> {
    // Photos first, so a Live Photo is named after its photo.
    files.sort_by(|a, b| {
        let key = |file: &MediaFile| (file.taken.source, file.is_video);
        key(a)
            .cmp(&key(b))
            .then_with(|| a.extension.cmp(&b.extension))
    });
    let mut shots: Vec<Vec<MediaFile>> = Vec::new();
    for file in files {
        match shots.iter_mut().find(|shot| belongs_to(shot, &file)) {
            Some(shot) => shot.push(file),
            None => shots.push(vec![file]),
        }
    }
    shots
}

fn belongs_to(shot: &[MediaFile], file: &MediaFile) -> bool {
    // Without a recorded date, the shared name is the best clue there is.
    let same_time = file.taken.source != DateSource::Metadata
        || (file.taken.date - shot[0].taken.date).abs() <= SAME_SHOT;
    let name_is_free = shot
        .iter()
        .all(|other| !other.extension.eq_ignore_ascii_case(&file.extension));
    same_time && name_is_free
}

/// Adds `_1`, `_2` and so on until the name is free, then reserves it.
fn unused_stem(stem: &str, taken: &mut HashSet<String>) -> String {
    let mut candidate = stem.to_owned();
    let mut number = 1;
    while !taken.insert(candidate.clone()) {
        candidate = format!("{stem}_{number}");
        number += 1;
    }
    candidate
}

fn has_extension(extensions: &[&str], extension: &str) -> bool {
    extensions.contains(&extension.to_ascii_lowercase().as_str())
}

/// Matches `YYYYMMDD_HHMMSS`, with an optional `_1` style number at the end.
fn is_already_named(stem: &str) -> bool {
    let Some((timestamp, rest)) = stem.split_at_checked(TIMESTAMP_LEN) else {
        return false;
    };
    let is_numbered = || {
        rest.strip_prefix('_')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    parse_timestamp(timestamp).is_some() && (rest.is_empty() || is_numbered())
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::super::test_support::*;
    use super::*;

    /// The planned renames as `"old > new"`, one list per shot.
    fn planned(folder: &TempDir) -> Vec<Vec<String>> {
        plan(folder.path(), None)
            .unwrap()
            .shots
            .into_iter()
            .map(|shot| {
                let files = shot.files.into_iter();
                files.map(|r| format!("{} > {}", r.from, r.to)).collect()
            })
            .collect()
    }

    #[test]
    fn live_photos_stay_paired_when_a_neighbour_has_no_video() {
        let folder = folder_with(&[
            (PHOTO, "IMG_0001.HEIC"),
            (VIDEO, "IMG_0001.MOV"),
            (PHOTO, "IMG_0002.HEIC"),
            (PHOTO, "IMG_0003.HEIC"),
            (VIDEO, "IMG_0003.MOV"),
        ]);
        assert_eq!(
            planned(&folder),
            [
                vec![
                    "IMG_0001.HEIC > 20240704_183012.HEIC",
                    "IMG_0001.MOV > 20240704_183012.MOV"
                ],
                vec!["IMG_0002.HEIC > 20240704_183012_1.HEIC"],
                vec![
                    "IMG_0003.HEIC > 20240704_183012_2.HEIC",
                    "IMG_0003.MOV > 20240704_183012_2.MOV"
                ],
            ]
        );
    }

    #[test]
    fn unrelated_files_from_the_same_second_get_different_names() {
        let folder = folder_with(&[(PHOTO, "a.jpg"), (VIDEO, "b.mov"), (PHOTO, "c.JPG")]);
        assert_eq!(
            planned(&folder),
            [
                ["a.jpg > 20240704_183012.jpg"],
                ["b.mov > 20240704_183012_1.mov"],
                ["c.JPG > 20240704_183012_2.JPG"],
            ]
        );
    }

    #[test]
    fn same_name_but_different_time_is_not_a_pair() {
        // The photo is from 2024-07-04 and the video from the next day in UTC.
        let folder = folder_with(&[(PHOTO, "0001.jpg"), (VIDEO_UTC, "0001.mp4")]);
        let plan = plan(folder.path(), Some(Tz::UTC)).unwrap();
        assert_eq!(plan.shots.len(), 2);
        assert_eq!(plan.shots[1].files[0].to, "20240705_013012.mp4");
        assert_eq!(plan.utc_videos, 1);
    }

    #[test]
    fn files_without_a_date_follow_their_dated_partner() {
        let folder = folder_with(&[(PHOTO, "DSC_1.NEF"), (PHOTO_NO_DATE, "DSC_1.jpg")]);
        let plan = plan(folder.path(), None).unwrap();
        assert_eq!(plan.shots.len(), 1);
        assert_eq!(plan.shots[0].date_source, DateSource::Metadata);
        assert_eq!(plan.shots[0].files[1].to, "20240704_183012.jpg");
    }

    #[test]
    fn sidecars_follow_their_photo() {
        let folder = folder_with(&[
            (PHOTO, "DSC_1.NEF"),
            (PHOTO, "DSC_2.JPG"),
            (PHOTO, "DSC_2.NEF"),
            (PHOTO, "DSC_1.xmp"),
            (PHOTO, "DSC_2.JPG.xmp"),
            (PHOTO, "DSC_2.NEF.xmp"),
            (PHOTO, "orphan.aae"),
        ]);
        assert_eq!(
            planned(&folder),
            [
                vec![
                    "DSC_1.NEF > 20240704_183012.NEF",
                    "DSC_1.xmp > 20240704_183012.xmp"
                ],
                vec![
                    "DSC_2.JPG > 20240704_183012_1.JPG",
                    "DSC_2.NEF > 20240704_183012_1.NEF",
                    "DSC_2.JPG.xmp > 20240704_183012_1.JPG.xmp",
                    "DSC_2.NEF.xmp > 20240704_183012_1.NEF.xmp",
                ],
            ]
        );
    }

    #[test]
    fn existing_names_are_never_reused() {
        let folder = folder_with(&[
            (PHOTO, "20240704_183012.jpg"),
            (PHOTO, "20240704_183012_1.NEF.xmp"),
            (VIDEO, "new.mov"),
        ]);
        // A different extension still counts, or the two would look like a pair.
        assert_eq!(planned(&folder), [["new.mov > 20240704_183012_2.mov"]]);
    }

    #[test]
    fn older_prefixed_names_lose_the_prefix() {
        let folder = folder_with(&[
            (PHOTO_NO_DATE, "IMG_20240704_183012.jpg"),
            (PHOTO_NO_DATE, "IMG_20240704_183012_1.jpg"),
        ]);
        assert_eq!(
            planned(&folder),
            [
                ["IMG_20240704_183012.jpg > 20240704_183012.jpg"],
                ["IMG_20240704_183012_1.jpg > 20240704_183012_1.jpg"],
            ]
        );
    }

    #[test]
    fn other_files_hidden_files_and_subfolders_are_ignored() {
        let folder = folder_with(&[
            (PHOTO, "notes.txt"),
            (PHOTO, "._DSC_0412.jpg"),
            (PHOTO, "no_extension"),
        ]);
        fs::create_dir(folder.path().join("trip.jpg")).unwrap();
        assert!(planned(&folder).is_empty());
    }

    #[test]
    fn recognises_only_correct_names_as_already_done() {
        for stem in ["20240704_183012", "20240704_183012_12"] {
            assert!(is_already_named(stem), "{stem}");
        }
        for stem in [
            "IMG_20240704_183012",
            "20241304_183012",
            "20240704_183012_",
            "20240704_183012123",
            "20240704",
            "日本語の写真です",
        ] {
            assert!(!is_already_named(stem), "{stem}");
        }
    }
}
