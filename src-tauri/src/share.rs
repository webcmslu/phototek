//! Sharing photos through the system's share menu: AirDrop, Messages, Mail…
//! on macOS, the Share window on Windows, the share sheet on iPhone and
//! Android. What is sent is decided by `export::for_sharing`: the file as it
//! is when anyone can open it, else a JPEG with the edit drawn in. Linux has
//! no share menu, so the app doesn't offer it there.
//!
//! Photos of a Phototek server are downloaded first (`/photo/…?share=1`
//! sends what to share), into the app's cache, where they stay an hour: the
//! app chosen to send them may still be reading them after the menu closed.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use tauri::{AppHandle, Manager, Webview};

/// How long shared copies are kept.
const KEEP: Duration = Duration::from_secs(60 * 60);
/// The most photos shared at once.
pub const MAX: usize = 200;

/// Where the button that asked is, in the page's pixels: the menu shows next
/// to it (macOS, iPad).
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[cfg_attr(any(windows, target_os = "linux"), allow(dead_code))]
pub struct Anchor {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A new folder for the copies of one share, after removing old ones.
pub fn new_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("share");
    if let Ok(entries) = fs::read_dir(&base) {
        for entry in entries.flatten() {
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age > KEEP);
            if old {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let folder = base.join(stamp.to_string());
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    Ok(folder)
}

/// `folder/name`, or `folder/stem (2).ext`… if two shared photos have the
/// same name.
pub fn free_name(folder: &Path, name: &str) -> PathBuf {
    let name = sanitize(name);
    let first = folder.join(&name);
    if !first.exists() {
        return first;
    }
    let path = Path::new(&name);
    let stem = path
        .file_stem()
        .map_or("photo".into(), |s| s.to_string_lossy());
    let ext = path.extension().map(|e| e.to_string_lossy());
    (2..)
        .map(|n| match &ext {
            Some(ext) => folder.join(format!("{stem} ({n}).{ext}")),
            None => folder.join(format!("{stem} ({n})")),
        })
        .find(|candidate| !candidate.exists())
        .expect("some name is free")
}

/// A file name that can't leave the folder.
fn sanitize(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '\0' => '_',
            c => c,
        })
        .collect();
    let clean = clean.trim().trim_start_matches('.');
    if clean.is_empty() {
        "photo".into()
    } else {
        clean.to_owned()
    }
}

/// The name a server gives a download (`filename*=UTF-8''…`, else `filename="…"`).
fn name_from_disposition(header: &str) -> Option<String> {
    if let Some(at) = header.find("filename*=UTF-8''") {
        let encoded = header[at + "filename*=UTF-8''".len()..]
            .split(';')
            .next()?
            .trim();
        let decoded = percent_decode(encoded)?;
        if !decoded.is_empty() {
            return Some(decoded);
        }
    }
    let at = header.find("filename=\"")?;
    let rest = &header[at + "filename=\"".len()..];
    Some(rest[..rest.find('"')?].to_owned())
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A shared file's name when the server gives none (before 1.0.5): the
/// photo's own, with `.jpg` when the server turned it into a JPEG (HEIC, RAW).
fn fallback_name(name: Option<&str>, content_type: &str, index: usize) -> String {
    let Some(name) = name.filter(|name| !name.is_empty()) else {
        return format!("photo-{}.jpg", index + 1);
    };
    let path = Path::new(name);
    let jpeg = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg"));
    if content_type == "image/jpeg" && !jpeg {
        let stem = path
            .file_stem()
            .map_or(name.into(), |s| s.to_string_lossy());
        return format!("{stem}.jpg");
    }
    name.to_owned()
}

/// Downloads what to share of a server's photos (`urls` end in
/// `/photo/<fingerprint>?…&share=1`) into `folder`. `names` are the photos'
/// file names, used when the server doesn't name what it sends.
pub fn download(urls: &[String], names: &[String], folder: &Path) -> Result<Vec<PathBuf>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(120))
        .build();
    let mut files = Vec::new();
    for url in urls {
        let response = agent.get(url).call().map_err(|e| match e {
            ureq::Error::Status(404, _) => "A photo is no longer on the server.".to_string(),
            other => format!("The server can't be reached: {other}"),
        })?;
        let name = response
            .header("Content-Disposition")
            .and_then(name_from_disposition)
            .unwrap_or_else(|| {
                let index = files.len();
                fallback_name(
                    names.get(index).map(String::as_str),
                    response.content_type(),
                    index,
                )
            });
        let target = free_name(folder, &name);
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(4 << 30)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("The server can't be reached: {e}"))?;
        fs::write(&target, bytes).map_err(|e| e.to_string())?;
        files.push(target);
    }
    Ok(files)
}

