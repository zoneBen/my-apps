//! Media type detection from magic bytes.

/// Detect a supported image/video MIME type for the given upload purpose.
/// Returns `None` when the bytes are not a recognized supported media format.
pub fn detect_media_type(data: &[u8], purpose: &str) -> Option<&'static str> {
    match purpose {
        "image" => {
            if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
                Some("image/png")
            } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
                Some("image/jpeg")
            } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
                Some("image/webp")
            } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
                Some("image/gif")
            } else {
                None
            }
        }
        "video" => {
            if data.len() >= 12 && &data[4..8] == b"ftyp" {
                Some("video/mp4")
            } else if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
                Some("video/webm")
            } else {
                None
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_common_image_and_video_signatures() {
        assert_eq!(
            detect_media_type(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A], "image"),
            Some("image/png")
        );
        assert_eq!(
            detect_media_type(&[0xFF, 0xD8, 0xFF, 0xE0], "image"),
            Some("image/jpeg")
        );
        assert_eq!(
            detect_media_type(b"RIFF\0\0\0\0WEBP", "image"),
            Some("image/webp")
        );
        assert_eq!(detect_media_type(b"GIF89a", "image"), Some("image/gif"));
        assert_eq!(
            detect_media_type(b"\0\0\0\x18ftypmp42", "video"),
            Some("video/mp4")
        );
        assert_eq!(
            detect_media_type(&[0x1A, 0x45, 0xDF, 0xA3, 0], "video"),
            Some("video/webm")
        );
        assert_eq!(detect_media_type(b"<html>", "image"), None);
        assert_eq!(detect_media_type(b"<html>", "artifact"), None);
    }
}
