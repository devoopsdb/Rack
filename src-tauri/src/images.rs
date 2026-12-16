use crate::i18n::Lang;
use crate::models::{AppError, ErrorCode};
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat};
use std::fs;
use std::io::Cursor;
use std::path::{Component, Path};
use uuid::Uuid;

const MAX_STORED_SIDE: u32 = 1024;
const MAX_PREVIEW_SIDE: u32 = 256;

fn decode_image(bytes: &[u8], lang: Lang) -> Result<DynamicImage, AppError> {
    let format =
        image::guess_format(bytes).map_err(|_| AppError::of(ErrorCode::InvalidImage, lang))?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(AppError::of(ErrorCode::InvalidImage, lang));
    }
    image::load_from_memory(bytes).map_err(|_| AppError::of(ErrorCode::InvalidImage, lang))
}

fn resized_bytes(img: &DynamicImage, max_side: u32, lang: Lang) -> Result<Vec<u8>, AppError> {
    let (width, height) = img.dimensions();
    let next = if width > max_side || height > max_side {
        img.resize(max_side, max_side, FilterType::Lanczos3)
    } else {
        img.clone()
    };
    let mut bytes = Vec::new();
    let mut cursor = Cursor::new(&mut bytes);
    next.write_to(&mut cursor, ImageFormat::Png)
        .map_err(|_| AppError::of(ErrorCode::InvalidImage, lang))?;
    Ok(bytes)
}

pub fn save_item_image(
    source_path: &Path,
    images_dir: &Path,
    lang: Lang,
) -> Result<String, AppError> {
    let bytes = fs::read(source_path).map_err(|_| AppError::of(ErrorCode::InvalidImage, lang))?;
    let img = decode_image(&bytes, lang)?;
    let png = resized_bytes(&img, MAX_STORED_SIDE, lang)?;
    fs::create_dir_all(images_dir).map_err(|_| AppError::of(ErrorCode::IoError, lang))?;
    let file_name = format!("{}.png", Uuid::new_v4());
    let target = images_dir.join(&file_name);
    fs::write(&target, png).map_err(|_| AppError::of(ErrorCode::IoError, lang))?;
    Ok(file_name)
}

pub fn remove_image_file(images_dir: &Path, file_name: &str) {
    if file_name.is_empty() {
        return;
    }
    let path = Path::new(file_name);
    if path.components().count() != 1
        || !matches!(path.components().next(), Some(Component::Normal(_)))
    {
        return;
    }
    let full = images_dir.join(path);
    if full.exists() {
        let _ = fs::remove_file(full);
    }
}

pub fn preview_image(source_path: &Path, lang: Lang) -> Result<String, AppError> {
    let bytes = fs::read(source_path).map_err(|_| AppError::of(ErrorCode::InvalidImage, lang))?;
    let img = decode_image(&bytes, lang)?;
    let png = resized_bytes(&img, MAX_PREVIEW_SIDE, lang)?;
    let encoded = base64_encode(&png);
    Ok(format!("data:image/png;base64,{encoded}"))
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
pub(crate) fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let mut vals = Vec::with_capacity(input.len());
    for byte in input.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => 64,
            _ => return None,
        };
        vals.push(value);
    }
    if vals.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::new();
    for chunk in vals.chunks(4) {
        if chunk[0] == 64 || chunk[1] == 64 {
            return None;
        }
        let triple = ((chunk[0] as u32) << 18)
            | ((chunk[1] as u32) << 12)
            | (((chunk[2] & 63) as u32) << 6)
            | (chunk[3] & 63) as u32;
        out.push(((triple >> 16) & 0xFF) as u8);
        if chunk[2] != 64 {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if chunk[3] != 64 {
            out.push((triple & 0xFF) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ErrorCode as ModelErrorCode;
    use crate::test_util::temp_test_dir;
    use image::{ImageBuffer, Rgb};

    fn write_test_image(path: &Path, width: u32, height: u32, format: ImageFormat) {
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_fn(width, height, |x, y| {
            Rgb([(x % 255) as u8, (y % 255) as u8, 128])
        });
        img.save_with_format(path, format).unwrap();
    }

    #[test]
    fn save_item_image_resizes_to_max_1024_and_returns_unique_uuid_names() {
        let dir = temp_test_dir("images-save");
        let source = dir.join("big.png");
        write_test_image(&source, 2048, 1024, ImageFormat::Png);
        let images_dir = dir.join("images");
        let first = save_item_image(&source, &images_dir, Lang::En).unwrap();
        let second = save_item_image(&source, &images_dir, Lang::En).unwrap();
        assert_ne!(first, second);
        assert!(first.ends_with(".png"));
        assert!(first.len() > 10);
        let saved = image::open(images_dir.join(&first)).unwrap();
        assert_eq!(saved.width(), 1024);
        assert_eq!(saved.height(), 512);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn save_item_image_accepts_jpeg_webp_and_rejects_text() {
        let dir = temp_test_dir("images-formats");
        let images_dir = dir.join("images");
        let jpg = dir.join("pic.jpg");
        write_test_image(&jpg, 40, 20, ImageFormat::Jpeg);
        assert!(save_item_image(&jpg, &images_dir, Lang::En).is_ok());
        let webp = dir.join("pic.webp");
        write_test_image(&webp, 40, 20, ImageFormat::WebP);
        assert!(save_item_image(&webp, &images_dir, Lang::En).is_ok());
        let txt = dir.join("bad.txt");
        fs::write(&txt, b"not an image").unwrap();
        let err = save_item_image(&txt, &images_dir, Lang::En).unwrap_err();
        assert_eq!(err.code, ModelErrorCode::InvalidImage.as_str());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn preview_returns_bounded_png_data_url() {
        let dir = temp_test_dir("images-preview");
        let source = dir.join("big.png");
        write_test_image(&source, 1200, 600, ImageFormat::Png);
        let url = preview_image(&source, Lang::En).unwrap();
        let prefix = "data:image/png;base64,";
        assert!(url.starts_with(prefix));
        let bytes = base64_decode(&url[prefix.len()..]).unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        assert!(img.width() <= 256 && img.height() <= 256);
        assert_eq!(img.width(), 256);
        assert_eq!(img.height(), 128);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn remove_image_file_deletes_only_generated_names_inside_directory() {
        let dir = temp_test_dir("images-remove");
        let images_dir = dir.join("images");
        fs::create_dir_all(&images_dir).unwrap();
        let inside = images_dir.join(format!("{}.png", Uuid::new_v4()));
        fs::write(&inside, b"x").unwrap();
        let outside = dir.join("outside.png");
        fs::write(&outside, b"x").unwrap();
        remove_image_file(&images_dir, &inside.file_name().unwrap().to_string_lossy());
        assert!(!inside.exists());
        remove_image_file(&images_dir, "../outside.png");
        assert!(outside.exists());
        remove_image_file(&images_dir, "missing.png");
        let _ = fs::remove_dir_all(dir);
    }
}
