//! Phototek on a NAS. Indexes photo folders where they are stored (fast:
//! the disk is local), makes the thumbnails, finds the people and works out
//! the memories, and serves all of it over HTTP. Each folder (library) is
//! at `/l/<id>/`, and the first one also at `/`, as when there was only one:
//!
//! - `POST …/api/<command>` answers the same commands as the desktop app's
//!   Tauri commands, with the same arguments and results in JSON, so the
//!   same interface runs in a browser, on a phone or on a TV;
//! - `GET …/thumb/<grid|preview>/<fingerprint>` and `GET …/photo/<fingerprint>`
//!   serve the thumbnails and the photos and videos themselves;
//! - `POST …/api/upload` takes photos from phones, into `Phones/` (upload.rs);
//! - `GET /api/folders` lists the folders, for the home page (no password);
//! - everything else is the interface (the app's `dist` folder).
//!
//! Set up with environment variables:
//!
//! | Variable              | Meaning                                    | Default    |
//! |-----------------------|--------------------------------------------|------------|
//! | `PHOTOTEK_LIBRARY`    | The photo folder                           | `/photos`  |
//! | `PHOTOTEK_DATA`       | Index, thumbnails and face models          | `/data`    |
//! | `PHOTOTEK_WEB`        | The interface's files                      | `/web`     |
//! | `PHOTOTEK_PORT`       | The port to listen on                      | `8080`     |
//! | `PHOTOTEK_PASSWORD`   | Asked by the interface when set            | none       |
//! | `PHOTOTEK_SCAN_EVERY` | Minutes between checks for new photos: `0` only at start, `off` never | `30` |
//! | `PHOTOTEK_FACES`      | `1` to find and group faces                | off        |
//! | `PHOTOTEK_CONTENT`    | `1` to find what photos show, for search   | off        |
//! | `PHOTOTEK_SETUP`      | Where the NAS's volumes are: the folder, password, faces and search are then chosen in the browser (setup.rs) | off |
//!
//! Changes made in a browser (favourites, albums, hidden photos, names) go
//! into the library's shared logs (`.phototek/devices/`), as any device's,
//! so the desktop apps see them; the photo files are never changed.

mod access;
mod commands;
mod library;
mod media;
mod setup;
mod upload;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::http::{header, Method};
use axum::middleware;
use axum::routing::{get, post};
use axum::Router;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};

use library::{Library, Shared};
use serde_json::json;

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_owned())
}

