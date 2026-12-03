//! The libraries (photo folders) the server serves: where their indexes
//! and thumbnails are, and the background scans that keep them up to date.
//! What they have in common (the thumbnail cache, the face and search
//! models, the scan thread) is in [`Shared`].

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{json, Value};
use tokio::sync::broadcast;

use phototek_core::org::OrgPaths;
use phototek_core::thumbs::ThumbCache;
use phototek_core::{clip, collections, db, faces, indexer, org, people, quality, similar, thumbs};

/// What the libraries of the server share.
pub struct Shared {
    /// The data folder: thumbnails and models.
    dir: PathBuf,
    /// Thumbnails are named by content: a photo in two folders has one.
    thumbs: ThumbCache,
    /// The server's id in the libraries' shared logs.
    device: String,
    /// Whether faces are searched (`PHOTOTEK_FACES=1`).
    faces: bool,
    face_finder: Mutex<Option<Arc<faces::FaceFinder>>>,
    /// Whether what photos show is found, for search (`PHOTOTEK_CONTENT=1`).
    content: bool,
    content_model: Mutex<Option<Arc<clip::ContentModel>>>,
    /// Limits on-demand image decoding (thumbnails and converted originals).
    on_demand: Limiter,
    /// Wakes the scan thread when a library asks for a scan.
    wake: (Mutex<()>, Condvar),
}

impl Shared {
    pub fn new(dir: PathBuf, faces: bool, content: bool) -> Result<Self, String> {
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("can't create {}: {e}", dir.display()))?;
        let device = org::device_id(&dir).map_err(|e| e.to_string())?;
        Ok(Self {
            thumbs: ThumbCache::new(&dir),
            dir,
            device,
            faces,
            face_finder: Mutex::new(None),
            content,
            content_model: Mutex::new(None),
            on_demand: Limiter::new(
                std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2)),
            ),
            wake: (Mutex::new(()), Condvar::new()),
        })
    }

    /// The face models, loaded the first time (and downloaded if needed).
    fn face_finder(&self) -> Option<Arc<faces::FaceFinder>> {
        if !self.faces {
            return None;
        }
        let mut slot = self.face_finder.lock().unwrap();
        if slot.is_none() {
            if !faces::models_present(&self.dir) {
                println!("Downloading the face models…");
                if let Err(e) = faces::download_models(&self.dir, &|_| {}) {
                    eprintln!("Couldn't download the face models: {e}");
                    return None;
                }
            }
            *slot = faces::FaceFinder::load(&self.dir).ok().map(Arc::new);
        }
        slot.clone()
    }

    /// The search-by-content model, loaded the first time (and downloaded
    /// if needed).
    fn content_model(&self) -> Option<Arc<clip::ContentModel>> {
        if !self.content {
            return None;
        }
        let mut slot = self.content_model.lock().unwrap();
        if slot.is_none() {
            if !clip::model_present(&self.dir) {
                println!("Downloading the search model…");
                if let Err(e) = clip::download_model(&self.dir, &|_| {}) {
                    eprintln!("Couldn't download the search model: {e}");
                    return None;
                }
            }
            *slot = clip::ContentModel::load(&self.dir).ok().map(Arc::new);
        }
        slot.clone()
    }
}

pub struct Library {
    /// In its address, `/l/<id>/`.
    id: String,
    name: String,
    root: PathBuf,
    /// Its own data: the index and the server's log while the folder is
    /// read-only.
    data_dir: PathBuf,
    shared: Arc<Shared>,
    scanning: AtomicBool,
    /// Set to ask for a scan now.
    wanted: AtomicBool,
    /// The events the interface hears (as the desktop app's Tauri events),
    /// sent to every open `/api/events` stream: `(event name, payload)`.
    events: broadcast::Sender<(String, Value)>,
    /// The home page's memories, trips and people, kept while the index is
    /// unchanged: a NAS takes seconds to work them out on a large library.
    collections: Mutex<Option<CachedCollections>>,
}

