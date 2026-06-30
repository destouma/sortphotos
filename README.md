# sortphotos

A small, safe Rust CLI that organizes photos and videos into a `photos/` or
`videos/` → `YYYY/MM` folder structure.

- **Never touches the source.** The source folder is only ever read from.
- **Copies, never moves.** Originals stay exactly where they are.
- **No duplicate copies.** True (byte-for-byte) duplicates are detected with a
  content hash and copied only once — even across repeated runs.
- **Dates from EXIF.** Uses the photo's `DateTimeOriginal` EXIF tag when
  available, falling back to the file's modified time.

## Destination layout

```
dest/
  photos/
    2023/
      07/
        IMG_0001.jpg
        IMG_0002.jpg
      08/
        ...
  videos/
    2023/
      07/
        VID_0001.mp4
    2024/
      01/
        ...
```

## Build

```bash
cargo build --release
```

The binary is then at `target/release/sortphotos`.

## Usage

```bash
sortphotos <SOURCE> <DEST> [OPTIONS]
```

Examples:

```bash
# Organize ~/Pictures/dump into ~/Photos/organized
sortphotos ~/Pictures/dump ~/Photos/organized

# Preview what would happen without copying anything
sortphotos ~/Pictures/dump ~/Photos/organized --dry-run

# Only consider specific extensions
sortphotos ~/Pictures/dump ~/Photos/organized --photo-extensions jpg,png,heic
sortphotos ~/Pictures/dump ~/Photos/organized --video-extensions mp4,mov

# Ignore EXIF and always use the file's modified time
sortphotos ~/Pictures/dump ~/Photos/organized --no-exif

# Verbose, per-file output
sortphotos ~/Pictures/dump ~/Photos/organized --verbose
```

## Options

| Option                  | Description                                                        |
| ----------------------- | ------------------------------------------------------------------ |
| `--dry-run`             | Show what would be copied without writing anything.                |
| `--photo-extensions`    | Photo extensions to include (default: jpg, jpeg, png, gif, bmp, tif, tiff, webp, heic, heif, raw, cr2, cr3, nef, arw, dng, orf, rw2, sr2, raf). |
| `--video-extensions`    | Video extensions to include (default: mp4, m4v, mov, avi, mkv, webm, 3gp, 3g2, mpg, mpeg, m2ts, ts, mts, wmv, asf, flv, f4v, ogv, vob, mod). |
| `--no-exif`             | Ignore EXIF metadata; always use the file's modified time.         |
| `-v, --verbose`         | Print a line for every file processed.                             |

## How duplicate detection works

Before copying, every file's contents are hashed with
[BLAKE3](https://github.com/BLAKE3-team/BLAKE3). On startup the existing
contents of the destination are indexed, so re-running the tool will not create
duplicates. If two *different* photos happen to share a filename within the same
month, the later one is saved with a numeric suffix (e.g. `IMG_0001_1.jpg`).
