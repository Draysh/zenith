//! The clip library for the screens: listing, the games' shelves, and what
//! can be done to a clip or to many at once (favourite, tag, rename, move
//! to another game, copy, trash and take that back). Where several clips
//! are meant, their ids come as a JSON array.

use zenith_core::config::Config;
use zenith_core::games::steam;
use zenith_core::library::{self as lib, Clip, Filter, Order};
use zenith_core::paths;
use cxx_qt::Threading;
use cxx_qt_lib::QString;
use serde_json::{Value, json};
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qqmlapplicationengine.h");
        type QQmlApplicationEngine = cxx_qt_lib::QQmlApplicationEngine;
        include!("zenith/cpp/backdrop.h");
        #[namespace = "cct"]
        #[cxx_name = "registerBackdrop"]
        fn register_backdrop(engine: Pin<&mut QQmlApplicationEngine>);

        include!("zenith/cpp/helpers.h");
        #[namespace = "cct"]
        #[cxx_name = "useOpenGl"]
        fn use_opengl();
        #[namespace = "cct"]
        #[cxx_name = "keepLog"]
        fn keep_log(path: &QString) -> bool;
        #[namespace = "cct"]
        #[cxx_name = "ownFrame"]
        fn own_frame();
        #[namespace = "cct"]
        #[cxx_name = "watchSizing"]
        fn watch_sizing();
        #[namespace = "cct"]
        #[cxx_name = "copyFiles"]
        fn copy_files(paths: &QString);
        #[namespace = "cct"]
        #[cxx_name = "moveToTrash"]
        fn move_to_trash(path: &QString) -> bool;
        #[namespace = "cct"]
        #[cxx_name = "fileUrl"]
        fn file_url_of(path: &QString) -> QString;
        #[namespace = "cct"]
        #[cxx_name = "localPath"]
        fn local_path_of(url: &QString) -> QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type Library = super::LibraryRust;

        /// The clips matching `{game?, favorites?, tag?, search?, sort?}`,
        /// as a JSON array. `sort` is `newest`, `oldest`, `longest`,
        /// `shortest`, `largest` or `smallest`.
        #[qinvokable]
        fn clips(self: &Library, filter: &QString) -> QString;
        #[qinvokable]
        fn list_async(self: Pin<&mut Library>, filter: &QString, serial: i32);
        #[qsignal]
        fn listed(self: Pin<&mut Library>, serial: i32, clips: QString);
        #[qinvokable]
        fn open_clip(self: Pin<&mut Library>, path: &QString);
        #[qsignal]
        fn clip_opened(self: Pin<&mut Library>, path: QString, entry: QString, problem: QString);
        /// The games that have clips, as a JSON array.
        #[qinvokable]
        fn shelves(self: &Library) -> QString;
        /// The box picture of a game, or "" where there is none.
        #[qinvokable]
        fn cover_of(self: &Library, game: &QString) -> QString;
        /// The latest play sessions as a JSON array, the newest first:
        /// `{ game, started, ended, span, clips }`, with a session's clips
        /// in the order they happened.
        #[qinvokable]
        fn sessions(self: &Library) -> QString;
        /// The tags in use and how many clips have each, as a JSON array.
        #[qinvokable]
        fn tags(self: &Library) -> QString;
        /// Bring the index in line with the clip folder. Returns how many
        /// clips were added or removed. This waits for the folder to be
        /// read; `rescanStart` does the same without holding the window up.
        #[qinvokable]
        fn rescan(self: &Library) -> i32;
        /// As `rescan`, on another thread: `rescanFinished` says how many
        /// clips changed. One at a time; a second ask while one runs is dropped.
        #[qinvokable]
        fn rescan_start(self: Pin<&mut Library>);
        /// As rescanStart, skipping unchanged folders between periodic scans.
        #[qinvokable]
        fn poll_folders(self: Pin<&mut Library>);
        #[qsignal]
        fn rescan_finished(self: Pin<&mut Library>, changed: i32);
        #[qinvokable]
        fn copy_originals(self: &Library, ids: &QString, approval: &QString, edited_in_preview: bool) -> QString;
        #[qinvokable]
        fn data_version(self: &Library) -> i64;
        #[qinvokable]
        fn restore_previous(self: &Library, id: i64, previous: i64) -> QString;
        #[qinvokable]
        fn set_details(self: &Library, before: &QString, title: &QString, tags: &QString, notes: &QString, with_file: bool) -> QString;
        #[qinvokable]
        fn set_favorite(self: &Library, id: i64, favorite: bool) -> QString;
        #[qinvokable]
        fn set_favorites(self: &Library, ids: &QString, favorite: bool) -> QString;
        #[qinvokable]
        fn rename(self: &Library, id: i64, title: &QString) -> QString;
        /// Name a clip and give its file the same name. An error message,
        /// empty when it worked.
        #[qinvokable]
        fn rename_with_file(self: &Library, id: i64, title: &QString) -> QString;
        /// A clip's tags, as typed: `ace, clutch`.
        #[qinvokable]
        fn set_tags(self: &Library, id: i64, tags: &QString) -> QString;
        /// Give several clips the tags typed, beside the ones they have.
        #[qinvokable]
        fn add_tags(self: &Library, ids: &QString, tags: &QString) -> QString;
        #[qinvokable]
        fn set_notes(self: &Library, id: i64, notes: &QString) -> QString;
        /// Apply the same folder normalization as the move itself.
        #[qinvokable]
        fn game_folder_name(self: &Library, game: &QString) -> QString;
        /// Move clips, with their files, to another game. An error
        /// message, empty when every one of them moved.
        #[qinvokable]
        fn move_to_game(self: &Library, ids: &QString, game: &QString) -> QString;
        /// Take clips out of the library. Their files stay where they are
        /// until `finishTrash`, so `undoTrash` can bring the clips back.
        /// The clips of an earlier `trash` are finished first. Returns how
        /// many were taken out.
        #[qinvokable]
        fn trash(self: Pin<&mut Library>, ids: &QString) -> i32;
        /// Bring back the clips of the last `trash`. Returns how many.
        #[qinvokable]
        fn undo_trash(self: &Library) -> i32;
        /// Move the files of the last `trash` to the system's trash, on
        /// another thread. `trashed` follows only when some could not be
        /// moved: those clips are back in the library.
        #[qinvokable]
        fn finish_trash(self: Pin<&mut Library>);
        /// Leave the durable batch with an independent worker on close.
        #[qinvokable]
        fn handoff_trash(self: &Library);
        /// As `finishTrash`, for clips a window that was closed in a hurry
        /// left behind.
        #[qinvokable]
        fn finish_old_trash(self: Pin<&mut Library>);
        #[qsignal]
        fn trashed(self: Pin<&mut Library>, kept: i32, problem: QString);
        /// Put clips' files on the clipboard, to paste into a chat. One
        /// path to a line.
        #[qinvokable]
        fn copy_to_clipboard(self: &Library, paths: &QString);
        /// Add videos made elsewhere to the library, under `game`: copies
        /// of them, in the clip folder. `files` is one path or `file://`
        /// address to a line; a folder brings every video in it.
        /// `imported` follows.
        #[qinvokable]
        fn import_files(self: Pin<&mut Library>, files: &QString, game: &QString);
        #[qsignal]
        fn imported(self: Pin<&mut Library>, added: i32, problem: QString);
        /// The clip folder.
        #[qinvokable]
        fn folder(self: &Library) -> QString;
        /// A file's or folder's path as a `file://` address, and back.
        #[qinvokable]
        fn file_url(self: &Library, path: &QString) -> QString;
        #[qinvokable]
        fn local_path(self: &Library, url: &QString) -> QString;
    }

    impl cxx_qt::Threading for Library {}
}