/// The index's files (size, modified), which any write changes.
type IndexStamp = Vec<Option<(u64, SystemTime)>>;

struct CachedCollections {
    stamp: IndexStamp,
    today: i64,
    value: Arc<Value>,
}

impl Library {
    pub fn open(
        id: String,
        name: String,
        root: PathBuf,
        data_dir: PathBuf,
        shared: Arc<Shared>,
    ) -> Result<Self, String> {
        if !root.is_dir() {
            return Err(format!(
                "the photo folder {} can't be found (set PHOTOTEK_LIBRARY)",
                root.display()
            ));
        }
        std::fs::create_dir_all(&data_dir)
            .map_err(|e| format!("can't create {}: {e}", data_dir.display()))?;
        // Creates the library's `.phototek` folder the first time, unless
        // the folder is read-only.
        org::read_or_create_meta(&root).map_err(|e| e.to_string())?;
        let library = Self {
            id,
            name,
            root,
            data_dir,
            shared,
            scanning: AtomicBool::new(false),
            wanted: AtomicBool::new(false),
            events: broadcast::channel(64).0,
            collections: Mutex::new(None),
        };
        // Makes the index if there is none yet.
        library.index()?;
        Ok(library)
    }

    /// A library alone on its server, without faces or search.
    #[cfg(test)]
    pub fn for_test(root: &Path, data_dir: &Path) -> Self {
        let shared = Arc::new(Shared::new(data_dir.to_owned(), false, false).unwrap());
        Self::open(
            "photos".into(),
            "Photos".into(),
            root.to_owned(),
            data_dir.to_owned(),
            shared,
        )
        .unwrap()
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn thumbs(&self) -> &ThumbCache {
        &self.shared.thumbs
    }

    pub fn name(&self) -> String {
        self.name.clone()
    }

    pub fn index_path(&self) -> PathBuf {
        self.data_dir.join("index.db")
    }

    /// Opens the index for a query.
    pub fn index(&self) -> Result<rusqlite::Connection, String> {
        db::open(&self.index_path()).map_err(|e| e.to_string())
    }

    /// The home page's collections for `today`, worked out again only when
    /// the index (or its faces or search parts) changed since the last time.
    pub fn collections(&self, today: i64) -> Result<Arc<Value>, String> {
        let stamp = self.index_stamp();
        if let Some(cached) = self.collections.lock().unwrap().as_ref() {
            if cached.today == today && cached.stamp == stamp {
                return Ok(cached.value.clone());
            }
        }
        let found = collections::collections(&self.index()?, today).map_err(|e| e.to_string())?;
        let value = Arc::new(serde_json::to_value(found).map_err(|e| e.to_string())?);
        *self.collections.lock().unwrap() = Some(CachedCollections {
            stamp,
            today,
            value: value.clone(),
        });
        Ok(value)
    }

    /// Each write to the index lands in one of these files (SQLite's write-
    /// ahead log, then the database itself), changing its size or time.
    fn index_stamp(&self) -> IndexStamp {
        ["index.db", "faces.db", "content.db"]
            .iter()
            .flat_map(|name| [name.to_string(), format!("{name}-wal")])
            .map(|name| {
                let meta = std::fs::metadata(self.data_dir.join(name)).ok()?;
                Some((meta.len(), meta.modified().ok()?))
            })
            .collect()
    }

    pub fn photo_count(&self) -> u64 {
        self.index()
            .ok()
            .and_then(|conn| db::count(&conn).ok())
            .unwrap_or(0)
    }

    pub fn scanning(&self) -> bool {
        self.scanning.load(Ordering::Relaxed)
    }

    pub fn faces_enabled(&self) -> bool {
        self.shared.faces && faces::models_present(&self.shared.dir)
    }

    pub fn content_enabled(&self) -> bool {
        self.shared.content && clip::model_present(&self.shared.dir)
    }

    /// Asks for a scan as soon as the current one (if any) is over.
    pub fn request_scan(&self) {
        let (lock, wake) = &self.shared.wake;
        let _guard = lock.lock().unwrap();
        self.wanted.store(true, Ordering::SeqCst);
        wake.notify_one();
    }

    /// Where the organization logs are: the library's shared one, and the
    /// server's own while the library is read-only.
    pub fn org_paths(&self) -> OrgPaths {
        OrgPaths::new(&self.root, &self.data_dir.join("local-log"))
    }

    /// True when the server can write its log into the library, so that its
    /// changes reach the desktop apps (false with a read-only mount: they
    /// then stay on the server).
    pub fn writable(&self) -> bool {
        self.org_paths().shared_is_writable(&self.shared.device)
    }

    /// Records changes (favourites, albums, names…) as this device, like the
    /// desktop apps do. The photo files themselves are never touched.
    pub fn record(&self, conn: &mut rusqlite::Connection, ops: Vec<org::Op>) -> Result<(), String> {
        org::record(
            conn,
            &self.org_paths(),
            &self.shared.device,
            self.writable(),
            ops,
        )
        .map_err(|e| e.to_string())
    }

    /// Reads the changes the other devices made since the last time.
    pub fn sync(&self, conn: &mut rusqlite::Connection) -> Result<bool, String> {
        org::sync(
            conn,
            &self.org_paths(),
            &self.shared.device,
            self.writable(),
        )
        .map(|read| read > 0)
        .map_err(|e| e.to_string())
    }

    /// Listens to the events, for one `/api/events` stream.
    pub fn subscribe(&self) -> broadcast::Receiver<(String, Value)> {
        self.events.subscribe()
    }

    /// Sends a scan event, as the desktop app's `index-event`.
    fn index_event(&self, state: &str, mut fields: Value) {
        fields["state"] = json!(state);
        fields["libraryPath"] = json!(self.root.to_string_lossy());
        // Nobody listening is fine.
        let _ = self.events.send(("index-event".into(), fields));
    }

    /// Lets at most a few decodings run at a time.
    pub fn decoding(&self) -> Permit<'_> {
        self.shared.on_demand.acquire()
    }