/// Shows the share menu for `files`, next to `anchor`.
#[cfg(target_os = "macos")]
pub fn show(
    _app: &AppHandle,
    webview: &Webview,
    files: Vec<PathBuf>,
    anchor: Anchor,
) -> Result<(), String> {
    use std::ffi::{c_char, c_long, c_void, CString};

    extern "C" {
        fn pl_share(
            webview: *mut c_void,
            paths: *const *const c_char,
            count: c_long,
            x: f64,
            y: f64,
            width: f64,
            height: f64,
        );
    }
    let paths: Vec<CString> = files
        .iter()
        .filter_map(|file| CString::new(file.to_string_lossy().into_owned()).ok())
        .collect();
    webview
        .with_webview(move |platform| {
            let pointers: Vec<*const c_char> = paths.iter().map(|p| p.as_ptr()).collect();
            // SAFETY: on the main thread (with_webview), with the WKWebView
            // and NUL-terminated paths that live through the call.
            unsafe {
                pl_share(
                    platform.inner(),
                    pointers.as_ptr(),
                    pointers.len() as c_long,
                    anchor.x,
                    anchor.y,
                    anchor.width,
                    anchor.height,
                );
            }
        })
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
pub fn show(
    app: &AppHandle,
    webview: &Webview,
    files: Vec<PathBuf>,
    _anchor: Anchor,
) -> Result<(), String> {
    let hwnd = webview.window().hwnd().map_err(|e| e.to_string())?.0 as isize;
    let items = crate::share_windows::storage_items(&files).map_err(|e| e.message())?;
    let (done, answer) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = done.send(crate::share_windows::show(hwnd, items).map_err(|e| e.message()));
    })
    .map_err(|e| e.to_string())?;
    answer.recv().map_err(|e| e.to_string())?
}

#[cfg(target_os = "linux")]
pub fn show(
    _app: &AppHandle,
    _webview: &Webview,
    _files: Vec<PathBuf>,
    _anchor: Anchor,
) -> Result<(), String> {
    Err("Sharing isn't available on Linux.".into())
}

#[cfg(mobile)]
pub fn show(
    app: &AppHandle,
    _webview: &Webview,
    files: Vec<PathBuf>,
    anchor: Anchor,
) -> Result<(), String> {
    use tauri_plugin_photos::PhotosExt;
    let paths: Vec<String> = files
        .iter()
        .map(|file| file.to_string_lossy().into_owned())
        .collect();
    app.photos()
        .share(&paths, [anchor.x, anchor.y, anchor.width, anchor.height])
        .map_err(|e| e.to_string())
}

/// Shares photos of a Phototek server: `urls` are their `/photo/…?share=1`
/// addresses, with the token.
#[tauri::command(async)]
pub fn share_downloads(
    app: AppHandle,
    webview: Webview,
    urls: Vec<String>,
    names: Option<Vec<String>>,
    anchor: Option<Anchor>,
) -> Result<(), String> {
    if urls.is_empty() {
        return Ok(());
    }
    if urls.len() > MAX {
        return Err(format!("At most {MAX} photos can be shared at once."));
    }
    let folder = new_folder(&app)?;
    let files = download(&urls, &names.unwrap_or_default(), &folder)?;
    show(&app, &webview, files, anchor.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_the_server_and_stay_in_the_folder() {
        assert_eq!(
            name_from_disposition(
                "attachment; filename=\"_t__.jpg\"; filename*=UTF-8''%C3%89t%C3%A9.jpg"
            )
            .as_deref(),
            Some("Été.jpg")
        );
        assert_eq!(
            name_from_disposition("attachment; filename=\"IMG_1.jpg\"").as_deref(),
            Some("IMG_1.jpg")
        );
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            free_name(dir.path(), "../x/y.jpg"),
            dir.path().join("_x_y.jpg")
        );
        assert_eq!(free_name(dir.path(), ""), dir.path().join("photo"));
        assert_eq!(
            fallback_name(Some("IMG_1.HEIC"), "image/jpeg", 0),
            "IMG_1.jpg"
        );
        assert_eq!(
            fallback_name(Some("IMG_2.JPG"), "image/jpeg", 1),
            "IMG_2.JPG"
        );
        assert_eq!(
            fallback_name(Some("clip.mov"), "video/quicktime", 2),
            "clip.mov"
        );
        assert_eq!(fallback_name(None, "image/jpeg", 3), "photo-4.jpg");
        fs::write(dir.path().join("a.jpg"), b"").unwrap();
        assert_eq!(free_name(dir.path(), "a.jpg"), dir.path().join("a (2).jpg"));
    }
}
