//! Streaming file responses with single-range HTTP Range support.

use apphub_db::models::FileRecord;
use axum::body::Body;
use axum::http::header::{
    ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE,
};
use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;
use tokio::io::{AsyncReadExt, AsyncSeekExt, SeekFrom};
use tokio_util::io::ReaderStream;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn content_disposition(filename: &str, inline: bool) -> String {
    let kind = if inline { "inline" } else { "attachment" };
    let safe_ascii: String = filename
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let fallback = if safe_ascii.trim_matches('_').is_empty() {
        "download".to_owned()
    } else {
        safe_ascii
    };
    format!(
        "{kind}; filename=\"{fallback}\"; filename*=UTF-8''{}",
        percent_encode(filename)
    )
}

fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len() * 2);
    for byte in value.as_bytes() {
        let ch = *byte;
        if ch.is_ascii_alphanumeric() || matches!(ch, b'.' | b'-' | b'_' | b'~') {
            out.push(ch as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(out, "%{ch:02X}");
        }
    }
    out
}

#[derive(Clone, Copy)]
struct RangeSelection {
    start: u64,
    end: u64,
}

/// Parse a single `Range: bytes=...` header. Returns `None` for an unsatisfiable
/// header (caller responds with 416) and `Some(None)` when no range was requested.
fn parse_range(header: Option<&str>, size: u64) -> Result<Option<RangeSelection>, ()> {
    let Some(header) = header.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let Some(spec) = header.strip_prefix("bytes=") else {
        return Err(());
    };
    let part = spec.split(',').next().unwrap_or("").trim();
    if part.is_empty() || size == 0 {
        return Err(());
    }

    if let Some(suffix) = part.strip_prefix('-') {
        let suffix: u64 = suffix.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        let start = size.saturating_sub(suffix);
        let end = size - 1;
        if start > end {
            return Err(());
        }
        return Ok(Some(RangeSelection { start, end }));
    }

    let (start_part, end_part) = part.split_once('-').ok_or(())?;
    let start: u64 = start_part.trim().parse().map_err(|_| ())?;
    if start >= size {
        return Err(());
    }
    let end = if end_part.trim().is_empty() {
        size - 1
    } else {
        let end: u64 = end_part.trim().parse().map_err(|_| ())?;
        end.min(size - 1)
    };
    if end < start {
        return Err(());
    }
    Ok(Some(RangeSelection { start, end }))
}

/// Build a streaming response for a stored file.
pub async fn file_response(
    state: &AppState,
    file: &FileRecord,
    range_header: Option<&str>,
    force_download: bool,
) -> ApiResult<Response> {
    let path = state
        .storage
        .object_path(&file.storage_key)
        .map_err(|err| ApiError::internal(format!("invalid storage key: {err}")))?;
    let mut handle = match tokio::fs::File::open(&path).await {
        Ok(handle) => handle,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(ApiError::not_found("文件内容不存在"));
        }
        Err(err) => {
            tracing::error!(error = %err, file_id = %file.id, "failed to open stored file");
            return Err(ApiError::internal("无法读取文件"));
        }
    };
    let size = handle
        .metadata()
        .await
        .map_err(|err| {
            tracing::error!(error = %err, file_id = %file.id, "failed to stat stored file");
            ApiError::internal("无法读取文件")
        })?
        .len();

    let selection = match parse_range(range_header, size) {
        Ok(selection) => selection,
        Err(()) => {
            let response = Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(ACCEPT_RANGES, "bytes")
                .header(CONTENT_RANGE, format!("bytes */{size}"))
                .body(Body::empty())
                .map_err(|_| ApiError::internal("构建响应失败"))?;
            return Ok(response);
        }
    };

    let inline_allowed = !force_download
        && (file.content_type.starts_with("image/") || file.content_type.starts_with("video/"));
    let disposition = content_disposition(&file.original_name, inline_allowed);
    let content_type = HeaderValue::from_str(&file.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition_value = HeaderValue::from_str(&disposition)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));

    let (status, start, len, content_range) = match selection {
        Some(range) => {
            let len = range.end - range.start + 1;
            let header = format!("bytes {}-{}/{}", range.start, range.end, size);
            (StatusCode::PARTIAL_CONTENT, range.start, len, Some(header))
        }
        None => (StatusCode::OK, 0, size, None),
    };

    if status == StatusCode::PARTIAL_CONTENT {
        handle.seek(SeekFrom::Start(start)).await.map_err(|err| {
            tracing::error!(error = %err, file_id = %file.id, "failed to seek stored file");
            ApiError::internal("无法读取文件")
        })?;
    }

    let stream = ReaderStream::new(handle.take(len));
    let body = Body::from_stream(stream);
    let mut builder = Response::builder()
        .status(status)
        .header(CONTENT_TYPE, content_type)
        .header(CONTENT_LENGTH, len.to_string())
        .header(ACCEPT_RANGES, "bytes")
        .header(CONTENT_DISPOSITION, disposition_value);
    if let Some(content_range) = content_range {
        builder = builder.header(CONTENT_RANGE, content_range);
    }
    builder
        .body(body)
        .map_err(|_| ApiError::internal("构建响应失败"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_ranges() {
        let range = parse_range(Some("bytes=0-9"), 100)
            .expect("valid")
            .expect("some");
        assert_eq!((range.start, range.end), (0, 9));

        let range = parse_range(Some("bytes=10-"), 100)
            .expect("valid")
            .expect("some");
        assert_eq!((range.start, range.end), (10, 99));

        let range = parse_range(Some("bytes=-10"), 100)
            .expect("valid")
            .expect("some");
        assert_eq!((range.start, range.end), (90, 99));

        let range = parse_range(Some("bytes=50-1000"), 100)
            .expect("valid")
            .expect("some");
        assert_eq!((range.start, range.end), (50, 99));

        assert!(parse_range(None, 100).expect("none").is_none());
        assert!(parse_range(Some("bytes=200-300"), 100).is_err());
        assert!(parse_range(Some("items=0-1"), 100).is_err());
    }

    #[test]
    fn encodes_content_disposition() {
        let value = content_disposition("固件 1.0.bin", false);
        assert!(value.starts_with("attachment;"));
        assert!(value.contains("filename*=UTF-8''"));
        assert!(value.is_ascii());
    }
}