    /// Merges the organization logs, indexes the folder, makes the missing
    /// thumbnails, then finds similar shots, measures sharpness and exposure, (if switched on) faces and
    /// what the photos show.
    fn scan(&self) -> Result<(), indexer::ScanError> {
        let cancel = AtomicBool::new(false);
        // Progress, a few times a second at most.
        let last = Mutex::new(Instant::now() - Duration::from_secs(1));
        let progress = |progress: indexer::Progress| {
            let mut last = last.lock().unwrap();
            if last.elapsed() >= Duration::from_millis(300) {
                *last = Instant::now();
                self.index_event("running", json!({ "progress": progress }));
            }
        };
        let mut conn = db::open(&self.index_path())?;
        let writable = self.writable();
        self.index_event("online", json!({ "writable": writable }));
        if org::sync(&mut conn, &self.org_paths(), &self.shared.device, writable)? > 0 {
            self.index_event("synced", json!({}));
        }
        let summary = indexer::scan_with(
            &self.root,
            &mut conn,
            indexer::Mode::Changes,
            &cancel,
            &progress,
        )?;
        self.index_event("indexed", json!({ "summary": summary }));
        let cache = &self.shared.thumbs;
        let made = thumbs::generate_missing(&self.root, &mut conn, cache, &cancel, &progress)?;
        if made.undecodable > 0 {
            db::pair_parts(&mut conn)?;
        }
        similar::hash_pending(&mut conn, cache, &cancel, &progress)?;
        quality::measure_pending(&mut conn, cache, &cancel, &progress)?;
        if let Some(finder) = self.shared.face_finder() {
            let searched = people::find_faces(&mut conn, cache, &finder, &cancel, &progress)?;
            if people::group_faces(&mut conn)? > 0 || searched > 0 {
                self.index_event("synced", json!({}));
            }
        }
        if let Some(model) = self.shared.content_model() {
            clip::embed_pending(&mut conn, cache, &model, &cancel, &progress)?;
        }
        self.index_event(
            "finished",
            json!({ "summary": summary, "thumbnails": made }),
        );
        println!(
            "Scan of {} done: {} photos ({} new, {} changed, {} removed).",
            self.name,
            db::count(&conn).unwrap_or(0),
            summary.added,
            summary.updated,
            summary.removed
        );
        // Worked out again now rather than when someone next opens the home
        // page, for the day it was last asked for.
        let today = self.collections.lock().unwrap().as_ref().map(|c| c.today);
        if let Some(today) = today {
            if let Err(e) = self.collections(today) {
                eprintln!("Collections of {} failed: {e}", self.name);
            }
        }
        Ok(())
    }
}

