//! Settings chosen in the browser, for the NAS packages (ASUSTOR App
//! Central): they install the server with no questions asked, so the first
//! visit asks for the photo folder and a password instead.
//!
//! The server can show several photo folders, each with its own password
//! (or none). The settings themselves have the admin password: whoever
//! knows it can add folders and change their passwords.
//!
//! On when `PHOTOTEK_SETUP` names the folder the NAS's volumes are mounted
//! in (e.g. `/nas`, holding `volume1`, `volume2`…). The settings are then in
//! `<data>/settings.json` rather than in environment variables. Until a photo
//! folder is chosen, the server serves only the interface and `/api/setup`.
//!
//! - `GET /api/setup?path=…`: whether setup is needed, the current settings
//!   (no passwords) and the folders in `path` (the volumes when absent).
//! - `POST /api/setup`: saves the settings, answers, then ends the server.
//!   Docker starts it again (`--restart unless-stopped`) with them.
//!
//! Once set up, the same routes stay, behind the admin password, to change
//! them (`POST /api/setup/login` gives a token for it).

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// A photo folder the server shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    /// In its address: `/l/<id>/`. Never changes once chosen.
    pub id: String,
    /// As shown on the home page.
    pub name: String,
    /// The folder, inside the setup root.
    pub path: PathBuf,
    /// Asked before its photos are shown; `None` for none.
    #[serde(default)]
    pub password: Option<String>,
    /// Where its index is, inside the data folder: `""` for the folder of
    /// a server from before there were several.
    #[serde(default)]
    pub data: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// The one photo folder of a server from before there were several:
    /// read once, then kept in `folders`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<PathBuf>,
    /// The admin password, for these settings.
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub folders: Vec<Folder>,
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
        let mut settings = std::fs::read(Self::file(data_dir))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or(Self {
                faces: true,
                content: true,
                ..Self::default()
            });
        // From before there were several folders: the one folder keeps its
        // index, its address (the server's own) and its password, which is
        // also the admin password.
        if let Some(path) = settings.library.take() {
            if settings.folders.is_empty() {
                let name = folder_name(&path);
                settings.folders.push(Folder {
                    id: unique_id(&name, &[]),
                    name,
                    path,
                    password: settings.password.clone(),
                    data: PathBuf::new(),
                });
            }
        }
        settings
    }

    fn write(&self, data_dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(data_dir)?;
        let file = Self::file(data_dir);
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, file)
    }

    /// The photo folders that are still there.
    pub fn present_folders(&self) -> Vec<Folder> {
        self.folders
            .iter()
            .filter(|folder| folder.path.is_dir())
            .cloned()
            .collect()
    }
}

/// A folder's last part, as its name: "Photos" for `/nas/volume1/Photos`.
pub fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Photos".to_owned())
}

/// An id for the address, from the name, unlike `taken`: "Photos de
/// famille" → "photos-de-famille", then "photos-de-famille-2"…
pub fn unique_id(name: &str, taken: &[&str]) -> String {
    let mut base = String::new();
    for c in name.to_lowercase().chars() {
        let c = match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ß' => 's',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            base.push(c);
        } else if !base.is_empty() && !base.ends_with('-') {
            base.push('-');
        }
    }
    let base = base.trim_end_matches('-');
    let base = if base.is_empty() { "photos" } else { base };
    let mut id = base.to_owned();
    let mut n = 2;
    while taken.contains(&id.as_str()) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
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
        "children": folders(&dir),
        "libraries": settings.folders.iter().map(|folder| json!({
            "id": folder.id,
            "name": folder.name,
            "path": folder.path,
            "hasPassword": folder.password.is_some(),
        })).collect::<Vec<_>>(),
        "hasPassword": settings.password.is_some(),
        "faces": settings.faces,
        "content": settings.content,
    })))
}

