mod cli;
mod photo;

use anyhow::{bail, Context, Result};
use clap::Parser;
use cli::Cli;
use indicatif::{ProgressBar, ProgressStyle};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MediaKind {
    Photo,
    Video,
}

#[derive(Default)]
struct Stats {
    copied_photos: u64,
    copied_videos: u64,
    duplicates: u64,
    errors: u64,
}

impl Stats {
    fn copied(&self) -> u64 {
        self.copied_photos + self.copied_videos
    }
}

fn main() {
    let cli = Cli::parse();
    if let Err(err) = run(&cli) {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}

fn run(cli: &Cli) -> Result<()> {
    if !cli.source.is_dir() {
        bail!("source is not a directory: {}", cli.source.display());
    }
    let source = cli
        .source
        .canonicalize()
        .with_context(|| format!("resolving source {}", cli.source.display()))?;

    // Guard against the destination living inside the source, which would make
    // us re-scan files we just copied.
    if let Ok(dest) = cli.dest.canonicalize() {
        if dest.starts_with(&source) {
            bail!("destination must not be inside the source folder");
        }
    }

    let photo_extensions = normalize_extensions(&cli.photo_extensions);
    let video_extensions = normalize_extensions(&cli.video_extensions);

    // Seed the set of known content hashes from whatever already exists in the
    // destination so repeated runs stay idempotent and never duplicate.
    let mut seen: HashSet<blake3::Hash> = HashSet::new();
    if cli.dest.exists() {
        index_existing_dest(&cli.dest, &mut seen, cli)?;
    }

    let files = collect_files(&source, &photo_extensions, &video_extensions, cli);
    let total = files.len() as u64;
    println!(
        "Found {total} candidate file(s) in {}",
        source.display()
    );

    let progress = if cli.verbose || cli.dry_run {
        ProgressBar::hidden()
    } else {
        let pb = ProgressBar::new(total);
        pb.set_style(
            ProgressStyle::with_template(
                "{spinner} [{bar:40}] {pos}/{len} copied={msg}",
            )
            .unwrap()
            .progress_chars("=>-"),
        );
        pb
    };

    let mut stats = Stats::default();
    for (path, kind) in files {
        match process_file(&path, kind, &cli.dest, &mut seen, &mut stats, cli) {
            Ok(()) => {}
            Err(err) => {
                stats.errors += 1;
                eprintln!("  ! {}: {err:#}", path.display());
            }
        }
        progress.set_message(stats.copied().to_string());
        progress.inc(1);
    }
    progress.finish_and_clear();

    print_summary(&stats, cli);
    Ok(())
}

fn normalize_extensions(extensions: &[String]) -> HashSet<String> {
    extensions
        .iter()
        .map(|e| e.trim().trim_start_matches('.').to_lowercase())
        .filter(|e| !e.is_empty())
        .collect()
}

fn collect_files(
    source: &Path,
    photo_extensions: &HashSet<String>,
    video_extensions: &HashSet<String>,
    cli: &Cli,
) -> Vec<(PathBuf, MediaKind)> {
    let mut files = Vec::new();
    let mut walker = WalkDir::new(source).into_iter();
    while let Some(entry) = walker.next() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };

        // Skip anything whose name starts with '.' (hidden files), and don't
        // descend into hidden directories.
        if is_hidden(&entry) {
            if entry.file_type().is_dir() {
                walker.skip_current_dir();
            } else if cli.verbose {
                println!("  - skip (hidden): {}", entry.path().display());
            }
            continue;
        }

        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.into_path();
        if let Some(kind) = classify_media(&path, photo_extensions, video_extensions) {
            files.push((path, kind));
        } else if cli.verbose {
            println!("  - skip (not a photo/video): {}", path.display());
        }
    }
    files
}

