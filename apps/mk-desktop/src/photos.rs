//! Photos of stock lines (doc 20 §20.7): what is on the shelf, as the maker took it.
//!
//! A photo is never kept as it came. It is decoded, turned the way the camera says it was held,
//! and written again as a JPEG into the workshop's own `media` folder, with a small thumbnail
//! beside it so a list of fifty boards stays light (doc 12). Writing it again keeps the pixels
//! only: the camera's metadata, where it was taken among it, is left behind (AGENTS.md rule 11).
//!
//! The file is named by its contents, so the same photo added twice is one file.

use std::fmt;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader};

/// The longest side a kept photo has, in pixels: enough to see a board's grain and its nail
/// holes, small enough for a slow machine.
pub const KEEP_PX: u32 = 1600;
/// The longest side of a thumbnail, in pixels.
pub const THUMB_PX: u32 = 160;
/// A file larger than this is not read (bytes): no camera's photo is this big.
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// Why a photo could not be added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhotoError {
    /// The file could not be read (the system's words).
    Read(String),
    /// The file is not a picture this program can read.
    NotAPicture,
    /// The file is too large to be a photo.
    TooBig,
    /// The copy could not be written (the system's words).
    Write(String),
}

impl fmt::Display for PhotoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PhotoError::Read(m) => write!(f, "the file could not be read ({m})"),
            PhotoError::NotAPicture => write!(f, "it is not a JPEG or PNG picture"),
            PhotoError::TooBig => write!(f, "the file is too large to be a photo"),
            PhotoError::Write(m) => write!(f, "the photo could not be kept ({m})"),
        }
    }
}

impl std::error::Error for PhotoError {}

/// The workshop's media folder: beside the library file.
pub fn media_dir(library: &Path) -> PathBuf {
    library
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("media")
}

/// The thumbnail's file name for a kept photo's.
pub fn thumb_name(file: &str) -> String {
    match file.strip_suffix(".jpg") {
        Some(stem) => format!("{stem}-thumb.jpg"),
        None => format!("{file}-thumb.jpg"),
    }
}

/// A path as a person pastes it: Windows' "Copy as path" puts it in quotes.
pub fn path_from_words(text: &str) -> Option<PathBuf> {
    let t = text.trim().trim_matches('"').trim();
    (!t.is_empty()).then(|| PathBuf::from(t))
}

/// Reads the picture at `source` and keeps a clean copy in `media`; returns the copy's file name.
pub fn import(source: &Path, media: &Path) -> Result<String, PhotoError> {
    let size = std::fs::metadata(source)
        .map_err(|e| PhotoError::Read(e.to_string()))?
        .len();
    if size > MAX_BYTES {
        return Err(PhotoError::TooBig);
    }
    let bytes = std::fs::read(source).map_err(|e| PhotoError::Read(e.to_string()))?;
    import_bytes(&bytes, media)
}

/// [`import`], from the file's bytes.
pub fn import_bytes(bytes: &[u8], media: &Path) -> Result<String, PhotoError> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| PhotoError::NotAPicture)?;
    let mut decoder = reader.into_decoder().map_err(|_| PhotoError::NotAPicture)?;
    let turn = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|_| PhotoError::NotAPicture)?;
    picture.apply_orientation(turn);
    let name = format!("{:016x}.jpg", fnv1a(bytes));
    std::fs::create_dir_all(media).map_err(|e| PhotoError::Write(e.to_string()))?;
    write_jpeg(&shrink(&picture, KEEP_PX), &media.join(&name), 85)?;
    write_jpeg(
        &shrink(&picture, THUMB_PX),
        &media.join(thumb_name(&name)),
        80,
    )?;
    Ok(name)
}

/// The thumbnail of a kept photo, as pixels egui can show (None when it cannot be read).
pub fn thumbnail(media: &Path, file: &str) -> Option<egui::ColorImage> {
    let picture = image::open(media.join(thumb_name(file))).ok()?.to_rgba8();
    let size = [picture.width() as usize, picture.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        picture.as_raw(),
    ))
}

