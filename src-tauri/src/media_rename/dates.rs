//! Finds out when a photo or video was taken.

use std::{fs::File, io, path::Path};

use chrono::{DateTime, Datelike, Local, NaiveDateTime, Utc};
use chrono_tz::Tz;
use nom_exif::{EntryValue, Exif, ExifTag, MediaKind, MediaParser, MediaSource, TrackInfoTag};
use serde::Serialize;

pub const TIMESTAMP_FORMAT: &str = "%Y%m%d_%H%M%S";
pub const TIMESTAMP_LEN: usize = "YYYYMMDD_HHMMSS".len();

/// Where a file's date came from, most trustworthy first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DateSource {
    /// Recorded in the file by the camera.
    Metadata,
    /// Written in the original file name, as in `Screenshot_20240704-183012.png`.
    FileName,
    /// The file system's modified time, which copying or editing can change.
    Modified,
}

#[derive(Debug)]
pub struct TakenAt {
    /// The time on the clock where it was taken.
    pub date: NaiveDateTime,
    pub source: DateSource,
    /// Whether the file only held a UTC time, so `date` depends on the time zone
    /// it was converted to.
    pub from_utc: bool,
}

enum Recorded {
    WallClock(NaiveDateTime),
    Utc(DateTime<Utc>),
}

pub struct DateReader {
    parser: MediaParser,
    time_zone: Option<Tz>,
}

impl DateReader {
    /// UTC times are converted to `time_zone`, or to this computer's when `None`.
    pub fn new(time_zone: Option<Tz>) -> Self {
        Self {
            parser: MediaParser::new(),
            time_zone,
        }
    }

    /// Fails only if the file can't be opened. A damaged file still has a name
    /// and a modified date to go by.
    pub fn read(&mut self, path: &Path, stem: &str) -> io::Result<TakenAt> {
        let file = File::open(path)?;
        let modified = file.metadata()?.modified()?;

        let recorded = self.recorded_date(file).map(|recorded| match recorded {
            Recorded::WallClock(date) => (date, false),
            Recorded::Utc(date) => (self.to_wall_clock(date), true),
        });
        if let Some((date, from_utc)) = recorded.filter(|(date, _)| is_plausible(date)) {
            return Ok(TakenAt {
                date,
                source: DateSource::Metadata,
                from_utc,
            });
        }

        let (date, source) = match date_in_name(stem) {
            Some(date) => (date, DateSource::FileName),
            None => (
                DateTime::<Local>::from(modified).naive_local(),
                DateSource::Modified,
            ),
        };
        Ok(TakenAt {
            date,
            source,
            from_utc: false,
        })
    }

    fn recorded_date(&mut self, file: File) -> Option<Recorded> {
        let source = MediaSource::seekable(file).ok()?;
        match source.kind() {
            MediaKind::Image => {
                let exif: Exif = self.parser.parse_exif(source).ok()?.into();
                [ExifTag::DateTimeOriginal, ExifTag::CreateDate]
                    .into_iter()
                    .find_map(|tag| match exif.get(tag)? {
                        EntryValue::DateTime(date) => Some(Recorded::WallClock(date.naive_local())),
                        EntryValue::NaiveDateTime(date) => Some(Recorded::WallClock(*date)),
                        _ => None,
                    })
            }
            MediaKind::Track => {
                let info = self.parser.parse_track(source).ok()?;
                match info.get(TrackInfoTag::CreateDate)? {
                    // iPhones record the local time and its offset. Most other
                    // video files only hold a UTC time.
                    EntryValue::DateTime(date) if date.offset().local_minus_utc() == 0 => {
                        Some(Recorded::Utc(date.to_utc()))
                    }
                    EntryValue::DateTime(date) => Some(Recorded::WallClock(date.naive_local())),
                    EntryValue::NaiveDateTime(date) => Some(Recorded::WallClock(*date)),
                    _ => None,
                }
            }
        }
    }