/// A password as sent: `None` keeps the current one, `""` removes it.
fn password_change(sent: Option<String>, current: Option<String>) -> Option<String> {
    match sent {
        None => current,
        Some(password) if password.is_empty() => None,
        Some(password) => Some(password),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChosenFolder {
    /// `None` for a folder added now.
    id: Option<String>,
    name: String,
    path: String,
    /// `None` keeps the current one; `""` removes it.
    password: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chosen {
    libraries: Vec<ChosenFolder>,
    /// The admin password. `None` keeps the current one; `""` removes it.
    password: Option<String>,
    faces: bool,
    content: bool,
}

/// The settings `chosen` makes of `current`, or why they can't be.
fn apply(root: &Path, current: &Settings, chosen: Chosen) -> Result<Settings, String> {
    if chosen.libraries.is_empty() {
        return Err("Choose at least one photo folder.".to_owned());
    }
    let mut folders: Vec<Folder> = Vec::new();
    for wanted in chosen.libraries {
        let path = inside(root, &wanted.path)
            .ok_or_else(|| format!("The folder {} can't be found on the NAS.", wanted.path))?;
        let name = match wanted.name.trim() {
            "" => folder_name(&path),
            name => name.to_owned(),
        };
        let before = wanted
            .id
            .as_deref()
            .and_then(|id| current.folders.iter().find(|folder| folder.id == id));
        let folder = match before {
            Some(before) => Folder {
                name,
                path,
                password: password_change(wanted.password, before.password.clone()),
                ..before.clone()
            },
            None => {
                // Not one of the ids in use, nor one that was (its index is
                // still in the data folder).
                let mut taken: Vec<&str> = folders.iter().map(|f| f.id.as_str()).collect();
                taken.extend(current.folders.iter().map(|f| f.id.as_str()));
                let id = unique_id(&name, &taken);
                Folder {
                    data: Path::new("libraries").join(&id),
                    id,
                    name,
                    path,
                    password: wanted.password.filter(|password| !password.is_empty()),
                }
            }
        };
        folders.push(folder);
    }
    Ok(Settings {
        library: None,
        password: password_change(chosen.password, current.password.clone()),
        folders,
        faces: chosen.faces,
        content: chosen.content,
    })
}

pub async fn post(
    State(setup): State<Arc<Setup>>,
    Json(chosen): Json<Chosen>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let current = Settings::read(&setup.data_dir);
    let settings = apply(&setup.root, &current, chosen)
        .map_err(|message| (StatusCode::BAD_REQUEST, message))?;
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
        assert!(fresh.faces && fresh.content && fresh.folders.is_empty());
        let settings = Settings {
            library: None,
            password: Some("secret".into()),
            folders: vec![Folder {
                id: "photos".into(),
                name: "Photos".into(),
                path: dir.path().to_owned(),
                password: None,
                data: PathBuf::new(),
            }],
            faces: false,
            content: true,
        };
        settings.write(dir.path()).unwrap();
        assert_eq!(Settings::read(dir.path()), settings);
        assert_eq!(settings.present_folders().len(), 1);
    }

    #[test]
    fn the_one_folder_of_older_settings_becomes_the_first() {
        let dir = tempfile::tempdir().unwrap();
        let photos = dir.path().join("MyPhoto");
        std::fs::create_dir(&photos).unwrap();
        let old =
            json!({ "library": photos, "password": "secret", "faces": true, "content": false });
        std::fs::write(dir.path().join("settings.json"), old.to_string()).unwrap();
        let settings = Settings::read(dir.path());
        assert_eq!(settings.library, None);
        assert_eq!(settings.password.as_deref(), Some("secret"));
        assert_eq!(
            settings.folders,
            [Folder {
                id: "myphoto".into(),
                name: "MyPhoto".into(),
                path: photos,
                password: Some("secret".into()),
                data: PathBuf::new(),
            }]
        );
        // Saved, it reads back the same.
        settings.write(dir.path()).unwrap();
        assert_eq!(Settings::read(dir.path()), settings);
    }

    #[test]
    fn ids_come_from_names_and_stay_unique() {
        assert_eq!(unique_id("Photos de Théo", &[]), "photos-de-theo");
        assert_eq!(unique_id("Parents", &["parents"]), "parents-2");
        assert_eq!(unique_id("Parents", &["parents", "parents-2"]), "parents-3");
        assert_eq!(unique_id("  !! ", &[]), "photos");
    }

    #[test]
    fn folders_are_added_changed_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_owned();
        for name in ["MyPhoto", "Parents", "Theo"] {
            std::fs::create_dir(root.join(name)).unwrap();
        }
        let path = |name: &str| root.join(name).to_string_lossy().into_owned();
        let current = Settings {
            password: Some("admin".into()),
            folders: vec![Folder {
                id: "myphoto".into(),
                name: "MyPhoto".into(),
                path: root.join("MyPhoto"),
                password: Some("secret".into()),
                data: PathBuf::new(),
            }],
            faces: true,
            content: true,
            ..Settings::default()
        };
        let chosen: Chosen = serde_json::from_value(json!({
            "libraries": [
                { "id": "myphoto", "name": "Mes photos", "path": path("MyPhoto") },
                { "name": "", "path": path("Parents"), "password": "mum" },
                { "name": "Théo", "path": path("Theo"), "password": "" },
            ],
            "faces": true,
            "content": false,
        }))
        .unwrap();
        let settings = apply(&root, &current, chosen).unwrap();
        assert_eq!(settings.password.as_deref(), Some("admin"));
        assert!(!settings.content);
        let [mine, parents, theo] = &settings.folders[..] else {
            panic!("three folders")
        };
        // Renamed, same id, index and password.
        assert_eq!(
            (mine.id.as_str(), mine.name.as_str()),
            ("myphoto", "Mes photos")
        );
        assert_eq!(mine.password.as_deref(), Some("secret"));
        assert_eq!(mine.data, PathBuf::new());
        assert_eq!(
            (parents.id.as_str(), parents.name.as_str()),
            ("parents", "Parents")
        );
        assert_eq!(parents.password.as_deref(), Some("mum"));
        assert_eq!(parents.data, Path::new("libraries/parents"));
        assert_eq!((theo.id.as_str(), theo.password.as_ref()), ("theo", None));

        // Removing the first: the others stay as they are.
        let chosen: Chosen = serde_json::from_value(json!({
            "libraries": [{ "id": "parents", "name": "Parents", "path": path("Parents"), "password": null }],
            "password": "",
            "faces": true,
            "content": true,
        }))
        .unwrap();
        let after = apply(&root, &settings, chosen).unwrap();
        assert_eq!(after.password, None);
        assert_eq!(after.folders, std::slice::from_ref(parents));

        let none: Chosen =
            serde_json::from_value(json!({ "libraries": [], "faces": true, "content": true }))
                .unwrap();
        assert!(apply(&root, &settings, none).is_err());
        let outside: Chosen = serde_json::from_value(json!({
            "libraries": [{ "name": "x", "path": "/etc" }], "faces": true, "content": true
        }))
        .unwrap();
        assert!(apply(&root, &settings, outside).is_err());
    }
}
