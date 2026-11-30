//! Settings chosen in the browser, for the NAS packages (ASUSTOR App
//! Central): they install the server with no questions asked, so the first
//! visit asks for the photo folder and a password instead.
//!
//! On when `PHOTOTEK_SETUP` names the folder the NAS's volumes are mounted
//! in (e.g. `/nas`, holding `volume1`, `volume2`…). The settings are then in
//! `<data>/settings.json` rather than in environment variables. Until a photo
//! folder is chosen, the server serves only the interface and `/api/setup`.
//!
//! - `GET /api/setup?path=…`: whether setup is needed, the current settings
//!   (not the password) and the folders in `path` (the volumes when absent).
//! - `POST /api/setup`: saves the settings, answers, then ends the server.
//!   Docker starts it again (`--restart unless-stopped`) with them.
//!
//! Once set up, the same routes stay, behind the password, to change them.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// The photo folder, inside the setup root.
    pub library: Option<PathBuf>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default = "yes")]
    pub faces: bool,
    #[serde(default = "yes")]
    pub content: bool,
}

fn yes() -> bool {
    true
}

impl Settings {
    fn file(data_dir: &Path) -> PathBuf {
        data_dir.join("settings.json")
    }

    pub fn read(data_dir: &Path) -> Self {
        std::fs::read(Self::file(data_dir))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or(Self {
                faces: true,
                content: true,
                ..Self::default()
            })
    }

    fn write(&self, data_dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(data_dir)?;
        let file = Self::file(data_dir);
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, file)
    }

    /// The photo folder, when it is set and still there.
    pub fn library(&self) -> Option<&Path> {
        self.library.as_deref().filter(|path| path.is_dir())
    }
}

pub struct Setup {
    /// Where the NAS's volumes are, e.g. `/nas`.
    pub root: PathBuf,
    pub data_dir: PathBuf,
    /// False while no photo folder is chosen.
    pub configured: bool,
}

#[derive(Deserialize)]
pub struct Browse {
    path: Option<String>,
}

/// `path` if it is a folder inside `root` (no `..`), else `None`.
fn inside(root: &Path, path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    if !path.starts_with(root)
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return None;
    }
    path.is_dir().then(|| path.to_owned())
}

/// The folders a photo folder can be: not hidden, not the NAS's own
/// (`@…`, `#recycle`, `lost+found`…), sorted by name.
fn folders(dir: &Path) -> Vec<Value> {
    let mut found: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.path().is_dir())
                .filter_map(|entry| {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let skipped = name.starts_with(['.', '@', '#', '$'])
                        || name == "lost+found"
                        || name == "Docker";
                    (!skipped).then(|| (name, entry.path()))
                })
                .collect()
        })
        .unwrap_or_default();
    found.sort_by_key(|(name, _)| name.to_lowercase());
    found
        .into_iter()
        .map(|(name, path)| json!({ "name": name, "path": path }))
        .collect()
}

pub async fn get(
    State(setup): State<Arc<Setup>>,
    Query(browse): Query<Browse>,
) -> Result<Json<Value>, StatusCode> {
    let settings = Settings::read(&setup.data_dir);
    let dir = match browse.path.as_deref() {
        Some(path) => inside(&setup.root, path).ok_or(StatusCode::NOT_FOUND)?,
        None => setup.root.clone(),
    };
    Ok(Json(json!({
        "needed": !setup.configured,
        "root": setup.root,
        "path": dir,
        "parent": (dir != setup.root).then(|| dir.parent()).flatten(),
        "folders": folders(&dir),
        "library": settings.library,
        "hasPassword": settings.password.is_some(),
        "faces": settings.faces,
        "content": settings.content,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chosen {
    library: String,
    /// `None` keeps the current one; `""` removes it.
    password: Option<String>,
    faces: bool,
    content: bool,
}

pub async fn post(
    State(setup): State<Arc<Setup>>,
    Json(chosen): Json<Chosen>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let library = inside(&setup.root, &chosen.library).ok_or((
        StatusCode::BAD_REQUEST,
        "This folder can't be found on the NAS.".to_owned(),
    ))?;
    let current = Settings::read(&setup.data_dir);
    let settings = Settings {
        library: Some(library),
        password: match chosen.password {
            None => current.password,
            Some(password) if password.is_empty() => None,
            Some(password) => Some(password),
        },
        faces: chosen.faces,
        content: chosen.content,
    };
    settings.write(&setup.data_dir).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("The settings can't be saved: {e}"),
        )
    })?;
    // Starts again with them, once this answer is on its way.
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        println!("Phototek: settings changed, restarting");
        std::process::exit(0);
    });
    Ok(Json(json!({ "restarting": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_folders_inside_the_root_can_be_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("nas");
        std::fs::create_dir_all(root.join("volume1/Photos")).unwrap();
        std::fs::create_dir_all(root.join("volume1/@appstore")).unwrap();
        std::fs::create_dir_all(dir.path().join("elsewhere")).unwrap();
        let photos = root.join("volume1/Photos");
        assert_eq!(
            inside(&root, photos.to_str().unwrap()),
            Some(photos.clone())
        );
        let up = format!("{}/../../elsewhere", photos.display());
        assert_eq!(inside(&root, &up), None);
        let other = dir.path().join("elsewhere");
        assert_eq!(inside(&root, other.to_str().unwrap()), None);
        let names: Vec<_> = folders(&root.join("volume1"))
            .iter()
            .map(|f| f["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["Photos"]);
    }

    #[test]
    fn settings_round_trip_and_default_to_faces_and_search() {
        let dir = tempfile::tempdir().unwrap();
        let fresh = Settings::read(dir.path());
        assert!(fresh.faces && fresh.content && fresh.library.is_none());
        let settings = Settings {
            library: Some(dir.path().to_owned()),
            password: Some("secret".into()),
            faces: false,
            content: true,
        };
        settings.write(dir.path()).unwrap();
        assert_eq!(Settings::read(dir.path()), settings);
        assert_eq!(settings.library(), Some(dir.path()));
    }
}
