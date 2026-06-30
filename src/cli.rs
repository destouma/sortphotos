use clap::Parser;
use std::path::PathBuf;

/// Organize photos and videos into a photos/ or videos/ YYYY/MM folder structure.
///
/// The source folder is only ever read from, never modified. Files are copied
/// (not moved) into the destination, and true duplicates (identical content)
/// are copied only once.
#[derive(Parser, Debug)]
#[command(name = "sortphotos", version, about, long_about = None)]
pub struct Cli {
    /// Source folder to scan (read-only, never modified).
    pub source: PathBuf,

    /// Destination root where the photos/ and videos/ trees are created.
    pub dest: PathBuf,

    /// Show what would happen without copying anything.
    #[arg(long)]
    pub dry_run: bool,

    /// Comma-separated photo extensions to include (case-insensitive).
    #[arg(
        long,
        value_delimiter = ',',
        default_value = "jpg,jpeg,png,gif,bmp,tif,tiff,webp,heic,heif,raw,cr2,cr3,nef,arw,dng,orf,rw2,sr2,raf"
    )]
    pub photo_extensions: Vec<String>,

    /// Comma-separated video extensions to include (case-insensitive).
    #[arg(
        long,
        value_delimiter = ',',
        default_value = "mp4,m4v,mov,avi,mkv,webm,3gp,3g2,mpg,mpeg,m2ts,ts,mts,wmv,asf,flv,f4v,ogv,vob,mod"
    )]
    pub video_extensions: Vec<String>,

    /// Ignore EXIF metadata and always use the file's modified time for the date.
    #[arg(long)]
    pub no_exif: bool,

    /// Print a line for every file processed.
    #[arg(short, long)]
    pub verbose: bool,
}