pub use ffi::{keep_log, own_frame, register_backdrop, use_opengl, watch_sizing};

#[derive(Default)]
pub struct LibraryRust {
    db: OnceCell<lib::Library>,
    steam_roots: OnceCell<Vec<PathBuf>>,
    /// Each game's cover, looked up once: finding it reads Steam's files.
    covers: RefCell<HashMap<String, Option<String>>>,
    scanning: Arc<AtomicBool>,
    // Requests received while reading are coalesced to the most recent filter.
    listing: Arc<Mutex<Option<(i32, String)>>>,
    feed: Arc<Mutex<Option<(i32, String)>>>,
    /// The library as the threads that read the clip folder have it: one
    /// connection for all of them, opened by the first. It remembers which
    /// files could not be read as videos, so a broken one in the folder is
    /// looked into once and not at every look at the folder.
    scanner: Arc<Mutex<Option<lib::Library>>>,
    /// The clips of the last `trash`, while taking it back is still offered.
    undoable: RefCell<Option<i64>>,
}

fn open_db() -> Option<lib::Library> {
    lib::Library::open(&paths::data_dir().join("library.db")).inspect_err(|e| eprintln!("zenith-clips: {e}")).ok()
}

fn rescan_now(db: &lib::Library, poll: bool) -> i32 {
    let dir = clip_dir();
    let result = if poll { db.rescan_if_due(&dir, lib::probe) } else { db.rescan(&dir, lib::probe) };
    match result {
        Ok(changes) => (changes.added + changes.removed + changes.moved) as i32,
        Err(e) => {
            eprintln!("zenith-clips: {e}");
            0
        }
    }
}

