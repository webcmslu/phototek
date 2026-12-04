//! Thumbnails, photos and videos, as the desktop app's `thumb://` and
//! `photo://` protocols serve them.

use std::fs;
use std::io::{Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Path as UrlPath, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use phototek_core::thumbs::ThumbSize;
use phototek_core::{db, export, media_server, metadata, thumbs};
use serde::Deserialize;
use tokio::io::AsyncReadExt;

use crate::library::Library;

/// Videos are read from the file and sent in pieces of this size.
const STREAM_BUFFER: usize = 256 * 1024;

pub async fn thumb(
    State(library): State<Arc<Library>>,
    UrlPath((size, fingerprint)): UrlPath<(String, String)>,
) -> Response {
    let Some(size) = ThumbSize::parse(&size) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !thumbs::is_fingerprint(&fingerprint) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let found = tokio::task::spawn_blocking(move || {
        let file = library.thumbs().path(size, &fingerprint);
        fs::read(&file).or_else(|_| {
            make_thumb_now(&library, &fingerprint)?;
            fs::read(&file).map_err(drop)
        })
    })
    .await;
    match found {
        Ok(Ok(bytes)) => (
            [
                (header::CONTENT_TYPE, "image/jpeg"),
                // The URL names the content, so it can be cached forever.
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            bytes,
        )
            .into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// The original of a photo of the library, and its EXIF orientation. Only
/// files in the index can be reached this way.
fn original(library: &Library, fingerprint: &str) -> Result<(PathBuf, Option<u8>), ()> {
    let conn = library.index().map_err(drop)?;
    let (rel_path, orientation) = db::find_by_fingerprint(&conn, fingerprint)
        .map_err(drop)?
        .ok_or(())?;
    Ok((library.root().join(rel_path), orientation))
}

/// The magic wand's corrections for a photo, measured on its preview.
pub fn enhance(
    library: &Library,
    fingerprint: &str,
) -> Result<phototek_core::org::Enhance, String> {
    if !thumbs::is_fingerprint(fingerprint) {
        return Err("Not a photo.".into());
    }
    let file = library.thumbs().path(ThumbSize::Preview, fingerprint);
    if !file.exists() {
        make_thumb_now(library, fingerprint)
            .map_err(|()| "The photo can't be read.".to_string())?;
    }
    let preview = image::open(file).map_err(|e| e.to_string())?.to_rgb8();
    Ok(phototek_core::enhance::analyze(&preview))
}

/// Makes the thumbnails of one photo right away, instead of waiting for the
/// background pass to reach it.
fn make_thumb_now(library: &Library, fingerprint: &str) -> Result<(), ()> {
    let (source, orientation) = original(library, fingerprint)?;
    let _permit = library.decoding();
    if library.thumbs().has_both(fingerprint) {
        return Ok(());
    }
    let size = if metadata::kind_of(&source) == Some(metadata::Kind::Video) {
        library
            .thumbs()
            .generate_from_video(&source, fingerprint)
            .map_err(drop)?;
        None
    } else {
        Some(
            library
                .thumbs()
                .generate(&source, fingerprint, orientation)
                .map_err(drop)?,
        )
    };
    if let Ok(conn) = library.index() {
        let _ = db::mark_thumb_ready(&conn, fingerprint, size);
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct PhotoArgs {
    /// Present when the browser doesn't turn photos by their EXIF
    /// orientation (Chromium before 81, as on LG TVs of 2020): photos stored
    /// on their side come re-encoded upright.
    upright: Option<String>,
    /// Present when the photo is being shared: what is sent is the file if
    /// anyone can open it as it is, else a JPEG with the edit drawn in (see
    /// `export::for_sharing`), named in `Content-Disposition`.
    share: Option<String>,
}

pub async fn photo(
    State(library): State<Arc<Library>>,
    UrlPath(fingerprint): UrlPath<String>,
    Query(args): Query<PhotoArgs>,
    headers: HeaderMap,
) -> Response {
    if !thumbs::is_fingerprint(&fingerprint) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    tokio::task::spawn_blocking(move || {
        if args.share.is_some() {
            return shared(&library, &fingerprint);
        }
        let Ok((source, orientation)) = original(&library, &fingerprint) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        if metadata::kind_of(&source) == Some(metadata::Kind::Video) {
            return video(&source, range.as_deref())
                .unwrap_or_else(|_| StatusCode::NOT_FOUND.into_response());
        }
        // Formats browsers can't show (HEIC, RAW…) are converted to JPEG, and
        // so are turned photos for browsers that can't turn them.
        let turn = args.upright.is_some() && orientation.is_some_and(|o| o > 1);
        let result = match thumbs::is_web_image(&source).filter(|_| !turn) {
            Some(mime) => fs::read(&source).map(|bytes| (mime, bytes)).map_err(drop),
            None => {
                let _permit = library.decoding();
                thumbs::render_jpeg(&source, orientation)
                    .map(|bytes| ("image/jpeg", bytes))
                    .map_err(drop)
            }
        };
        match result {
            Ok((mime, bytes)) => (
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, "private, max-age=3600"),
                ],
                bytes,
            )
                .into_response(),
            Err(()) => StatusCode::NOT_FOUND.into_response(),
        }
    })
    .await
    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// A photo or video to share, with its name (see `PhotoArgs::share`).
fn shared(library: &Library, fingerprint: &str) -> Response {
    let item = library
        .index()
        .ok()
        .and_then(|conn| db::export_items(&conn, &[fingerprint.to_owned()]).ok())
        .and_then(|items| items.into_iter().next());
    let Some(item) = item else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let source = library.root().join(&item.rel_path);
    let prepared = {
        let _permit = library.decoding();
        export::for_sharing(library.root(), &item)
    };
    let (name, mime, bytes) = match prepared {
        Ok(export::Shared::Jpeg { name, bytes }) => (name, "image/jpeg", bytes),
        Ok(export::Shared::AsIs) => {
            let Ok(bytes) = fs::read(&source) else {
                return StatusCode::NOT_FOUND.into_response();
            };
            let name = source
                .file_name()
                .map_or_else(|| "photo".into(), |n| n.to_string_lossy().into_owned());
            let mime = thumbs::is_web_image(&source).unwrap_or(media_server::mime_of(&source));
            (name, mime, bytes)
        }
        Err(_) => return StatusCode::NOT_FOUND.into_response(),
    };
    (
        [
            (header::CONTENT_TYPE, mime.to_owned()),
            (header::CONTENT_DISPOSITION, attachment(&name)),
            (header::CACHE_CONTROL, "private, no-store".to_owned()),
        ],
        bytes,
    )
        .into_response()
}

/// `Content-Disposition` for a download named `name` (any characters).
fn attachment(name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let encoded: String = name
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

/// A video, streamed from the file: the part asked for (that is how players
/// seek), to its end. Sending only a few megabytes of an open range made
/// LG TVs stop a video after two seconds: their player took the end of the
/// answer for the end of the video.
fn video(source: &Path, range: Option<&str>) -> std::io::Result<Response> {
    let mime = media_server::mime_of(source);
    let mut file = fs::File::open(source)?;
    let len = file.metadata()?.len();
    let stream = |file: fs::File, bytes: u64| {
        let reader = tokio::fs::File::from_std(file).take(bytes);
        Body::from_stream(tokio_util::io::ReaderStream::with_capacity(
            reader,
            STREAM_BUFFER,
        ))
    };
    let Some(range) = range else {
        return Ok((
            [
                (header::CONTENT_TYPE, mime.to_owned()),
                (header::ACCEPT_RANGES, "bytes".to_owned()),
                (header::CONTENT_LENGTH, len.to_string()),
            ],
            stream(file, len),
        )
            .into_response());
    };
    let Some((first, last)) = media_server::parse_range(range, len) else {
        return Ok((
            StatusCode::RANGE_NOT_SATISFIABLE,
            [(header::CONTENT_RANGE, format!("bytes */{len}"))],
        )
            .into_response());
    };
    file.seek(SeekFrom::Start(first))?;
    let bytes = last - first + 1;
    Ok((
        StatusCode::PARTIAL_CONTENT,
        [
            (header::CONTENT_TYPE, mime.to_owned()),
            (header::ACCEPT_RANGES, "bytes".to_owned()),
            (header::CONTENT_RANGE, format!("bytes {first}-{last}/{len}")),
            (header::CONTENT_LENGTH, bytes.to_string()),
        ],
        stream(file, bytes),
    )
        .into_response())
}
