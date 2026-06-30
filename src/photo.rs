use anyhow::{Context, Result};
use chrono::{Datelike, NaiveDateTime};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

/// The date a photo was taken, reduced to the parts we need for the tree.
#[derive(Debug, Clone, Copy)]
pub struct PhotoDate {
    pub year: i32,
    pub month: u32,
}

impl PhotoDate {
    fn from_naive(dt: NaiveDateTime) -> Self {
        PhotoDate {
            year: dt.date().year(),
            month: dt.date().month(),
        }
    }
}

/// Determine when a photo was taken.
///
/// Prefers the EXIF `DateTimeOriginal` tag, falling back to the filesystem
/// modified time when EXIF is unavailable, unreadable, or disabled.
pub fn photo_date(path: &Path, use_exif: bool) -> Result<PhotoDate> {
    if use_exif {
        if let Some(date) = exif_date(path) {
            return Ok(date);
        }
    }
    mtime_date(path)
}

fn exif_date(path: &Path) -> Option<PhotoDate> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let exif = exif::Reader::new()
        .read_from_container(&mut reader)
        .ok()?;

    // Prefer DateTimeOriginal, then DateTimeDigitized, then DateTime.
    let tags = [
        exif::Tag::DateTimeOriginal,
        exif::Tag::DateTimeDigitized,
        exif::Tag::DateTime,
    ];

    for tag in tags {
        if let Some(field) = exif.get_field(tag, exif::In::PRIMARY) {
            let value = field.display_value().to_string();
            if let Some(date) = parse_exif_datetime(&value) {
                return Some(date);
            }
        }
    }
    None
}

/// EXIF datetimes look like "2023:07:14 09:32:00".
fn parse_exif_datetime(value: &str) -> Option<PhotoDate> {
    let trimmed = value.trim();
    let dt = NaiveDateTime::parse_from_str(trimmed, "%Y:%m:%d %H:%M:%S").ok()?;
    Some(PhotoDate::from_naive(dt))
}

fn mtime_date(path: &Path) -> Result<PhotoDate> {
    let metadata = std::fs::metadata(path)
        .with_context(|| format!("reading metadata for {}", path.display()))?;
    let modified = metadata
        .modified()
        .with_context(|| format!("reading modified time for {}", path.display()))?;
    let datetime: chrono::DateTime<chrono::Local> = modified.into();
    Ok(PhotoDate {
        year: datetime.year(),
        month: datetime.month(),
    })
}

/// Copy `src` onto `dst`'s modified (and, when available, accessed) time so the
/// organized copy keeps the original photo's timestamps. `std::fs::copy` only
/// preserves contents and permissions, not the times.
pub fn copy_file_times(src: &Path, dst: &Path) -> Result<()> {
    let metadata =
        std::fs::metadata(src).with_context(|| format!("reading metadata for {}", src.display()))?;
    let modified = metadata
        .modified()
        .with_context(|| format!("reading modified time for {}", src.display()))?;

    let mut times = std::fs::FileTimes::new().set_modified(modified);
    if let Ok(accessed) = metadata.accessed() {
        times = times.set_accessed(accessed);
    }

    let file = File::options()
        .write(true)
        .open(dst)
        .with_context(|| format!("opening {} to set times", dst.display()))?;
    file.set_times(times)
        .with_context(|| format!("setting times on {}", dst.display()))?;
    Ok(())
}

/// Hash a file's contents so we can detect true (byte-for-byte) duplicates.
pub fn hash_file(path: &Path) -> Result<blake3::Hash> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut reader = BufReader::new(file);
    let mut hasher = blake3::Hasher::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .with_context(|| format!("reading {}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize())
}