/// Read the clip folder with the threads' shared library (see `scanner`),
/// opening it when this is the first to want it.
fn rescan_shared(scanner: &Mutex<Option<lib::Library>>, poll: bool) -> i32 {
    // Whoever held it last only read the folder with it.
    let mut held = scanner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if held.is_none() {
        *held = open_db();
    }
    held.as_ref().map_or(0, |db| rescan_now(db, poll))
}

fn clip_dir() -> PathBuf {
    Config::load_usable(&paths::config_file()).library.dir
}

impl LibraryRust {
    fn db(&self) -> Option<&lib::Library> {
        if self.db.get().is_none() { let _ = self.db.set(open_db()?); }
        self.db.get()
    }

    /// A game's cover, from Steam's files, when it is a Steam game.
    fn write(&self, action: impl FnOnce(&lib::Library) -> Result<(), lib::LibraryError>) -> QString {
        let Some(db) = self.db() else { return QString::from("The library could not be opened.") };
        match action(db) {
            Ok(()) => QString::default(),
            Err(e) => QString::from(&format!("Changes were not saved. {e}")),
        }
    }

    fn cover(&self, game: &str) -> Option<String> {
        if let Some(known) = self.covers.borrow().get(game) {
            return known.clone();
        }
        let found = self.find_cover(game);
        self.covers.borrow_mut().insert(game.to_string(), found.clone());
        found
    }

    fn find_cover(&self, game: &str) -> Option<String> {
        let roots = self.steam_roots.get_or_init(|| {
            steam::roots(&paths::home())
        });
        let appid = steam::appid_by_name(game, roots)?;
        steam::cover(appid, roots).map(|p| p.to_string_lossy().into_owned())
    }
}