/// Scans every library at start, then every `minutes` (never if 0), and
/// each one whenever it asks. With `None`, only when asked. One scan at a
/// time: a NAS has few cores.
pub fn start_scans(libraries: Vec<Arc<Library>>, minutes: Option<u64>) {
    let Some(first) = libraries.first() else {
        return;
    };
    let shared = first.shared.clone();
    if minutes.is_some() {
        for library in &libraries {
            library.wanted.store(true, Ordering::SeqCst);
        }
    }
    let minutes = minutes.unwrap_or(0);
    std::thread::spawn(move || {
        let mut last_round = Instant::now();
        loop {
            {
                let (lock, wake) = &shared.wake;
                let mut guard = lock.lock().unwrap();
                loop {
                    if libraries.iter().any(|l| l.wanted.load(Ordering::SeqCst)) {
                        break;
                    }
                    if minutes == 0 {
                        guard = wake.wait(guard).unwrap();
                        continue;
                    }
                    let period = Duration::from_secs(minutes * 60);
                    let left = period.saturating_sub(last_round.elapsed());
                    if left.is_zero() {
                        for library in &libraries {
                            library.wanted.store(true, Ordering::SeqCst);
                        }
                        last_round = Instant::now();
                        break;
                    }
                    guard = wake.wait_timeout(guard, left).unwrap().0;
                }
            }
            for library in &libraries {
                if !library.wanted.swap(false, Ordering::SeqCst) {
                    continue;
                }
                library.scanning.store(true, Ordering::Relaxed);
                if let Err(e) = library.scan() {
                    eprintln!("Scan of {} failed: {e}", library.name);
                    library.index_event("failed", json!({ "message": e.to_string() }));
                }
                library.scanning.store(false, Ordering::Relaxed);
            }
        }
    });
}

/// Lets at most `permits` threads through at a time.
struct Limiter {
    available: Mutex<usize>,
    freed: Condvar,
}

pub struct Permit<'a>(&'a Limiter);

impl Limiter {
    fn new(permits: usize) -> Self {
        Self {
            available: Mutex::new(permits),
            freed: Condvar::new(),
        }
    }

    fn acquire(&self) -> Permit<'_> {
        let mut available = self.available.lock().unwrap();
        while *available == 0 {
            available = self.freed.wait(available).unwrap();
        }
        *available -= 1;
        Permit(self)
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        *self.0.available.lock().unwrap() += 1;
        self.0.freed.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collections_are_kept_until_the_index_changes() {
        let photos = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let library = Library::for_test(photos.path(), data.path());
        let first = library.collections(20_000).unwrap();
        assert!(Arc::ptr_eq(&first, &library.collections(20_000).unwrap()));
        // Another day is worked out again.
        assert!(!Arc::ptr_eq(&first, &library.collections(20_001).unwrap()));
        let again = library.collections(20_001).unwrap();
        // So is a changed index.
        std::thread::sleep(Duration::from_millis(20));
        library
            .index()
            .unwrap()
            .execute_batch("CREATE TABLE touched (x); DROP TABLE touched;")
            .unwrap();
        assert!(!Arc::ptr_eq(&again, &library.collections(20_001).unwrap()));
    }
}