/// A file or directory is "hidden" when its own name starts with a dot. The
/// source root itself is never treated as hidden even if it is a dotfolder.
fn is_hidden(entry: &walkdir::DirEntry) -> bool {
    entry.depth() > 0
        && entry
            .file_name()
            .to_str()
            .map(|name| name.starts_with('.'))
            .unwrap_or(false)
}

fn classify_media(
    path: &Path,
    photo_extensions: &HashSet<String>,
    video_extensions: &HashSet<String>,
) -> Option<MediaKind> {
    let ext = path.extension()?.to_str()?.to_lowercase();
    if photo_extensions.contains(&ext) {
        Some(MediaKind::Photo)
    } else if video_extensions.contains(&ext) {
        Some(MediaKind::Video)
    } else {
        None
    }
}

fn media_folder(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Photo => "photos",
        MediaKind::Video => "videos",
    }
}

fn index_existing_dest(
    dest: &Path,
    seen: &mut HashSet<blake3::Hash>,
    cli: &Cli,
) -> Result<()> {
    if cli.verbose {
        println!("Indexing existing files in {} ...", dest.display());
    }
    for entry in WalkDir::new(dest).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            if let Ok(hash) = photo::hash_file(entry.path()) {
                seen.insert(hash);
            }
        }
    }
    Ok(())
}

fn process_file(
    path: &Path,
    kind: MediaKind,
    dest_root: &Path,
    seen: &mut HashSet<blake3::Hash>,
    stats: &mut Stats,
    cli: &Cli,
) -> Result<()> {
    let hash = photo::hash_file(path)?;
    if seen.contains(&hash) {
        stats.duplicates += 1;
        if cli.verbose {
            println!("  = dup  {}", path.display());
        }
        return Ok(());
    }

    let date = photo::photo_date(path, !cli.no_exif)?;
    let target_dir = dest_root
        .join(media_folder(kind))
        .join(format!("{:04}", date.year))
        .join(format!("{:02}", date.month));
    let target = resolve_target_path(&target_dir, path)?;

    if cli.dry_run {
        println!(
            "  + copy {} -> {}",
            path.display(),
            target.display()
        );
    } else {
        std::fs::create_dir_all(&target_dir)
            .with_context(|| format!("creating {}", target_dir.display()))?;
        std::fs::copy(path, &target)
            .with_context(|| format!("copying to {}", target.display()))?;
        // std::fs::copy doesn't carry timestamps, so restore the original's.
        photo::copy_file_times(path, &target)
            .with_context(|| format!("preserving timestamps on {}", target.display()))?;
        if cli.verbose {
            println!("  + copy {} -> {}", path.display(), target.display());
        }
    }

    seen.insert(hash);
    match kind {
        MediaKind::Photo => stats.copied_photos += 1,
        MediaKind::Video => stats.copied_videos += 1,
    }
    Ok(())
}

/// Build a non-colliding target path. Content duplicates are filtered out
/// earlier, so any existing file with the same name is a *different* photo and
/// gets a numeric suffix.
fn resolve_target_path(target_dir: &Path, source: &Path) -> Result<PathBuf> {
    let file_name = source
        .file_name()
        .with_context(|| format!("no file name for {}", source.display()))?;
    let candidate = target_dir.join(file_name);
    if !candidate.exists() {
        return Ok(candidate);
    }

    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let ext = source.extension().and_then(|e| e.to_str());

    for n in 1..10_000 {
        let name = match ext {
            Some(ext) => format!("{stem}_{n}.{ext}"),
            None => format!("{stem}_{n}"),
        };
        let candidate = target_dir.join(name);
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    bail!("could not find a free filename in {}", target_dir.display());
}

fn print_summary(stats: &Stats, cli: &Cli) {
    println!();
    println!("Summary{}:", if cli.dry_run { " (dry run)" } else { "" });
    println!("  photos copied : {}", stats.copied_photos);
    println!("  videos copied : {}", stats.copied_videos);
    println!("  duplicates    : {}", stats.duplicates);
    if stats.errors > 0 {
        println!("  errors        : {}", stats.errors);
    }
}