/// The ids in a JSON array; none when it is not one.
fn ids(text: &QString) -> Vec<i64> {
    serde_json::from_str(&text.to_string()).unwrap_or_default()
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Only settle a file if the lease and its identity are still current.
fn settle_trash(db: &lib::Library, batch: Option<i64>) -> (i32, String) {
    let lease = now_ms();
    let clips = match db.claim_trash(batch, lease) {
        Ok(clips) => clips,
        Err(e) => return (1, e.to_string()),
    };
    let mut kept = 0;
    let mut problem = String::new();
    // Cache keys include file metadata. Capture them only after the
    // identity check, before dispatch, and purge only confirmed removals.
    let mut removed = std::collections::HashSet::new();
    for group in clips.chunks(100) {
        let paths: Vec<_> = group.iter().filter(|c| db.claimed_file(c, lease).unwrap_or(false))
            .map(|c| c.path.as_path()).collect();
        let mut keys: std::collections::HashMap<_, _> = paths.iter().map(|&path| (path, zenith_core::media::cache_key(path))).collect();
        if !paths.is_empty() && let Err(e) = to_trash(&paths) { problem = e; }
        for c in group {
            let key = keys.remove(c.path.as_path()).filter(|_| matches!(c.path.try_exists(), Ok(false)));
            if let Err(e) = db.finish_claim(c.id, lease, key.is_some()) { problem = e.to_string(); }
            if let Some(key) = key { removed.insert(key); } else { kept += 1; }
        }
    }
    if let Err(e) = zenith_core::media::Cache::new(zenith_core::paths::cache_dir()).forget_previews(&removed) {
        eprintln!("zenith-clips: could not remove cached previews: {e}");
    }
    (kept, if kept == 0 { String::new() } else { problem })
}

/// A closing window need not wait for a disk or keep Qt alive. The helper
/// can only settle expired batches, even when invoked by a different user
/// action. A failed launch leaves the row for periodic startup recovery.
pub fn recover_trash_after_close() {
    std::thread::sleep(std::time::Duration::from_secs(11));
    if let Some(db) = open_db() {
        let (kept, why) = settle_trash(&db, None);
        if kept > 0 { eprintln!("Zenith kept {kept} clips. {why}"); }
    }
}

/// `gio trash` puts files where the file manager's trash is, so they can
/// be restored. A hundred at a time: one program started, not one each.
#[cfg(not(windows))]
fn to_trash(paths: &[&std::path::Path]) -> Result<(), String> {
    let mut problem = None;
    for some in paths.chunks(100) {
        match zenith_core::media::output_within(
            std::process::Command::new("gio").arg("trash").args(some),
            std::time::Duration::from_secs(60),
        ) {
            Ok(out) if out.status.success() => {}
            Ok(out) => problem = String::from_utf8_lossy(&out.stderr).lines().next().map(|l| l.trim().to_string()),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => problem = Some(e.to_string()),
            // No `gio` here: Qt knows where the trash is too.
            Err(e) => {
                if !some.iter().all(|path| ffi::move_to_trash(&QString::from(&*path.to_string_lossy()))) {
                    problem = Some(format!("The trash could not be used: {e}"));
                }
            }
        }
    }
    problem.map_or(Ok(()), Err)
}

/// On Windows the trash is the Recycle Bin, which Qt moves files to.
#[cfg(windows)]
fn to_trash(paths: &[&std::path::Path]) -> Result<(), String> {
    let all = paths.iter().fold(true, |ok, path| ffi::move_to_trash(&QString::from(&*path.to_string_lossy())) && ok);
    if all { Ok(()) } else { Err("The file could not be moved to the Recycle Bin.".into()) }
}

/// Copy dropped videos (and the videos in dropped folders) into the clip
/// folder under `game`. Returns how many came in, and what went wrong with
/// the first that did not.
fn import_now(files: &[PathBuf], game: &str) -> (i32, String) {
    let dir = clip_dir();
    let Some(db) = open_db() else { return (0, "The library could not be opened.".into()) };
    if let Err(e) = db.prepare_root(&dir) { return (0, e.to_string()); }
    let videos = files.iter().flat_map(|f| if f.is_dir() { lib::files(f) } else { vec![f.clone()] });
    let (mut added, mut problem) = (0, String::new());
    for video in videos {
        match db.import(&dir, game, &video) {
            Ok(_) => added += 1,
            Err(e) if problem.is_empty() => problem = e.to_string(),
            Err(_) => {}
        }
    }
    (added, problem)
}

/// How many of `count` clips something went wrong with, and the first reason.
fn some_failed(failed: usize, count: usize, what: &str, why: &str) -> String {
    match (failed, count) {
        (0, _) => String::new(),
        (1, 1) => format!("The clip could not be {what}: {why}"),
        _ => format!("{failed} of {count} clips could not be {what}: {why}"),
    }
}

pub(super) fn clip_json(c: &Clip) -> Value {
    json!({
        "id": c.id,
        "path": c.path,
        "game": c.game,
        "title": c.title,
        "savedAt": c.saved_at,
        "seconds": c.seconds,
        "width": c.width,
        "height": c.height,
        "fps": c.fps,
        "bytes": c.bytes,
        "favorite": c.favorite,
        "tracks": c.tracks.iter().enumerate().map(|(i, t)| match t { zenith_core::recorder::Track::Unknown => format!("Audio {}", i + 1), _ => t.label().to_string() }).collect::<Vec<_>>(),
        "edited": c.edit.as_ref().is_some_and(|e| e.is_changed()),
        "audioEdited": c.edit.as_ref().is_some_and(|e| e.audio_offset_ms != 0 || e.gains.iter().any(|g| g.muted || g.volume != 1.0)),
        "trimmed": c.edit.as_ref().is_some_and(|e| e.is_trimmed()),
        "tags": c.tags,
        "notes": c.notes,
    })
}

fn list_json(db: Option<&lib::Library>, filter: &str) -> String {
    let asked: Value = serde_json::from_str(filter).unwrap_or_default();
    let filter = Filter {
        game: asked["game"].as_str().filter(|g| !g.is_empty()).map(String::from),
        favorites: asked["favorites"].as_bool().unwrap_or(false),
        tag: asked["tag"].as_str().filter(|t| !t.is_empty()).map(String::from),
        search: asked["search"].as_str().unwrap_or_default().to_string(),
        order: Order::named(asked["sort"].as_str().unwrap_or_default()),
    };
    match db.ok_or(lib::LibraryError::Missing).and_then(|db| Ok((db.list(&filter)?, db.recoverable()?))) {
        Ok((clips, offers)) => Value::Array(clips.iter().map(|clip| {
            let mut item = clip_json(clip);
            if let Some(previous) = offers.get(&clip.id) { item["previous"] = json!(previous); }
            item
        }).collect()).to_string(),
        Err(e) => json!({"error": format!("Cannot read the library. {e}")}).to_string(),
    }
}

impl ffi::Library {
    fn clips(&self, filter: &QString) -> QString {
        QString::from(&list_json(self.db(), &filter.to_string()))
    }

    fn open_clip(self: Pin<&mut Self>, path: &QString) {
        let qt = self.qt_thread();
        let path = path.to_string();
        std::thread::spawn(move || {
            // Separate from the scanner connection, which can be busy probing
            // an entirely different file when the editor is requested.
            let resolve = || -> Result<Clip, lib::LibraryError> {
                let db = open_db().ok_or(lib::LibraryError::Missing)?;
                let file = PathBuf::from(&path);
                let dir = clip_dir();
                if let Some(clip) = db.open_clip(&dir, &file, lib::probe)? { return Ok(clip); }
                // Only an ambiguous identity needs the other paths for context.
                db.rescan(&dir, lib::probe)?;
                db.open_clip(&dir, &file, lib::probe)?.ok_or(lib::LibraryError::Missing)
            };
            let (entry, problem) = match resolve() {
                Ok(clip) => (clip_json(&clip).to_string(), String::new()),
                Err(e) => {
                    eprintln!("zenith-clips: cannot open {path}: {e}");
                    ("null".into(), "Could not open this clip. Check that the file is still in your clips folder.".into())
                }
            };
            let _ = qt.queue(move |lib| lib.clip_opened(QString::from(&path), QString::from(&entry), QString::from(&problem)));
        });
    }

    fn list_async(self: Pin<&mut Self>, filter: &QString, serial: i32) {
        let pending = if serial < 0 { self.feed.clone() } else { self.listing.clone() };
        let request = (serial, filter.to_string());
        if pending.lock().unwrap_or_else(|e| e.into_inner()).replace(request).is_some() { return; }
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let db = open_db();
            loop {
                let Some((id, filter)) = pending.lock().unwrap_or_else(|e| e.into_inner()).clone() else { break };
                let result = list_json(db.as_ref(), &filter);
                let mut locked = pending.lock().unwrap_or_else(|e| e.into_inner());
                if locked.as_ref().is_some_and(|(next, _)| *next == id) {
                    *locked = None;
                    let _ = qt.queue(move |lib| lib.listed(id, QString::from(&result)));
                    break;
                }
            }
        });
    }

    fn shelves(&self) -> QString {
        let shelves = self.db().and_then(|db| db.shelves().ok()).unwrap_or_default();
        let out: Vec<Value> = shelves
            .iter()
            .map(|s| json!({ "game": s.game, "clips": s.clips, "latest": s.latest, "cover": self.cover(&s.game) }))
            .collect();
        QString::from(&Value::Array(out).to_string())
    }

    fn cover_of(&self, game: &QString) -> QString {
        QString::from(&json!(self.cover(&game.to_string())).as_str().unwrap_or_default().to_string())
    }

    fn sessions(&self) -> QString {
        // Enough to look back on. Older clips are in the library itself.
        const LATEST: usize = 24;
        let clips = self.db().and_then(|db| db.list(&Filter::default()).ok()).unwrap_or_default();
        let out: Vec<Value> = lib::sessions(clips)
            .iter()
            .take(LATEST)
            .map(|s| {
                json!({
                    "game": s.game,
                    "started": s.clips.first().map_or(0, |c| c.saved_at),
                    "ended": s.ended(),
                    "span": s.span(),
                    "clips": s.clips.iter().map(clip_json).collect::<Vec<_>>(),
                })
            })
            .collect();
        QString::from(&Value::Array(out).to_string())
    }

    fn tags(&self) -> QString {
        let tags = self.db().and_then(|db| db.tags().ok()).unwrap_or_default();
        let out: Vec<Value> = tags.iter().map(|t| json!({ "tag": t.tag, "clips": t.clips })).collect();
        QString::from(&Value::Array(out).to_string())
    }

    fn rescan(&self) -> i32 {
        self.db().map_or(0, |db| rescan_now(db, false))
    }

    fn rescan_start(self: Pin<&mut Self>) {
        self.scan(false);
    }

    fn poll_folders(self: Pin<&mut Self>) {
        self.scan(true);
    }

    fn scan(self: Pin<&mut Self>, poll: bool) {
        let scanning = self.scanning.clone();
        if scanning.swap(true, Ordering::SeqCst) {
            return;
        }
        let qt = self.qt_thread();
        let scanner = self.scanner.clone();
        std::thread::spawn(move || {
            // Not the window's connection, which stays on the window's thread.
            let changed = rescan_shared(&scanner, poll);
            scanning.store(false, Ordering::SeqCst);
            let _ = qt.queue(move |library| library.rescan_finished(changed));
        });
    }

    fn data_version(&self) -> i64 {
        self.db().and_then(|db| db.data_version().ok()).unwrap_or(-1)
    }

    // Never use cached cards to decide whether originals are safe to copy.
    // A confirmation applies only to the same selection, files and edits.
    fn copy_originals(&self, clips: &QString, approval: &QString, edited_in_preview: bool) -> QString {
        let run = || -> Result<Value, lib::LibraryError> {
            let db = self.db().ok_or(lib::LibraryError::Missing)?;
            let before = db.data_version()?;
            let live = ids(clips).into_iter().map(|id| db.live(id)).collect::<Result<Vec<_>, _>>()?;
            if live.is_empty() || live.iter().any(|c| c.path.to_str().is_none_or(|s| s.contains(['\n', '\r']))) {
                return Ok(json!({"error": "The original files could not be copied."}));
            }
            let approval = approval.to_string();
            let offers = db.recoverable()?;
            let recovery = live.iter().find_map(|c| {
                let previous = offers.get(&c.id)?;
                let mut item = clip_json(c);
                item["previous"] = json!(previous);
                Some(item)
            });
            if recovery.is_some() || edited_in_preview || !approval.is_empty() || live.iter().any(|c| c.edit.as_ref().is_some_and(|e| e.is_changed())) {
                let review = Value::Array(live.iter().map(|c| json!([c.id, c.path, c.edit, offers.get(&c.id)])).collect()).to_string();
                if approval != review {
                    return Ok(json!({"review": review, "changed": !approval.is_empty(), "recovery": recovery}));
                }
            }
            if db.data_version()? != before {
                return Ok(json!({"error": "The library changed. Review the clips and try again."}));
            }
            let paths = live.iter().map(|c| c.path.to_string_lossy()).collect::<Vec<_>>();
            ffi::copy_files(&QString::from(&paths.join("\n")));
            Ok(json!({"copied": live.len()}))
        };
        let result = run().unwrap_or_else(|e| json!({"error": format!("Cannot copy originals. {e}")}));
        QString::from(&result.to_string())
    }

    fn restore_previous(&self, id: i64, previous: i64) -> QString {
        self.write(|db| db.restore_previous(id, previous))
    }

    fn set_details(&self, before: &QString, title: &QString, tags: &QString, notes: &QString, with_file: bool) -> QString {
        let Ok(before) = serde_json::from_str::<lib::Details>(&before.to_string()) else {
            return QString::from("Reopen the clip details before saving.");
        };
        let tags = lib::tags_from(&tags.to_string());
        self.write(|db| db.set_details(&before, &title.to_string(), &tags, &notes.to_string(), with_file))
    }

    fn set_favorite(&self, id: i64, favorite: bool) -> QString {
        self.write(|db| db.set_favorite(id, favorite))
    }

    fn rename(&self, id: i64, title: &QString) -> QString {
        self.write(|db| db.set_title(id, &title.to_string()))
    }

    fn set_favorites(&self, ids: &QString, favorite: bool) -> QString {
        self.write(|db| db.set_favorites(&self::ids(ids), favorite))
    }

    fn rename_with_file(&self, id: i64, title: &QString) -> QString {
        let Some(db) = self.db() else { return QString::from("The library could not be opened.") };
        let problem = db.rename_file(id, &title.to_string()).err().map(|e| format!("The file could not be renamed: {e}")).unwrap_or_default();
        QString::from(&problem)
    }

    fn set_tags(&self, id: i64, tags: &QString) -> QString {
        self.write(|db| db.set_tags(id, &lib::tags_from(&tags.to_string())))
    }

    fn add_tags(&self, ids: &QString, tags: &QString) -> QString {
        self.write(|db| db.add_tags(&self::ids(ids), &lib::tags_from(&tags.to_string())))
    }

    fn set_notes(&self, id: i64, notes: &QString) -> QString {
        self.write(|db| db.set_notes(id, &notes.to_string()))
    }

    fn game_folder_name(&self, game: &QString) -> QString {
        QString::from(zenith_core::games::folder_name(&game.to_string()).as_str())
    }

    fn move_to_game(&self, ids: &QString, game: &QString) -> QString {
        let Some(db) = self.db() else { return QString::from("The library could not be opened.") };
        let (ids, dir, game) = (self::ids(ids), clip_dir(), game.to_string());
        let problems: Vec<String> = ids.iter().filter_map(|id| db.move_to_game(*id, &dir, &game).err()).map(|e| e.to_string()).collect();
        QString::from(&some_failed(problems.len(), ids.len(), "moved", problems.first().map_or("", String::as_str)))
    }

    fn trash(mut self: Pin<&mut Self>, ids: &QString) -> i32 {
        // Only the newest trash can be taken back.
        self.as_mut().finish_trash();
        let ids = self::ids(ids);
        let Some(batch) = self.db().and_then(|db| db.trash(&ids, now_ms()).ok()) else { return 0 };
        *self.undoable.borrow_mut() = Some(batch);
        ids.len() as i32
    }

    fn undo_trash(&self) -> i32 {
        let Some(batch) = self.undoable.borrow_mut().take() else { return 0 };
        match self.db().and_then(|db| db.undo_batch(batch).ok()) {
            Some(count) => count as i32,
            None => {
                *self.undoable.borrow_mut() = Some(batch);
                -1
            }
        }
    }

    fn finish_trash(self: Pin<&mut Self>) {
        let batch = self.undoable.borrow_mut().take();
        if batch.is_some() { self.settle_on_a_thread(batch); }
    }

    fn handoff_trash(&self) {
        if self.undoable.borrow_mut().take().is_some() {
            use std::process::{Command, Stdio};
            if let Err(e) = std::env::current_exe().and_then(|exe| Command::new(exe)
                .arg("--recover-trash").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()) {
                eprintln!("Trash will resume on the next launch. {e}");
            }
        }
    }

    fn finish_old_trash(self: Pin<&mut Self>) {
        if self.db().is_some_and(|db| db.trash_due(now_ms()).unwrap_or(false)) {
            self.settle_on_a_thread(None);
        }
    }

    /// `gio` can take a moment (a slow drive, a network share, hundreds of
    /// files), so the window does not wait for it.
    fn settle_on_a_thread(self: Pin<&mut Self>, batch: Option<i64>) {
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            // Its own connection: the window's stays on the window's thread.
            let (kept, problem) = match open_db() {
                Some(db) => settle_trash(&db, batch),
                None => (0, String::new()),
            };
            if kept > 0 {
                let _ = qt.queue(move |library| library.trashed(kept, QString::from(&problem)));
            }
        });
    }

    fn copy_to_clipboard(&self, paths: &QString) {
        ffi::copy_files(paths);
    }

    fn import_files(self: Pin<&mut Self>, files: &QString, game: &QString) {
        let files: Vec<PathBuf> =
            files.to_string().lines().filter(|l| !l.is_empty()).map(|l| PathBuf::from(ffi::local_path_of(&QString::from(l)).to_string())).collect();
        let game = game.to_string();
        let qt = self.qt_thread();
        let scanner = self.scanner.clone();
        // A long video takes a while to copy.
        std::thread::spawn(move || {
            let (added, problem) = import_now(&files, &game);
            rescan_shared(&scanner, false);
            let _ = qt.queue(move |library| library.imported(added, QString::from(&problem)));
        });
    }

    fn folder(&self) -> QString {
        QString::from(clip_dir().to_string_lossy().as_ref())
    }

    fn file_url(&self, path: &QString) -> QString {
        ffi::file_url_of(path)
    }

    fn local_path(&self, url: &QString) -> QString {
        ffi::local_path_of(url)
    }
}