    fn to_wall_clock(&self, date: DateTime<Utc>) -> NaiveDateTime {
        match self.time_zone {
            Some(time_zone) => date.with_timezone(&time_zone).naive_local(),
            None => date.with_timezone(&Local).naive_local(),
        }
    }
}

/// Finds a date and time such as `20240704_183012` or `20240704-183012`.
fn date_in_name(stem: &str) -> Option<NaiveDateTime> {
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

pub fn parse_timestamp(text: &str) -> Option<NaiveDateTime> {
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

#[cfg(test)]
mod tests {
    use std::{
        fs,
        time::{Duration, SystemTime},
    };

    use super::super::test_support::*;
    use super::*;

    /// Reads the date of a copy of `fixture` named `name`.
    fn read(fixture: &str, name: &str, time_zone: Option<Tz>) -> (String, DateSource, bool) {
        let folder = folder_with(&[(fixture, name)]);
        let stem = name.rsplit_once('.').unwrap().0;
        let taken = DateReader::new(time_zone)
            .read(&folder.path().join(name), stem)
            .unwrap();
        let date = taken.date.format(TIMESTAMP_FORMAT).to_string();
        (date, taken.source, taken.from_utc)
    }

    #[test]
    fn photos_use_the_date_taken() {
        assert_eq!(
            read(PHOTO, "DSC_0412.JPG", None),
            ("20240704_183012".into(), DateSource::Metadata, false)
        );
    }

    #[test]
    fn videos_with_an_offset_ignore_the_chosen_time_zone() {
        assert_eq!(
            read(VIDEO, "IMG_0001.MOV", Some(Tz::Asia__Tokyo)),
            ("20240704_183012".into(), DateSource::Metadata, false)
        );
    }

    #[test]
    fn utc_videos_are_converted_to_the_chosen_time_zone() {
        // Recorded as 2024-07-05T01:30:12Z.
        for (time_zone, expected) in [
            (Tz::Asia__Tokyo, "20240705_103012"),
            (Tz::America__New_York, "20240704_213012"),
            (Tz::UTC, "20240705_013012"),
        ] {
            assert_eq!(
                read(VIDEO_UTC, "clip.mp4", Some(time_zone)),
                (expected.into(), DateSource::Metadata, true)
            );
        }
    }

    #[test]
    fn utc_videos_use_this_computers_time_zone_by_default() {
        let local = DateTime::parse_from_rfc3339("2024-07-05T01:30:12Z")
            .unwrap()
            .with_timezone(&Local);
        assert_eq!(
            read(VIDEO_UTC, "clip.mp4", None).0,
            local.format(TIMESTAMP_FORMAT).to_string()
        );
    }

    #[test]
    fn falls_back_to_the_date_in_the_name() {
        for name in [
            "Screenshot_20240704-183012.jpg",
            "IMG_20240704_183012~2.jpg",
            "写真 20240704_183012.jpg",
        ] {
            assert_eq!(
                read(PHOTO_NO_DATE, name, None),
                ("20240704_183012".into(), DateSource::FileName, false)
            );
        }
    }

    #[test]
    fn falls_back_to_the_modified_date_last() {
        let folder = folder_with(&[(VIDEO_NO_DATE, "clip.mp4")]);
        // Damaged files take the same path.
        fs::write(folder.path().join("broken.mp4"), b"not really a video").unwrap();
        fs::write(folder.path().join("empty.jpg"), b"").unwrap();
        let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        for name in ["clip.mp4", "broken.mp4", "empty.jpg"] {
            let path = folder.path().join(name);
            let file = File::options().write(true).open(&path).unwrap();
            file.set_modified(modified).unwrap();
            let taken = DateReader::new(None).read(&path, "clip").unwrap();
            assert_eq!(taken.source, DateSource::Modified);
            assert_eq!(
                taken.date,
                DateTime::<Local>::from(modified).naive_local(),
                "{name}"
            );
        }
    }

    #[test]
    fn files_that_cannot_be_opened_are_errors() {
        let folder = folder_with(&[]);
        let missing = folder.path().join("missing.jpg");
        assert!(DateReader::new(None).read(&missing, "missing").is_err());
    }
}