fn shrink(picture: &DynamicImage, longest: u32) -> DynamicImage {
    if picture.width().max(picture.height()) > longest {
        picture.resize(longest, longest, FilterType::Triangle)
    } else {
        picture.clone()
    }
}

fn write_jpeg(picture: &DynamicImage, path: &Path, quality: u8) -> Result<(), PhotoError> {
    let mut out = Vec::new();
    DynamicImage::ImageRgb8(picture.to_rgb8())
        .write_with_encoder(JpegEncoder::new_with_quality(&mut out, quality))
        .map_err(|e| PhotoError::Write(e.to_string()))?;
    std::fs::write(path, out).map_err(|e| PhotoError::Write(e.to_string()))
}

/// FNV-1a, 64 bits: a name from the contents that is the same on every machine and every build.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn scratch(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("makercad-photos-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// A 2000 x 1000 picture, red on the left half, as a JPEG.
    fn photo_jpeg() -> Vec<u8> {
        let picture = RgbImage::from_fn(2000, 1000, |x, _| {
            if x < 1000 {
                Rgb([220, 40, 40])
            } else {
                Rgb([40, 40, 220])
            }
        });
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(picture)
            .write_with_encoder(JpegEncoder::new_with_quality(&mut out, 90))
            .unwrap();
        out
    }

    /// The same JPEG with an EXIF block that says where it was taken, as a phone writes it.
    fn with_location(jpeg: &[u8]) -> Vec<u8> {
        let mut exif = b"Exif\0\0".to_vec();
        exif.extend_from_slice(b"MM\0\x2a\0\0\0\x08\0\0GPSLatitude 51.5N GPSLongitude 0.1W");
        let len = u16::try_from(exif.len() + 2).unwrap();
        let mut out = jpeg[..2].to_vec(); // the start-of-image marker
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&exif);
        out.extend_from_slice(&jpeg[2..]);
        out
    }

    fn contains(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn a_photo_is_kept_smaller_with_a_thumbnail_and_without_where_it_was_taken() {
        let media = scratch("keep");
        let source = with_location(&photo_jpeg());
        assert!(contains(&source, b"GPSLatitude"), "the test photo has it");
        let name = import_bytes(&source, &media).unwrap();
        assert!(name.ends_with(".jpg") && !name.contains(['/', '\\']));
        let kept = std::fs::read(media.join(&name)).unwrap();
        assert!(!contains(&kept, b"Exif") && !contains(&kept, b"GPS"));
        let picture = image::load_from_memory(&kept).unwrap();
        assert_eq!((picture.width(), picture.height()), (1600, 800));
        let left = picture.to_rgb8().get_pixel(100, 400).0;
        assert!(
            left[0] > 180 && left[2] < 90,
            "still red on the left: {left:?}"
        );
        let thumb = thumbnail(&media, &name).unwrap();
        assert_eq!(thumb.size, [160, 80]);
        // The same photo again is the same file.
        assert_eq!(import_bytes(&source, &media).unwrap(), name);
        let _ = std::fs::remove_dir_all(&media);
    }

    #[test]
    fn what_is_not_a_picture_is_refused_and_nothing_is_written() {
        let media = scratch("refuse");
        assert_eq!(
            import_bytes(b"just some words", &media),
            Err(PhotoError::NotAPicture)
        );
        assert!(!media.exists());
        assert!(matches!(
            import(&media.join("no such file.jpg"), &media),
            Err(PhotoError::Read(_))
        ));
    }

    #[test]
    fn a_pasted_path_loses_its_quotes() {
        assert_eq!(
            path_from_words("  \"C:\\Photos\\ply.jpg\" "),
            Some(PathBuf::from("C:\\Photos\\ply.jpg"))
        );
        assert_eq!(path_from_words(" \"\" "), None);
        assert_eq!(thumb_name("ab12.jpg"), "ab12-thumb.jpg");
        assert_eq!(
            media_dir(Path::new("/data/MakerCAD/library.db")),
            Path::new("/data/MakerCAD/media")
        );
    }
}