#[tokio::main]
async fn main() {
    let library_dir = PathBuf::from(env_or("PHOTOTEK_LIBRARY", "/photos"));
    let data_dir = PathBuf::from(env_or("PHOTOTEK_DATA", "/data"));
    let web_dir = PathBuf::from(env_or("PHOTOTEK_WEB", "/web"));
    let port: u16 = env_or("PHOTOTEK_PORT", "8080").parse().unwrap_or(8080);
    let address = SocketAddr::from(([0, 0, 0, 0], port));
    let scan_every = match env_or("PHOTOTEK_SCAN_EVERY", "30").as_str() {
        "off" => None,
        minutes => Some(minutes.parse().unwrap_or(30)),
    };
    let mut faces = env_or("PHOTOTEK_FACES", "0") == "1";
    let mut content = env_or("PHOTOTEK_CONTENT", "0") == "1";
    let password = std::env::var("PHOTOTEK_PASSWORD")
        .ok()
        .filter(|value| !value.is_empty());

    // Settings chosen in the browser instead (NAS packages).
    let setup = std::env::var("PHOTOTEK_SETUP")
        .ok()
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    // The folders: from the settings chosen in the browser, or the one of
    // PHOTOTEK_LIBRARY.
    let mut admin_password = None;
    let folders = match &setup {
        None => vec![setup::Folder {
            id: setup::unique_id(&setup::folder_name(&library_dir), &[]),
            name: setup::folder_name(&library_dir),
            path: library_dir.clone(),
            password: password.clone(),
            data: PathBuf::new(),
        }],
        Some(root) => {
            let settings = setup::Settings::read(&data_dir);
            let folders = settings.present_folders();
            if folders.is_empty() {
                println!("Phototek: no photo folder yet, setup on http://{address}");
                let setup = Arc::new(setup::Setup {
                    root: root.clone(),
                    data_dir,
                    configured: false,
                });
                let index = web_dir.join("index.html");
                let app = Router::new()
                    .route("/api/setup", get(setup::get).post(setup::post))
                    .route(
                        "/api/folders",
                        get(|| async { axum::Json(json!({ "needed": true, "folders": [] })) }),
                    )
                    .with_state(setup)
                    .fallback_service(
                        ServeDir::new(&web_dir).not_found_service(ServeFile::new(index)),
                    );
                serve(address, app).await;
                return;
            }
            faces = settings.faces;
            content = settings.content;
            admin_password = settings.password.clone().filter(|value| !value.is_empty());
            folders
        }
    };

    let shared = match Shared::new(data_dir.clone(), faces, content) {
        Ok(shared) => Arc::new(shared),
        Err(e) => {
            eprintln!("phototek-server: {e}");
            std::process::exit(1);
        }
    };
    let mut libraries = Vec::new();
    for folder in &folders {
        let library_data = data_dir.join(&folder.data);
        match Library::open(
            folder.id.clone(),
            folder.name.clone(),
            folder.path.clone(),
            library_data.clone(),
            shared.clone(),
        ) {
            Ok(library) => {
                let password = folder.password.clone().filter(|value| !value.is_empty());
                let access = Arc::new(access::Access::new(password, &library_data));
                libraries.push((Arc::new(library), access));
            }
            Err(e) => eprintln!("phototek-server: {}: {e}", folder.name),
        }
    }
    if libraries.is_empty() {
        eprintln!("phototek-server: no photo folder can be opened");
        std::process::exit(1);
    }
    library::start_scans(
        libraries.iter().map(|(l, _)| l.clone()).collect(),
        scan_every,
    );

    // The home page's list: names and whether a password is asked, nothing else.
    let listed = Arc::new(json!({
        "needed": false,
        "folders": libraries.iter().map(|(library, access)| json!({
            "id": library.id(),
            "name": library.name(),
            "locked": access.locked(),
        })).collect::<Vec<_>>(),
    }));

    let index = web_dir.join("index.html");
    let (first, first_access) = libraries[0].clone();
    // The first folder at the server's own address too: the apps connected
    // before there were several folders keep working.
    let first_routes = library_routes(first.clone(), first_access);
    // GET is the home page's list; POST is the library's own `folders`
    // command (its subfolders), which this route would otherwise refuse.
    let mut app = Router::new().route(
        "/api/folders",
        get(move || {
            let listed = listed.clone();
            async move { axum::Json((*listed).clone()) }
        })
        .post_service(first_routes.clone()),
    );
    for (library, access) in &libraries {
        app = app.nest(
            &format!("/l/{}", library.id()),
            library_routes(library.clone(), access.clone()),
        );
    }
    app = app.merge(first_routes);
    if let Some(root) = setup {
        let setup = Arc::new(setup::Setup {
            root,
            data_dir: data_dir.clone(),
            configured: true,
        });
        let admin = Arc::new(access::Access::new(admin_password, &data_dir.join("admin")));
        app = app.merge(
            Router::new()
                .route("/api/setup", get(setup::get).post(setup::post))
                .with_state(setup)
                .layer(middleware::from_fn_with_state(
                    admin.clone(),
                    access::require,
                ))
                .merge(
                    Router::new()
                        .route("/api/setup/login", post(access::login))
                        .with_state(admin),
                ),
        );
    }
    let app = app
        // The interface itself needs no password: it asks for it.
        .fallback_service(ServeDir::new(&web_dir).not_found_service(ServeFile::new(index)))
        // The apps (desktop, mobile) call from their own origin; outside the
        // password check, which preflight requests can't pass.
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods([Method::GET, Method::POST])
                .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::RANGE]),
        );

    for (library, _) in &libraries {
        println!(
            "Phototek: {} ({} photos) on http://{address}/l/{}/",
            library.name(),
            library.photo_count(),
            library.id()
        );
    }
    println!("Phototek: {} on http://{address}", first.name());
    serve(address, app).await;
}

/// The routes of one library, behind its password (its login aside).
fn library_routes(library: Arc<Library>, access: Arc<access::Access>) -> Router {
    Router::new()
        .route("/api/events", get(events))
        // Photos and videos from phones: no size limit on these.
        .route(
            "/api/upload",
            post(upload::upload).layer(axum::extract::DefaultBodyLimit::disable()),
        )
        .route("/api/{command}", post(commands::handle))
        .route("/thumb/{size}/{fingerprint}", get(media::thumb))
        .route("/photo/{fingerprint}", get(media::photo))
        .with_state(library)
        .layer(middleware::from_fn_with_state(
            access.clone(),
            access::require,
        ))
        .merge(
            Router::new()
                .route("/api/login", post(access::login))
                .with_state(access),
        )
}

async fn serve(address: SocketAddr, app: Router) {
    let listener = match tokio::net::TcpListener::bind(address).await {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("phototek-server: can't listen on {address}: {e}");
            std::process::exit(1);
        }
    };
    let shutdown = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await
    {
        eprintln!("phototek-server: {e}");
    }
}

/// `GET /api/events`: the events the desktop app gets from Tauri (scan
/// progress, new photos, changes from other devices), as server-sent events
/// named like the Tauri events, with the payload as JSON.
async fn events(
    axum::extract::State(library): axum::extract::State<Arc<Library>>,
) -> axum::response::sse::Sse<
    impl tokio_stream::Stream<Item = Result<axum::response::sse::Event, std::convert::Infallible>>,
> {
    use axum::response::sse::{Event, KeepAlive, Sse};
    use tokio_stream::StreamExt;
    let stream =
        tokio_stream::wrappers::BroadcastStream::new(library.subscribe()).filter_map(|message| {
            // A listener too slow to keep up just misses some progress.
            let (name, payload) = message.ok()?;
            Some(Ok(Event::default().event(name).data(payload.to_string())))
        });
    Sse::new(stream).keep_alive(KeepAlive::default())
}
