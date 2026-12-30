//! The index of the clip folder, in SQLite: what makes the browser fast,
//! and where a clip's own details are kept (its name, favourite, edit).

use super::probe::{Meta, ProbeError};
use crate::edit::Edit;
use crate::recorder::Track;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("the clip index could not be used: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("that clip is not in the library any more")]
    Missing,
}

type Result<T> = std::result::Result<T, LibraryError>;

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub id: i64,
    pub path: PathBuf,
    pub game: String,
    /// The name shown; the file's name when none was given.
    pub title: String,
    /// Seconds since 1970.
    pub saved_at: i64,
    pub seconds: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub bytes: u64,
    pub favorite: bool,
    pub tracks: Vec<Track>,
    pub edit: Option<Edit>,
    /// The user's own words for finding it again, in lower case.
    pub tags: Vec<String>,
    pub notes: String,
}

/// The values displayed when the details form was opened.
#[derive(serde::Deserialize)]
pub struct Details {
    pub id: i64,
    pub path: PathBuf,
    pub title: String,
    pub tags: Vec<String>,
    pub notes: String,
}

impl From<&Clip> for Details {
    fn from(c: &Clip) -> Self {
        Self { id: c.id, path: c.path.clone(), title: c.title.clone(), tags: c.tags.clone(), notes: c.notes.clone() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Order {
    #[default]
    Newest,
    Oldest,
    Longest,
    Shortest,
    Largest,
    Smallest,
}

impl Order {
    /// The order a screen asks for by name; newest first when it is none
    /// of them.
    pub fn named(name: &str) -> Self {
        match name {
            "oldest" => Self::Oldest,
            "longest" => Self::Longest,
            "shortest" => Self::Shortest,
            "largest" => Self::Largest,
            "smallest" => Self::Smallest,
            _ => Self::Newest,
        }
    }

    /// Clips that are as long or as large as each other go newest first.
    fn sql(self) -> &'static str {
        match self {
            Self::Newest => " ORDER BY saved_at DESC, id DESC",
            Self::Oldest => " ORDER BY saved_at ASC, id ASC",
            Self::Longest => " ORDER BY seconds DESC, saved_at DESC, id DESC",
            Self::Shortest => " ORDER BY seconds ASC, saved_at DESC, id DESC",
            Self::Largest => " ORDER BY bytes DESC, saved_at DESC, id DESC",
            Self::Smallest => " ORDER BY bytes ASC, saved_at DESC, id DESC",
        }
    }
}

/// What to list. The default is every clip, newest first.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub game: Option<String>,
    pub favorites: bool,
    /// Only clips with this tag.
    pub tag: Option<String>,
    /// Words that must all be in the title, the game's name, a tag or the
    /// notes. A word written `#so` is only looked for among the tags.
    pub search: String,
    pub order: Order,
}

/// A tag and how many clips have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagCount {
    pub tag: String,
    pub clips: u32,
}

/// A game and how many clips it has.
#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    pub game: String,
    pub clips: u32,
    pub latest: i64,
}

/// What a rescan changed.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Changes {
    pub added: u32,
    pub removed: u32,
    /// Files that were renamed or moved to another folder: still the same
    /// clips, with what the user set.
    pub moved: u32,
}

/// Before an older index is moved up, a copy of it is put beside it
/// (`library.v1.db`): the index is the only place a clip's name, favourite
/// and edit are kept. A copy that cannot be made does not stop the move,
/// which only adds to the table.
fn keep_a_copy_before_moving_up(db: &Connection, file: &Path) {
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap_or(0);
    let clips: i64 = db.query_row("SELECT COUNT(*) FROM clips", [], |r| r.get(0)).unwrap_or(0);
    if version >= SCHEMA_VERSION || clips == 0 {
        return;
    }
    let copy = file.with_extension(format!("v{}.db", version.max(1)));
    if copy.exists() { return; }
    let _ = db.execute("VACUUM INTO ?1", [copy.to_string_lossy()]);
}

pub struct Library {
    db: Connection,
    last_scan: std::cell::RefCell<Option<Scan>>,
    /// Files a probe refused, with the size and time they had then: they
    /// are not read again until they change.
    refused: std::cell::RefCell<std::collections::HashMap<PathBuf, (u64, Option<std::time::SystemTime>)>>,
    /// Where what could not be read of a clip is put before it is written
    /// over (see `keep_what_cannot_be_read`): beside the index.
    unread: Option<PathBuf>,
}

/// Directory changes announce additions, removals and renames. In-place
/// writes can leave the directory unchanged, so reconcile periodically too.
struct Scan {
    identity: String,
    folders: Vec<(PathBuf, Option<std::time::SystemTime>)>,
    at: std::time::Instant,
}

impl Scan {
    fn current(&self, dir: &Path) -> bool {
        self.at.elapsed() < std::time::Duration::from_secs(60)
            && self.folders.first().is_some_and(|(path, _)| path == dir)
            && root_identity(dir).is_ok_and(|id| id == self.identity)
            && self.folders.iter().all(|(path, saved)| saved.is_some() && *saved == path.metadata().and_then(|m| m.modified()).ok())
    }
}

/// The layout of the index. An older index is moved up to it when it is
/// opened, one step at a time, keeping every row.
const SCHEMA_VERSION: i64 = 5;

#[cfg(target_os = "linux")]
#[path = "btrfs.rs"]
mod btrfs;

/// The index as version 1 had it (Zenith 0.1 to 0.5). It stays as it was:
/// a new index is made this way and then moved up like any other, so there
/// is one road to the newest layout and every index has travelled it.
const SCHEMA_V1: &str = "
CREATE TABLE IF NOT EXISTS clips (
    id        INTEGER PRIMARY KEY,
    path      TEXT NOT NULL UNIQUE,
    game      TEXT NOT NULL,
    title     TEXT,
    saved_at  INTEGER NOT NULL,
    seconds   REAL NOT NULL,
    width     INTEGER NOT NULL,
    height    INTEGER NOT NULL,
    fps       REAL NOT NULL,
    bytes     INTEGER NOT NULL,
    favorite  INTEGER NOT NULL DEFAULT 0,
    tracks    TEXT NOT NULL,
    edit      TEXT
);
CREATE INDEX IF NOT EXISTS clips_by_time ON clips (saved_at);
CREATE INDEX IF NOT EXISTS clips_by_game ON clips (game, saved_at);
";

/// What each version added to the one before it: `STEPS[0]` moves an index
/// from version 1 to 2. Steps only ever add, and what they add has a
/// default, so an older Zenith (the recorder, not yet restarted after an
/// update) can still write clips into a newer index.
const STEPS: &[&str] = &[
    // 2 (Zenith 0.6): tags and notes, and the time a clip was put in the
    // trash while that can still be undone.
    "ALTER TABLE clips ADD COLUMN tags TEXT NOT NULL DEFAULT '[]';
     ALTER TABLE clips ADD COLUMN notes TEXT NOT NULL DEFAULT '';
     ALTER TABLE clips ADD COLUMN trashed_at INTEGER;",
];

const COLUMNS: &str = "id, path, game, title, saved_at, seconds, width, height, fps, bytes, favorite, tracks, edit, tags, notes";

/// Move an index up to the newest layout. Returns the version it had.
///
/// The steps and the new version number are written together or not at
/// all, and the version is read after the index is locked: the recorder
/// and the window may both open an old index at the same moment, and the
/// second one must find the work done.
///
/// An index that has the newest layout already is not locked at all: every
/// window and every rescan opens it, and none of them should wait for, or
/// be refused by, whoever is writing to it at that moment.
fn migrate(db: &Connection) -> Result<i64> {
    let found: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if found >= SCHEMA_VERSION {
        return Ok(found);
    }
    let all = rusqlite::Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate)?;
    all.execute_batch(SCHEMA_V1)?;
    let found: i64 = all.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    // 0 is an index from before the layouts were numbered, or a new one:
    // both are version 1's table.
    let version = found.max(1);
    for step in STEPS.iter().skip((version - 1) as usize) {
        all.execute_batch(step)?;
    }
    if version < 3 {
        // Preserve IDs during migration, including imports from older daemons.
        // AUTOINCREMENT prevents the next insert from reusing a deleted ID.
        all.execute_batch("ALTER TABLE clips RENAME TO old_clips;
            DROP INDEX IF EXISTS clips_by_time;
            DROP INDEX IF EXISTS clips_by_game;")?;
        all.execute_batch(&SCHEMA_V1.replace("INTEGER PRIMARY KEY", "INTEGER PRIMARY KEY AUTOINCREMENT"))?;
        all.execute_batch(STEPS[0])?;
        all.execute_batch("INSERT INTO clips SELECT * FROM old_clips;
            DROP TABLE old_clips;
            ALTER TABLE clips ADD COLUMN stamp TEXT;
            ALTER TABLE clips ADD COLUMN sample BLOB;
            ALTER TABLE clips ADD COLUMN claimed_at INTEGER;
            UPDATE clips SET tracks=(SELECT json_group_array('unknown') FROM json_each(clips.tracks))
              WHERE CASE WHEN json_valid(tracks) THEN json_array_length(tracks)>3 ELSE 0 END;
            CREATE TABLE replaced_clips AS SELECT * FROM clips WHERE 0;")?;
    }
    if version < 4 {
        // Older Windows indexes may contain paths from both QML and
        // read_dir. Never overwrite another row on a separator collision.
        #[cfg(windows)]
        all.execute_batch("UPDATE OR IGNORE clips SET path=replace(path,'/',char(92)) WHERE instr(path,'/')>0;")?;
        all.execute_batch("CREATE TABLE library_roots(path TEXT PRIMARY KEY, identity TEXT NOT NULL);
                           CREATE INDEX clips_by_trash ON clips(trashed_at) WHERE trashed_at IS NOT NULL;")?;
    }
    if version < 5 {
        // Keep the numeric device stamps for older clients and rollback.
        all.execute_batch("ALTER TABLE library_roots ADD COLUMN stable TEXT;")?;
    }
    if version < SCHEMA_VERSION {
        all.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    all.commit()?;
    Ok(found)
}

/// Tags as the user typed them (`Ace, #clutch`), made into the ones kept:
/// lower case, no `#`, one of each, in the order given.
pub fn tags_from(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for word in text.split([',', '\n', '#']) {
        let tag = word.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        if !tag.is_empty() && !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

/// Whether a clip has what a search asks for: every word, in its title,
/// its game, its tags or its notes.
fn matches(clip: &Clip, words: &[String]) -> bool {
    let (title, game, notes) = (clip.title.to_lowercase(), clip.game.to_lowercase(), clip.notes.to_lowercase());
    words.iter().all(|word| match word.strip_prefix('#') {
        Some(tag) => !tag.is_empty() && clip.tags.iter().any(|t| t.starts_with(tag)),
        None => title.contains(word) || game.contains(word) || notes.contains(word) || clip.tags.iter().any(|t| t.contains(word)),
    })
}

/// A stream count tells us nothing about the sources behind it.
pub fn guess_tracks(count: u32) -> Vec<Track> {
    vec![Track::Unknown; count as usize]
}

// SQLite compares text literally. Use the same spelling for the paths
// supplied by Qt (forward slashes) and Windows directory enumeration.
fn path_key(path: &Path) -> std::borrow::Cow<'_, str> {
    let text = path.to_string_lossy();
    #[cfg(windows)]
    if text.contains('/') { return text.replace('/', r"\").into(); }
    text
}

// Creation times can coincide, and NTFS can reuse them when a file is
// replaced. Read the volume and file index from the same handle as the
// size and modification time. BACKUP_SEMANTICS also lets us open folders.
#[cfg(windows)]
fn windows_identity(path: &Path) -> std::io::Result<(std::fs::Metadata, String)> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES, GetFileInformationByHandle,
    };
    let handle = std::fs::OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle stays open and info is writable for the entire call.
    if unsafe { GetFileInformationByHandle(handle.as_raw_handle(), &mut info) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    Ok((handle.metadata()?, format!("{}:{index}", info.dwVolumeSerialNumber)))
}

// Stable across a rename, cheap enough to check on every refresh.
pub fn stamp(path: &Path) -> Option<String> {
    #[cfg(windows)]
    let (m, file) = windows_identity(path).ok()?;
    #[cfg(not(windows))]
    let m = path.metadata().ok()?;
    let time = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_nanos());
    #[cfg(unix)]
    let file = {
        use std::os::unix::fs::MetadataExt;
        format!("{}:{}", m.dev(), m.ino())
    };
    #[cfg(not(any(unix, windows)))]
    let file = time(m.created().ok()?)?.to_string();
    Some(format!("{file}:{}:{}", m.len(), time(m.modified().ok()?)?))
}

/// Corroborate moves with a bounded sample. Never infer identity from length.
pub(crate) fn sample(path: &Path) -> Option<Vec<u8>> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut hash = Sha256::new();
    let mut buf = vec![0; len.min(4096) as usize];
    for offset in [0, len.saturating_sub(4096) / 2, len.saturating_sub(4096)] {
        file.seek(SeekFrom::Start(offset)).ok()?;
        file.read_exact(&mut buf).ok()?;
        hash.update(&buf);
    }
    Some(hash.finalize().to_vec())
}

// A mount point can still be readable after the volume goes away. Directory
// timestamps for modification change on every save, so never use them here.
fn root_identity(dir: &Path) -> std::io::Result<String> {
    #[cfg(windows)]
    let (m, identity) = windows_identity(dir)?;
    #[cfg(not(windows))]
    let m = dir.metadata()?;
    if !m.is_dir() { return Err(std::io::Error::other("The library path is not a folder.")); }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(format!("{}:{}", m.dev(), m.ino()))
    }
    #[cfg(windows)]
    { Ok(identity) }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(format!("{:?}", m.created()?))
    }
}

fn offline(dir: &Path) -> LibraryError {
    std::io::Error::other(format!("The original library at {} is unavailable. Reconnect it or choose a different folder in Settings.", dir.display())).into()
}

fn changed(count: usize) -> Result<()> {
    if count == 1 { Ok(()) } else { Err(LibraryError::Missing) }
}

fn clip(row: &rusqlite::Row) -> rusqlite::Result<Clip> {
    let path = PathBuf::from(row.get::<_, String>(1)?);
    let title: Option<String> = row.get(3)?;
    let title = title.unwrap_or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
    let tracks: String = row.get(11)?;
    let edit: Option<String> = row.get(12)?;
    let tags: String = row.get(13)?;
    let seconds: f64 = row.get(5)?;
    Ok(Clip {
        id: row.get(0)?,
        path,
        game: row.get(2)?,
        title,
        saved_at: row.get(4)?,
        seconds,
        width: row.get(6)?,
        height: row.get(7)?,
        fps: row.get(8)?,
        bytes: row.get::<_, i64>(9)? as u64,
        favorite: row.get(10)?,
        tracks: serde_json::from_str(&tracks).unwrap_or_default(),
        // What is kept is not trusted as it is: see `Edit::fitted`.
        edit: edit.and_then(|e| serde_json::from_str::<Edit>(&e).ok()).and_then(|e| e.fitted(seconds)),
        tags: serde_json::from_str(&tags).unwrap_or_default(),
        notes: row.get(14)?,
    })
}

impl Library {
    /// Open the index at `file`, making it if it is not there.
    pub fn open(file: &Path) -> Result<Self> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let db = Connection::open(file)?;
        keep_a_copy_before_moving_up(&db, file);
        Self::with(db, Some(file.with_extension("unread.jsonl")))
    }

    pub fn in_memory() -> Result<Self> {
        Self::with(Connection::open_in_memory()?, None)
    }

    fn with(db: Connection, unread: Option<PathBuf>) -> Result<Self> {
        // The daemon writes while the app reads.
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        // Simultaneous first opens can both hold read locks while switching
        // to WAL. SQLite returns BUSY immediately in that case, bypassing
        // the busy handler. Drop the statement and give the other opener time.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            match db.pragma_update(None, "journal_mode", "WAL") {
                Ok(()) => break,
                Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) && std::time::Instant::now() < until => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(e) => return Err(e.into()),
            }
        }
        migrate(&db)?;
        Ok(Self { db, refused: Default::default(), last_scan: Default::default(), unread })
    }

    /// Called before a clip's edit or tags are written over. What is kept
    /// there now may be something this Zenith cannot read (written by a
    /// newer one, or damaged): the clip then shows as having none, and the
    /// next change would replace it for good. It is put in a file beside
    /// the index first (`library.unread.jsonl`, a line each), so it can be
    /// looked at and put back. The write itself goes ahead either way:
    /// a clip that could never be edited again would be the worse loss.
    fn keep_what_cannot_be_read(&self, id: i64, column: &str, reads: impl Fn(&str) -> bool) {
        let Some(file) = &self.unread else { return };
        let kept = self.db.query_row(&format!("SELECT path, {column} FROM clips WHERE id = ?1"), [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)));
        let Ok((path, Some(text))) = kept else { return };
        if reads(&text) {
            return;
        }
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let line = serde_json::json!({ "clip": id, "path": path, "what": column, "was": text, "at": at });
        if let Ok(mut out) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
            use std::io::Write;
            let _ = writeln!(out, "{line}");
        }
    }

    pub fn data_version(&self) -> Result<i64> {
        Ok(self.db.query_row("PRAGMA data_version", [], |row| row.get(0))?)
    }

    fn known_root(&self, dir: &Path) -> Result<Option<String>> {
        Ok(self.db.query_row("SELECT identity FROM library_roots WHERE path=?1",
            [path_key(dir)], |r| r.get(0)).optional()?)
    }

    fn root_online(&self, dir: &Path, bound: &str) -> Result<bool> {
        #[cfg(target_os = "linux")]
        { btrfs::online(&self.db, dir, bound) }
        #[cfg(not(target_os = "linux"))]
        { Ok(root_identity(dir).is_ok_and(|id| id == bound)) }
    }

    // Choosing an existing path does not mean the underlying drive is back.
    pub fn select_root(&self, dir: &Path) -> Result<()> {
        self.select_root_with(dir, || Ok(()))
    }

    /// Keep a new root binding only if Settings can persist the change.
    pub fn select_root_with(&self, dir: &Path, save: impl FnOnce() -> std::io::Result<()>) -> Result<()> {
        let all = rusqlite::Transaction::new_unchecked(&self.db, rusqlite::TransactionBehavior::Immediate)?;
        self.prepare_root(dir)?;
        save()?;
        all.commit()?;
        Ok(())
    }

    /// Cover nested roots too. A connected parent cannot vouch for a
    /// mount below it, even when the mount point has substitute files.
    fn root_states(&self) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
        let mut roots = self.db.prepare("SELECT path,identity FROM library_roots")?;
        let bindings = roots.query_map([], |r| Ok((PathBuf::from(r.get::<_, String>(0)?), r.get::<_, String>(1)?)))?;
        let (mut online, mut offline) = (Vec::new(), Vec::new());
        let bindings = bindings.collect::<rusqlite::Result<Vec<_>>>()?;
        drop(roots);
        for (path, id) in bindings {
            if self.root_online(&path, &id)? {
                online.push(path);
            } else {
                offline.push(path);
            }
        }
        Ok((online, offline))
    }

    /// Verify every bound ancestor of the actual destination. A connected
    /// library root alone does not establish that its game folder is online.
    pub fn check_destination(&self, path: &Path) -> Result<()> {
        for root in path.ancestors() {
            if let Some(id) = self.known_root(root)? && !self.root_online(root, &id)? {
                return Err(offline(root));
            }
        }
        Ok(())
    }

    // Before the first scan of a pre-v4 index, a directory containing only
    // unrelated files cannot prove that the old clips have been deleted.
    fn can_bind(&self, dir: &Path) -> Result<bool> {
        // A newly selected parent has no authority over already bound
        // subdirectories. They are checked separately on every scan.
        let mut roots = self.db.prepare("SELECT path FROM library_roots")?;
        let nested = roots.query_map([], |r| r.get::<_, String>(0).map(PathBuf::from))?
            .collect::<rusqlite::Result<Vec<_>>>()?.into_iter()
            .filter(|root| root != dir && root.starts_with(dir)).collect::<Vec<_>>();
        let belongs = |p: &Path| p.starts_with(dir) && !nested.iter().any(|root| p.starts_with(root));
        let mut stmt = self.db.prepare("SELECT path,stamp,sample FROM clips")?;
        let mut rows = stmt.query([])?;
        let mut has_clips = false;
        let mut candidates = std::collections::HashMap::new();
        while let Some(row) = rows.next()? {
            let path = PathBuf::from(row.get::<_,String>(0)?);
            if belongs(&path) {
                has_clips = true;
                let old = row.get::<_, Option<String>>(1)?;
                let data = row.get::<_, Option<Vec<u8>>>(2)?;
                if let Some(actual) = stamp(&path)
                    && old.as_ref().is_none_or(|key| key == &actual)
                    && data.as_ref().is_none_or(|saved| sample(&path).as_ref() == Some(saved)) {
                    return Ok(true);
                }
                if let (Some(key), Some(data)) = (old, data) {
                    candidates.entry(key).or_insert_with(Vec::new).push(data);
                }
            }
        }
        if !has_clips { return Ok(true); }
        // On upgrade every file may have moved. Use the same evidence as
        // move reconciliation, never just a matching name or byte count.
        Ok(!candidates.is_empty() && super::files_with_dirs(dir, belongs).into_iter().any(|p| {
            stamp(&p).and_then(|key| candidates.get(&key))
                .is_some_and(|matches| sample(&p).is_some_and(|data| matches.contains(&data)))
        }))
    }

    /// Check before creating any folders. Never rebind an absent drive to
    /// the writable directory underneath it on the next recorder startup.
    pub fn prepare_root(&self, dir: &Path) -> Result<()> {
        self.check_destination(dir)?;
        if self.known_root(dir)?.is_none() {
            let before = root_identity(dir).ok();
            if !self.can_bind(dir)? { return Err(offline(dir)); }
            std::fs::create_dir_all(dir)?;
            let identity = root_identity(dir)?;
            if before.is_some_and(|id| id != identity) { return Err(offline(dir)); }
            self.db.execute("INSERT OR IGNORE INTO library_roots(path,identity) VALUES (?1,?2)",
                params![path_key(dir), identity])?;
            self.check_destination(dir)?;
        }
        if self.known_root(dir)? != Some(root_identity(dir)?) { return Err(offline(dir)); }
        Ok(())
    }

    /// Reserve pending paths even when an external move has left them
    /// physically vacant. A slow OS Trash call may still be using the name.
    pub fn export_path(&self, wanted: &Path) -> Result<PathBuf> {
        let mut stmt = self.db.prepare("SELECT path FROM clips WHERE trashed_at IS NOT NULL")?;
        let reserved = stmt.query_map([], |r| r.get::<_,String>(0).map(PathBuf::from))?
            .collect::<rusqlite::Result<std::collections::HashSet<_>>>()?;
        Ok(super::free_path_except(wanted, |p| reserved.contains(p)))
    }

    /// Add a clip file, or bring its details up to date. What the user set
    /// (title, favourite, edit) is kept. `tracks` is what the caller knows
    /// the file's audio tracks to be, and replaces an earlier guess.
    pub fn add(&self, path: &Path, game: &str, saved_at: i64, meta: &Meta, tracks: &[Track]) -> Result<i64> {
        self.check_destination(path)?;
        let current = stamp(path);
        let data = sample(path);
        let all = rusqlite::Transaction::new_unchecked(&self.db, rusqlite::TransactionBehavior::Immediate)?;
        if current != stamp(path) { return Err(LibraryError::Missing); }
        // An authoritative recorder/export registration must follow the
        // same replacement rules as a scan. Never rewrite a batch's stamp.
        let prior = all.query_row("SELECT id, stamp, sample, trashed_at IS NOT NULL, claimed_at IS NOT NULL
            FROM clips WHERE path=?1", [path_key(path)], |r| Ok((
                r.get::<_,i64>(0)?, r.get::<_,Option<String>>(1)?, r.get::<_,Option<Vec<u8>>>(2)?,
                r.get::<_,bool>(3)?, r.get::<_,bool>(4)?))).optional()?;
        if let Some((id, old, sample, pending, claimed)) = prior {
            let same = old == current && (sample.is_none() || sample == data);
            if claimed || (pending && same) || (current.is_none() && old.is_some()) {
                return Err(LibraryError::Missing);
            }
            if !same {
                all.execute("INSERT INTO replaced_clips SELECT * FROM clips WHERE id=?1", [id])?;
                all.execute("DELETE FROM clips WHERE id=?1", [id])?;
            }
        }
        let id = self.put(path, game, saved_at, meta, Some(tracks), (current, data))?;
        all.commit()?;
        Ok(id)
    }

    // Scan results carry the identity read before taking the write lock.
    // Recorder metadata takes precedence over an inferred stream count.
    fn put(
        &self, path: &Path, game: &str, saved_at: i64, meta: &Meta, known: Option<&[Track]>,
        (stamp, sample): (Option<String>, Option<Vec<u8>>),
    ) -> Result<i64> {
        let guessed;
        let tracks = match known {
            Some(tracks) => tracks,
            None => {
                guessed = guess_tracks(meta.audio_tracks);
                &guessed
            }
        };
        let tracks = serde_json::to_string(tracks).expect("tracks serialize");
        let also = if known.is_some() { ", tracks = ?9" } else { "" };
        self.db.execute(
            &format!(
                "INSERT INTO clips (path, game, saved_at, seconds, width, height, fps, bytes, tracks, stamp, sample)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT (path) DO UPDATE SET game = ?2, seconds = ?4, width = ?5, height = ?6, fps = ?7, bytes = ?8, stamp = ?10, sample = ?11{also}"
            ),
            params![path_key(path), game, saved_at, meta.seconds, meta.width, meta.height, meta.fps, meta.bytes as i64, tracks, stamp, sample],
        )?;
        Ok(self.db.query_row("SELECT id FROM clips WHERE path = ?1", [path_key(path)], |r| r.get(0))?)
    }

    pub fn by_path(&self, path: &Path) -> Result<Option<Clip>> {
        Ok(self.db.query_row(&format!("SELECT {COLUMNS} FROM clips WHERE path=?1 AND trashed_at IS NULL"), [path_key(path)], clip).optional()?)
    }

    pub fn get(&self, id: i64) -> Result<Option<Clip>> {
        Ok(self.db.query_row(&format!("SELECT {COLUMNS} FROM clips WHERE id = ?1"), [id], clip).optional()?)
    }

    /// Recheck before a file operation, even if a rescan has not happened yet.
    pub fn live(&self, id: i64) -> Result<Clip> {
        let c = self.get(id)?.ok_or(LibraryError::Missing)?;
        let saved: Option<String> = self.db.query_row("SELECT stamp FROM clips WHERE id=?1 AND trashed_at IS NULL", [id], |r| r.get(0))?;
        let actual = stamp(&c.path).ok_or_else(|| std::io::Error::other("Clip unavailable. Refresh the library."))?;
        if saved.is_some_and(|s| s != actual) { return Err(LibraryError::Missing); }
        Ok(c)
    }

    /// Look up possible timestamp-only changes in one pass over the
    /// archive. Even matching samples cannot prove the whole file is the
    /// same, so the user must explicitly confirm before anything is restored.
    pub fn recoverable(&self) -> Result<std::collections::HashMap<i64, i64>> {
        let mut stmt = self.db.prepare("SELECT c.id, r.id, c.stamp, r.stamp
            FROM replaced_clips r JOIN clips c ON c.path = r.path
            WHERE r.trashed_at IS NULL AND c.trashed_at IS NULL AND r.id < c.id
            AND c.stamp != r.stamp AND c.sample = r.sample AND c.bytes = r.bytes
            AND c.width = r.width AND c.height = r.height AND c.seconds = r.seconds AND c.fps = r.fps
            AND CASE WHEN json_valid(c.tracks) AND json_valid(r.tracks) THEN json_array_length(c.tracks) = json_array_length(r.tracks) ELSE 0 END
            AND c.edit IS NULL AND c.title IS NULL AND c.tags = '[]' AND c.notes = '' AND NOT c.favorite
            AND (r.edit IS NOT NULL OR r.title IS NOT NULL OR r.tags != '[]' OR r.notes != '' OR r.favorite)
            ORDER BY r.id")?;
        let mut rows = stmt.query([])?;
        let mut offers = std::collections::HashMap::new();
        while let Some(row) = rows.next()? {
            let current: String = row.get(2)?;
            let previous: String = row.get(3)?;
            // Everything before the last separator is native identity and length.
            if let Some((key, _)) = current.rsplit_once(':')
                && previous.rsplit_once(':').is_some_and(|(old, _)| old == key) {
                offers.insert(row.get(0)?, row.get(1)?);
            }
        }
        Ok(offers)
    }

    /// Restore the exact previous row only while the newly indexed clip
    /// remains untouched. Recheck the file and offer inside the transaction.
    pub fn restore_previous(&self, id: i64, previous: i64) -> Result<()> {
        let tx = rusqlite::Transaction::new_unchecked(&self.db, rusqlite::TransactionBehavior::Immediate)?;
        let current = self.live(id)?;
        self.check_destination(&current.path)?;
        if self.recoverable()?.get(&id) != Some(&previous) {
            return Err(std::io::Error::other("The clip has changed. Reopen its details to review it.").into());
        }
        let (key, saved): (String, Vec<u8>) = tx.query_row("SELECT stamp, sample FROM clips WHERE id=?1", [id],
            |r| Ok((r.get(0)?, r.get(1)?)))?;
        if sample(&current.path) != Some(saved) || stamp(&current.path).as_ref() != Some(&key) {
            return Err(LibraryError::Missing);
        }
        changed(tx.execute("DELETE FROM clips WHERE id=?1", [id])?)?;
        changed(tx.execute("INSERT INTO clips SELECT * FROM replaced_clips WHERE id=?1", [previous])?)?;
        changed(tx.execute("UPDATE clips SET stamp=?1 WHERE id=?2", params![key, previous])?)?;
        changed(tx.execute("DELETE FROM replaced_clips WHERE id=?1", [previous])?)?;
        Ok(tx.commit()?)
    }

    /// The clips a filter asks for. One in the trash, waiting for the
    /// moment an undo is still offered, is not listed.
    pub fn list(&self, filter: &Filter) -> Result<Vec<Clip>> {
        let mut sql = format!("SELECT {COLUMNS} FROM clips WHERE trashed_at IS NULL");
        let mut args: Vec<String> = Vec::new();
        if let Some(game) = &filter.game {
            args.push(game.clone());
            sql += &format!(" AND game = ?{}", args.len());
        }
        if filter.favorites {
            sql += " AND favorite";
        }
        sql += filter.order.sql();
        let mut stmt = self.db.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args), clip)?;
        let mut clips: Vec<Clip> = rows.collect::<rusqlite::Result<_>>()?;
        if let Some(tag) = &filter.tag {
            clips.retain(|c| c.tags.contains(tag));
        }
        // Matched against what the user sees and wrote, never the folders
        // the file is in.
        let words: Vec<String> = filter.search.split_whitespace().map(str::to_lowercase).collect();
        if !words.is_empty() {
            clips.retain(|c| matches(c, &words));
        }
        Ok(clips)
    }

    /// The games that have clips, the one clipped last first.
    pub fn shelves(&self) -> Result<Vec<Shelf>> {
        let mut stmt = self.db.prepare("SELECT game, COUNT(*), MAX(saved_at) FROM clips WHERE trashed_at IS NULL GROUP BY game ORDER BY 3 DESC")?;
        let rows = stmt.query_map([], |r| Ok(Shelf { game: r.get(0)?, clips: r.get(1)?, latest: r.get(2)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_favorite(&self, id: i64, favorite: bool) -> Result<()> {
        changed(self.db.execute("UPDATE clips SET favorite = ?2 WHERE id = ?1", params![id, favorite])?)
    }

    /// Give a clip a name of its own; an empty one goes back to the file's.
    pub fn set_title(&self, id: i64, title: &str) -> Result<()> {
        let title = Some(title.trim()).filter(|t| !t.is_empty());
        changed(self.db.execute("UPDATE clips SET title = ?2 WHERE id = ?1", params![id, title])?)
    }

    /// Keep a clip's edit; `None` clears it, and the clip is one not edited yet.
    pub fn set_edit(&self, id: i64, edit: Option<&Edit>) -> Result<()> {
        let json = edit.map(|e| serde_json::to_string(e).expect("an edit serializes"));
        self.keep_what_cannot_be_read(id, "edit", |kept| serde_json::from_str::<Edit>(kept).is_ok());
        changed(self.db.execute("UPDATE clips SET edit = ?2 WHERE id = ?1", params![id, json])?)
    }

    /// Merge edits to independent fields. Check for conflicts under the
    /// same lock as the write, before touching the file or changing any row.
    pub fn set_details(&self, before: &Details, title: &str, tags: &[String], notes: &str, with_file: bool) -> Result<()> {
        let tx = rusqlite::Transaction::new_unchecked(&self.db, rusqlite::TransactionBehavior::Immediate)?;
        let id = before.id;
        let current = self.live(id)?;
        let (title, notes) = (title.trim(), notes.trim());
        let tags = tags_from(&tags.join(","));
        let naming = with_file || title != before.title;
        if (naming && current.title != before.title && current.title != title)
            || (with_file && current.path != before.path)
            || (tags != before.tags && current.tags != before.tags && current.tags != tags)
            || (notes != before.notes && current.notes != before.notes && current.notes != notes) {
            return Err(std::io::Error::other("These details changed elsewhere. Reopen the form to review them.").into());
        }
        if tags != before.tags { self.set_tags(id, &tags)?; }
        if notes != before.notes { self.set_notes(id, notes)?; }
        if with_file { return self.rename_locked(tx, &current, title).map(|_| ()); }
        if naming { self.set_title(id, title)?; }
        Ok(tx.commit()?)
    }

    pub fn save_edit(&self, expected: &Clip, edit: &Edit) -> Result<()> {
        let tx = rusqlite::Transaction::new_unchecked(&self.db, rusqlite::TransactionBehavior::Immediate)?;
        let current = self.live(expected.id)?;
        if current.edit != expected.edit || current.tracks != expected.tracks {
            return Err(std::io::Error::other("This clip changed elsewhere. Reopen it before editing.").into());
        }
        self.set_edit(expected.id, Some(edit))?;
        Ok(tx.commit()?)
    }

    /// Every tag in use and how many clips have it, the most used first.
    pub fn tags(&self) -> Result<Vec<TagCount>> {
        let mut stmt = self.db.prepare("SELECT tags FROM clips WHERE trashed_at IS NULL AND tags != '[]'")?;
        let mut counts: std::collections::BTreeMap<String, u32> = Default::default();
        for row in stmt.query_map([], |r| r.get::<_, String>(0))? {
            for tag in serde_json::from_str::<Vec<String>>(&row?).unwrap_or_default() {
                *counts.entry(tag).or_default() += 1;
            }
        }
        let mut tags: Vec<TagCount> = counts.into_iter().map(|(tag, clips)| TagCount { tag, clips }).collect();
        // Already by name; the sort keeps that among tags used as often.
        tags.sort_by_key(|t| std::cmp::Reverse(t.clips));
        Ok(tags)
    }

    /// The tags a clip has, replacing the ones it had.
    pub fn set_tags(&self, id: i64, tags: &[String]) -> Result<()> {
        let tags = serde_json::to_string(&tags_from(&tags.join(","))).unwrap_or_else(|_| "[]".into());
        self.keep_what_cannot_be_read(id, "tags", |kept| serde_json::from_str::<Vec<String>>(kept).is_ok());
        changed(self.db.execute("UPDATE clips SET tags = ?2 WHERE id = ?1", params![id, tags])?)
    }

    /// Give every one of `ids` the tags in `tags`, beside the ones it has.
    pub fn add_tags(&self, ids: &[i64], tags: &[String]) -> Result<()> {
        let all = self.db.unchecked_transaction()?;
        for id in ids {
            let clip = self.get(*id)?.ok_or(LibraryError::Missing)?;
            let both: Vec<String> = clip.tags.into_iter().chain(tags.iter().cloned()).collect();
            self.set_tags(*id, &both)?;
        }
        Ok(all.commit()?)
    }

    pub fn set_notes(&self, id: i64, notes: &str) -> Result<()> {
        changed(self.db.execute("UPDATE clips SET notes = ?2 WHERE id = ?1", params![id, notes.trim()])?)
    }

    /// Mark or unmark every one of `ids` as a favourite, in one write.
    pub fn set_favorites(&self, ids: &[i64], favorite: bool) -> Result<()> {
        let all = self.db.unchecked_transaction()?;
        for id in ids {
            self.set_favorite(*id, favorite)?;
        }
        Ok(all.commit()?)
    }

    /// Put clips in the trash as far as the library goes: they are not
    /// listed any more, and their files stay where they are until
    /// `in_trash` is acted on. `restore` before then is the undo.
    pub fn trash(&self, ids: &[i64], now_ms: i64) -> Result<i64> {
        let all = rusqlite::Transaction::new_unchecked(&self.db, rusqlite::TransactionBehavior::Immediate)?;
        let batch: i64 = all.query_row("SELECT max(?1, coalesce(max(trashed_at)+1,?1)) FROM clips", [now_ms], |r| r.get(0))?;
        for id in ids {
            changed(all.execute("UPDATE clips SET trashed_at = ?2 WHERE id = ?1 AND trashed_at IS NULL", params![id,batch])?)?;
        }
        all.commit()?;
        Ok(batch)
    }

    pub fn undo_batch(&self, batch: i64) -> Result<usize> {
        Ok(self.db.execute("UPDATE clips SET trashed_at=NULL WHERE trashed_at=?1 AND claimed_at IS NULL", [batch])?)
    }

    /// The owner may commit its own batch. Startup recovery leaves a margin
    /// beyond the seven-second toast. A crashed worker's lease eventually expires.
    pub fn claim_trash(&self, batch: Option<i64>, now_ms: i64) -> Result<Vec<Clip>> {
        let all = rusqlite::Transaction::new_unchecked(&self.db, rusqlite::TransactionBehavior::Immediate)?;
        let mut ready = Vec::new();
        let mut stmt = all.prepare(&format!("SELECT {COLUMNS}, stamp FROM clips WHERE
            ((?1 IS NULL AND trashed_at <= ?2 - 10000) OR trashed_at=?1)
            AND (claimed_at IS NULL OR claimed_at < ?2 - 600000)"))?;
        for row in stmt.query_map(params![batch,now_ms], |r| Ok((clip(r)?, r.get::<_,Option<String>>(15)?)))? {
            let (c, saved) = row?;
            if saved.is_none() || saved != stamp(&c.path) {
                // A missing volume, legacy row or replacement is never safe to delete.
                all.execute("UPDATE clips SET trashed_at=NULL, claimed_at=NULL WHERE id=?1", [c.id])?;
                continue;
            }
            all.execute("UPDATE clips SET claimed_at=?2 WHERE id=?1", params![c.id,now_ms])?;
            ready.push(c);
        }
        drop(stmt);
        all.commit()?;
        Ok(ready)
    }

    /// Recheck both the worker lease and the actual file just before
    /// dispatch. Earlier groups in a large batch may have taken minutes.
    pub fn claimed_file(&self, c: &Clip, lease: i64) -> Result<bool> {
        let saved = self.db.query_row("SELECT stamp,sample FROM clips
            WHERE id=?1 AND path=?2 AND claimed_at=?3 AND trashed_at IS NOT NULL",
            params![c.id,path_key(&c.path),lease],
            |r| Ok((r.get::<_,Option<String>>(0)?, r.get::<_,Option<Vec<u8>>>(1)?))).optional()?;
        Ok(matches!(saved, Some((Some(old), Some(data))) if stamp(&c.path).as_ref() == Some(&old)
            && sample(&c.path).as_ref() == Some(&data)))
    }

    pub fn finish_claim(&self, id: i64, lease: i64, gone: bool) -> Result<()> {
        let sql = if gone { "DELETE FROM clips WHERE id=?1 AND claimed_at=?2" }
            else { "UPDATE clips SET trashed_at=NULL, claimed_at=NULL WHERE id=?1 AND claimed_at=?2" };
        self.db.execute(sql, params![id,lease])?;
        Ok(())
    }

    pub fn trash_due(&self, now: i64) -> Result<bool> {
        Ok(self.db.query_row("SELECT EXISTS(SELECT 1 FROM clips WHERE trashed_at<=?1-10000
            AND (claimed_at IS NULL OR claimed_at<?1-600000))", [now], |r| r.get(0))?)
    }

    /// Bring back every clip `trash` took out that still has its row.
    /// Returns how many came back.
    pub fn restore(&self) -> Result<u32> {
        Ok(self.db.execute("UPDATE clips SET trashed_at = NULL WHERE trashed_at IS NOT NULL AND claimed_at IS NULL", [])? as u32)
    }

    /// Bring back only `ids`: the ones whose files could not be moved to
    /// the trash after all.
    pub fn restore_some(&self, ids: &[i64]) -> Result<()> {
        let all = self.db.unchecked_transaction()?;
        for id in ids {
            self.db.execute("UPDATE clips SET trashed_at = NULL, claimed_at=NULL WHERE id = ?1", [id])?;
        }
        Ok(all.commit()?)
    }

    /// The clips `trash` took out, whose files are still to be moved.
    pub fn in_trash(&self) -> Result<Vec<Clip>> {
        let mut stmt = self.db.prepare(&format!("SELECT {COLUMNS} FROM clips WHERE trashed_at IS NOT NULL ORDER BY id"))?;
        let rows = stmt.query_map([], clip)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Give a clip a name and its file the same one, so the folder reads
    /// as the library does. The clip stays the clip it was: its favourite,
    /// tags, notes and edit go with it. Returns where the file is now.
    ///
    /// A name with nothing in it goes back to the file's, and the file is
    /// left alone. When another file has the name already, a number is
    /// added to this one.
    pub fn rename_file(&self, id: i64, title: &str) -> Result<PathBuf> {
        let tx = rusqlite::Transaction::new_unchecked(&self.db, rusqlite::TransactionBehavior::Immediate)?;
        self.rename_locked(tx, &self.live(id)?, title)
    }

    fn rename_locked(&self, tx: rusqlite::Transaction<'_>, clip: &Clip, title: &str) -> Result<PathBuf> {
        let Some(stem) = super::file_stem_for(title) else {
            self.set_title(clip.id, "")?;
            tx.commit()?;
            return Ok(clip.path.clone());
        };
        let ext = clip.path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let wanted = clip.path.with_file_name(format!("{stem}{ext}"));
        self.move_file(tx, clip, &wanted, |target| {
            // Only keep a separate display title when the file needed a
            // different name (a forbidden character or a number added).
            let shown = target.file_stem().unwrap_or_default().to_string_lossy();
            self.set_title(clip.id, if shown == title.trim() { "" } else { title })
        })
    }

    /// Move a clip to another game: its file goes to that game's folder in
    /// the clip folder `dir`. Returns where the file is now.
    pub fn move_to_game(&self, id: i64, dir: &Path, game: &str) -> Result<PathBuf> {
        self.prepare_root(dir)?;
        let tx = rusqlite::Transaction::new_unchecked(&self.db, rusqlite::TransactionBehavior::Immediate)?;
        let clip = self.live(id)?;
        let game = crate::games::folder_name(game);
        let Some(name) = clip.path.file_name() else { return Err(LibraryError::Missing) };
        let wanted = dir.join(&game).join(name);
        self.move_file(tx, &clip, &wanted, |_| {
            changed(self.db.execute("UPDATE clips SET game = ?2 WHERE id = ?1", params![id, game])?)
        })
    }

    /// Keep the path and the rest of the form in one transaction. If a
    /// later update fails, restore the original name without overwriting.
    fn move_file(&self, tx: rusqlite::Transaction<'_>, clip: &Clip, wanted: &Path,
        finish: impl FnOnce(&Path) -> Result<()>) -> Result<PathBuf> {
        let from = &clip.path;
        if from == wanted {
            finish(from)?;
            tx.commit()?;
            return Ok(from.clone());
        }
        self.check_destination(from)?;
        self.check_destination(wanted)?;
        if let Some(folder) = wanted.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let target = super::publish(from, wanted)?;
        let update = tx.execute("UPDATE clips SET path = ?2 WHERE id = ?1 AND path = ?3",
            params![clip.id, path_key(&target), path_key(from)]).map_err(LibraryError::from)
            .and_then(changed).and_then(|_| finish(&target)).and_then(|_| tx.commit().map_err(Into::into));
        if let Err(e) = update {
            super::rename_new(&target, from)?;
            return Err(e);
        }
        Ok(target)
    }

    /// Take a clip out of the index. Its file is the caller's to deal with.
    pub fn forget(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM clips WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Resolve a direct open without waiting for unrelated probes. A possible
    /// move (or a legacy row with no identity) needs a normal reconciliation
    /// to decide which row owns the file, indicated by `Ok(None)`.
    pub fn open_clip(&self, dir: &Path, file: &Path, probe: impl FnOnce(&Path) -> std::result::Result<Meta, ProbeError>) -> Result<Option<Clip>> {
        self.check_destination(file)?;
        let current = stamp(file).filter(|_| file.is_file()).ok_or(LibraryError::Missing)?;
        let indexed = || -> Result<Option<(i64, Option<String>, bool)>> {
            Ok(self.db.query_row("SELECT id, stamp, trashed_at IS NOT NULL FROM clips WHERE path=?1",
                [path_key(file)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?)
        };
        let checked = |id, saved: Option<String>, pending| {
            if pending { return Err(LibraryError::Missing); }
            let Some(saved) = saved else { return Ok(None) };
            if saved != current { return Err(LibraryError::Missing); }
            let clip = self.live(id)?;
            if clip.path != file { return Err(LibraryError::Missing); }
            Ok(Some(clip))
        };
        if let Some((id, saved, pending)) = indexed()? {
            return checked(id, saved, pending);
        }

        // A direct open may discover a new clip, but cannot import arbitrary
        // files, escape the configured folder or resurrect a pending deletion.
        let relative = file.strip_prefix(dir).map_err(|_| LibraryError::Missing)?;
        if relative.components().count() > super::DEEPEST + 1
            || relative.iter().any(|name| name.to_string_lossy().starts_with('.'))
            || !file.file_name().and_then(|n| n.to_str()).is_some_and(super::is_clip_name)
            || !file.canonicalize()?.starts_with(dir.canonicalize()?) {
            return Err(LibraryError::Missing);
        }
        let identity = root_identity(dir)?;
        if let Some(bound) = self.known_root(dir)? {
            if bound != identity { return Err(offline(dir)); }
        } else if !self.can_bind(dir)? {
            return Err(offline(dir));
        }
        let data = sample(file);
        let meta = probe(file).map_err(std::io::Error::other)?;
        let all = rusqlite::Transaction::new_unchecked(&self.db, rusqlite::TransactionBehavior::Immediate)?;
        self.check_destination(file)?;
        if root_identity(dir)? != identity { return Err(offline(dir)); }
        all.execute("INSERT OR IGNORE INTO library_roots(path,identity) VALUES (?1,?2)", params![path_key(dir),identity])?;
        self.check_destination(dir)?;
        if self.known_root(dir)?.as_ref() != Some(&identity) { return Err(offline(dir)); }
        if stamp(file).as_ref() != Some(&current) { return Err(LibraryError::Missing); }
        // The recorder or a scanner may have indexed this file during the probe.
        if let Some((id, saved, pending)) = indexed()? { return checked(id, saved, pending); }
        if all.query_row("SELECT EXISTS(SELECT 1 FROM clips WHERE stamp=?1 AND sample=?2)",
            params![current,data], |r| r.get::<_,bool>(0))? { return Ok(None); }
        let id = self.put(file, &super::game_of(dir, file), super::saved_at(file), &meta, None, (Some(current), data))?;
        all.commit()?;
        self.live(id).map(Some)
    }

    /// Fast idle check for the library window. Explicit imports and refreshes
    /// always use `rescan`. Files that failed while still being written can
    /// change without touching their parent directory, so check those too.
    pub fn rescan_if_due(&self, dir: &Path, probe: impl Fn(&Path) -> std::result::Result<Meta, ProbeError>) -> Result<Changes> {
        if self.last_scan.borrow().as_ref().is_some_and(|scan| scan.current(dir))
            && self.refused.borrow().iter().all(|(p, key)| p.metadata().is_ok_and(|m| (m.len(), m.modified().ok()) == *key)) {
            return Ok(Changes::default());
        }
        self.rescan(dir, probe)
    }

    /// Bring the index in line with the clip folder: files that are gone
    /// leave it, files that are new join it, and a file that was renamed
    /// or moved stays the clip it was. `probe` reads a file; one it
    /// refuses (still being written, not a video) is left for next time.
    ///
    /// A folder that cannot be read (a drive that is not plugged in) says
    /// nothing about its clips, so nothing is changed then: the index is
    /// the only place a clip's name, favourite and edit are kept. For the
    /// same reason a clip is only forgotten when the place its file was in
    /// can be looked into and the file is not there (see `says_gone`).
    ///
    /// The index is read, then the files are looked at with nothing held,
    /// then what was found is written in one short go. Reading a new file
    /// takes a moment each (`probe` runs ffprobe), and the first look at a
    /// large folder takes minutes of them: the recorder must be able to add
    /// the clip it has just saved all through that.
    pub fn rescan(&self, dir: &Path, probe: impl Fn(&Path) -> std::result::Result<Meta, ProbeError>) -> Result<Changes> {
        self.last_scan.take();
        let Ok(identity) = root_identity(dir) else { return Ok(Changes::default()) };
        if std::fs::read_dir(dir).is_err() { return Ok(Changes::default()); }
        let (online_roots, offline_roots) = self.root_states()?;
        let connected = |p: &Path| !offline_roots.iter().any(|root| p.starts_with(root));
        if !connected(dir) { return Ok(Changes::default()); }
        if self.known_root(dir)?.is_none() {
            if !self.can_bind(dir)? { return Ok(Changes::default()); }
            self.db.execute("INSERT OR IGNORE INTO library_roots(path,identity) VALUES (?1,?2)",
                params![path_key(dir), identity])?;
            self.check_destination(dir)?;
        }
        if self.known_root(dir)?.as_ref() != Some(&identity) { return Ok(Changes::default()); }
        let mut scan = Scan { identity: identity.clone(), folders: Vec::new(), at: std::time::Instant::now() };
        let on_disk = super::files_with_dirs(dir, |p| {
            if !connected(p) { return false; }
            scan.folders.push((p.to_owned(), p.metadata().and_then(|m| m.modified()).ok()));
            true
        });
        let mut retry = false;
        struct Entry {
            id: i64, bytes: u64, stamp: Option<String>, sample: Option<Vec<u8>>, pending: bool,
        }
        let known: std::collections::HashMap<PathBuf, Entry> = {
            let mut stmt = self.db.prepare("SELECT id, path, bytes, stamp, sample, trashed_at IS NOT NULL FROM clips")?;
            stmt.query_map([], |r| Ok((PathBuf::from(r.get::<_, String>(1)?), Entry {
                id: r.get(0)?, bytes: r.get::<_, i64>(2)? as u64, stamp: r.get(3)?, sample: r.get(4)?, pending: r.get(5)?,
            })))?.collect::<rusqlite::Result<_>>()?
        };
        use std::collections::{HashMap, HashSet};
        let present: HashSet<_> = on_disk.iter().collect();
        self.refused.borrow_mut().retain(|p, _| present.contains(p));
        // A pre-v4 row outside this scan is unverified until its original
        // root is bound. A readable placeholder cannot establish deletion.
        let mut gone: HashMap<_,_> = known.iter().filter(|(p, e)| !e.pending && !present.contains(p)
            && connected(p) && (p.starts_with(dir) || online_roots.iter().any(|root| p.starts_with(root)))
            && p.try_exists().is_ok_and(|yes| !yes) && says_gone(dir, p)).collect();
        drop(present);
        // Index missing rows once. Both pieces of evidence must agree, and
        // a duplicate source is as ambiguous as a duplicate destination.
        let mut sources = HashMap::new();
        for (&path, &entry) in &gone {
            if let (Some(key), Some(data)) = (&entry.stamp, &entry.sample) {
                sources.entry((key.clone(), data.clone())).or_insert_with(Vec::new).push((path, entry));
            }
        }
        // A move may replace an indexed destination. Count every matching
        // path, including previously seen hard links, before choosing a name.
        let mut destinations = HashMap::new();
        let mut new_stamps = HashMap::new();
        if !sources.is_empty() {
            let keys: HashSet<_> = sources.keys().map(|(key, _)| key.as_str()).collect();
            for file in &on_disk {
                if let Some(key) = stamp(file) {
                    if keys.contains(key.as_str()) {
                        *destinations.entry(key.clone()).or_insert(0usize) += 1;
                    }
                    new_stamps.insert(file, key);
                }
            }
        }
        let mut moved = Vec::new();
        let mut found = Vec::new();
        let mut legacy = Vec::new();
        for file in &on_disk {
            let Some(current) = new_stamps.remove(file).or_else(|| stamp(file)) else { continue };
            let old = known.get(file);
            if let Some(entry) = old {
                if entry.pending || entry.stamp.as_ref() == Some(&current) { continue; }
                if entry.stamp.is_none() && file.metadata().is_ok_and(|m| m.len() == entry.bytes) {
                    legacy.push((entry.id, file, current, sample(file)));
                    continue;
                }
            }
            let key = file.metadata().map(|m| (m.len(), m.modified().ok())).unwrap_or_default();
            if !destinations.contains_key(&current) && self.refused.borrow().get(file) == Some(&key) { continue; }
            let data = sample(file);
            if destinations.get(&current) == Some(&1) && let Some(data) = &data
                && let Some(matches) = sources.remove(&(current.clone(), data.clone()))
                && let [(from, entry)] = matches.as_slice() {
                gone.remove(*from);
                moved.push((entry.id, *from, file, current, old));
                self.refused.borrow_mut().remove(file);
                continue;
            }
            let meta = match probe(file) {
                Ok(meta) => meta,
                Err(ProbeError::Spawn(_)) => { retry = true; continue; }
                Err(ProbeError::Invalid(_)) => {
                    self.refused.borrow_mut().insert(file.clone(), key);
                    continue;
                }
            };
            self.refused.borrow_mut().remove(file);
            found.push((file, meta, current, old, data));
        }
        // An online root outside this walk can supply a move source, but
        // only a scan of its own folders can discover its other new names.
        // Never discard an unmatched row from a folder we did not visit.
        let scanned: HashSet<_> = scan.folders.iter().map(|(p, _)| p.as_path()).collect();
        let forgotten: Vec<_> = gone.into_iter().filter(|(p, _)|
            p.parent().is_some_and(|folder| scanned.contains(folder))).collect();
        let mut changes = Changes::default();
        if moved.is_empty() && found.is_empty() && forgotten.is_empty() && legacy.is_empty() {
            if !retry { self.last_scan.replace(Some(scan)); }
            return Ok(changes);
        }
        // One write to the index, however many clips changed. It is taken
        // as a write from its start, so it waits its turn behind another
        // writer instead of failing halfway. Every row is looked at again
        // as it is written: the recorder or another window may have changed
        // it since it was read above.
        let all = rusqlite::Transaction::new_unchecked(&self.db, rusqlite::TransactionBehavior::Immediate)?;
        // The drive may have changed during a long probe.
        if root_identity(dir).ok().as_ref() != Some(&identity) || self.known_root(dir)?.as_ref() != Some(&identity)
            || self.root_states()?.1.iter().any(|p| connected(p)) {
            return Ok(Changes::default());
        }
        for (id, path, current, data) in legacy {
            if stamp(path).as_ref() == Some(&current) {
                all.execute("UPDATE clips SET stamp=?1, sample=?2 WHERE id=?3 AND path=?4 AND stamp IS NULL",
                    params![current,data,id,path_key(path)])?;
            }
        }
        // Retire only the exact row seen before probing. Preserve its
        // metadata even if a different connection edited it in the meantime.
        let archive = |path: &Path, entry: &Entry| -> Result<bool> {
            let saved = all.execute("INSERT INTO replaced_clips SELECT * FROM clips
                WHERE id=?1 AND path=?2 AND stamp IS ?3 AND trashed_at IS NULL",
                params![entry.id,path_key(path),entry.stamp])?;
            if saved == 0 { return Ok(false); }
            all.execute("DELETE FROM clips WHERE id=?1", [entry.id])?;
            Ok(true)
        };
        for (id, from, to, current, old) in moved {
            if !matches!(from.try_exists(), Ok(false)) || stamp(to).as_ref() != Some(&current) { continue; }
            if let Some(entry) = old {
                // Check both sides under the write lock before freeing an
                // occupied name. Never displace a newly registered clip.
                let source = all.query_row("SELECT EXISTS(SELECT 1 FROM clips
                    WHERE id=?1 AND path=?2 AND stamp=?3 AND trashed_at IS NULL)",
                    params![id,path_key(from),current], |r| r.get::<_,bool>(0))?;
                if !source || !archive(to, entry)? { continue; }
                changes.removed += 1;
            }
            let done = all.execute(
                "UPDATE OR IGNORE clips SET path = ?3, game = ?4 WHERE id = ?1 AND path = ?2 AND trashed_at IS NULL AND stamp=?5",
                params![id, path_key(from), path_key(to), super::game_of(dir, to), current],
            )?;
            if old.is_some() { changed(done)?; }
            changes.moved += done as u32;
        }
        for (file, meta, current, old, data) in found {
            if stamp(file).as_ref() != Some(&current) { continue; }
            if let Some(entry) = old {
                if !archive(file, entry)? { continue; }
                changes.removed += 1;
            }
            // Added meanwhile by the recorder, which knows more about it
            // (its tracks, when it was saved) than can be read from the file.
            let there: bool = self.db.query_row("SELECT EXISTS (SELECT 1 FROM clips WHERE path = ?1)", [path_key(file)], |r| r.get(0))?;
            if there {
                continue;
            }
            self.put(file, &super::game_of(dir, file), super::saved_at(file), &meta, None, (Some(current), data))?;
            changes.added += 1;
        }
        for (path, entry) in forgotten {
            // A file that is back, or a clip that points somewhere else
            // now, is not forgotten.
            if !matches!(path.try_exists(), Ok(false)) {
                continue;
            }
            // Ambiguous hard links cannot safely inherit a mute or notes.
            // Archive their source now so further scans cannot lose it.
            if entry.stamp.as_ref().is_some_and(|key| destinations.contains_key(key)) {
                changes.removed += u32::from(archive(path, entry)?);
            } else {
                changes.removed += all.execute("DELETE FROM clips WHERE id = ?1 AND path = ?2 AND stamp IS ?3 AND trashed_at IS NULL",
                    params![entry.id, path_key(path), entry.stamp])? as u32;
            }
        }
        all.commit()?;
        if !retry { self.last_scan.replace(Some(scan)); }
        Ok(changes)
    }
}

/// Whether a clip's file not being at `path` means the clip is gone, and
/// not only out of reach. The current root's identity was checked above.
fn says_gone(dir: &Path, path: &Path) -> bool {
    let Some(folder) = path.parent() else { return false };
    if path.starts_with(dir) {
        matches!(folder.try_exists(), Ok(false)) || std::fs::read_dir(folder).is_ok()
    } else {
        // A clip from another clip folder, kept from before: gone when the
        // folder it was in is still there without it. That folder missing
        // too is a drive that is not plugged in.
        std::fs::read_dir(folder).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(seconds: f64) -> Meta {
        Meta { seconds, width: 2560, height: 1440, fps: 60.0, codec: "h264".into(), audio_tracks: 3, bytes: 1000 }
    }

    fn library() -> Library {
        let lib = Library::in_memory().unwrap();
        let all = [Track::Game, Track::Chat, Track::Microphone];
        lib.add(Path::new("/c/CS2/CS2 2026-11-01 10-00-00.mp4"), "CS2", 100, &meta(30.0), &all).unwrap();
        lib.add(Path::new("/c/CS2/CS2 2026-11-02 10-00-00.mp4"), "CS2", 200, &meta(60.0), &all).unwrap();
        lib.add(Path::new("/c/Dota 2/Dota 2 2026-11-03 10-00-00.mp4"), "Dota 2", 300, &meta(45.0), &[Track::Game]).unwrap();
        lib
    }

    fn titles(clips: &[Clip]) -> Vec<&str> {
        clips.iter().map(|c| c.title.as_str()).collect()
    }

    #[test]
    fn clips_list_by_time_game_and_words() {
        let lib = library();
        let all = lib.list(&Filter::default()).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].game, "Dota 2", "newest first");
        assert_eq!(all[0].tracks, [Track::Game]);
        let oldest = lib.list(&Filter { order: Order::Oldest, ..Default::default() }).unwrap();
        assert_eq!(oldest[0].saved_at, 100);
        let cs = lib.list(&Filter { game: Some("CS2".into()), ..Default::default() }).unwrap();
        assert_eq!(cs.len(), 2);
        let found = lib.list(&Filter { search: "dota 11-03".into(), ..Default::default() }).unwrap();
        assert_eq!(titles(&found), ["Dota 2 2026-11-03 10-00-00"]);
        assert!(lib.list(&Filter { search: "100%".into(), ..Default::default() }).unwrap().is_empty());
        // The folders a clip is in, and its file type, are not its name.
        for path_only in ["/c", "mp4"] {
            assert!(lib.list(&Filter { search: path_only.into(), ..Default::default() }).unwrap().is_empty(), "{path_only}");
        }
        let id = all[0].id;
        lib.set_title(id, "Rampage").unwrap();
        assert_eq!(lib.list(&Filter { search: "RAMP".into(), ..Default::default() }).unwrap().len(), 1);
    }

    #[test]
    fn known_tracks_replace_a_guess_and_a_guess_never_replaces_them() {
        let lib = Library::in_memory().unwrap();
        let path = Path::new("/c/CS2/a.mp4");
        let two = Meta { audio_tracks: 2, ..meta(30.0) };
        let id = lib.put(path, "CS2", 100, &two, None, (None, None)).unwrap();
        assert_eq!(lib.get(id).unwrap().unwrap().tracks, [Track::Unknown; 2]);
        // The recorder says what they really are.
        lib.add(path, "CS2", 100, &two, &[Track::Game, Track::Chat]).unwrap();
        assert_eq!(lib.get(id).unwrap().unwrap().tracks, [Track::Game, Track::Chat]);
        lib.put(path, "CS2", 100, &two, None, (None, None)).unwrap();
        assert_eq!(lib.get(id).unwrap().unwrap().tracks, [Track::Game, Track::Chat]);
    }

    #[test]
    fn probe_timeouts_are_retried_without_touching_the_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("clip.mp4"), b"the clip").unwrap();
        let db = Library::in_memory().unwrap();
        db.rescan(dir.path(), |_| Err(ProbeError::Spawn(std::io::ErrorKind::TimedOut.into()))).unwrap();
        assert_eq!(db.rescan(dir.path(), real_size).unwrap().added, 1);
    }

    #[test]
    fn ambiguous_hard_links_never_inherit_the_wrong_edit() {
        let dir = tempfile::tempdir().unwrap();
        let (db, id, edit) = one_clip(dir.path());
        let original = db.live(id).unwrap().path;
        for name in ["a.mp4", "b.mp4"] { std::fs::hard_link(&original, dir.path().join(name)).unwrap(); }
        std::fs::remove_file(original).unwrap();
        assert_eq!(db.rescan(dir.path(), real_size).unwrap().moved, 0);
        drop(db);
        let db = Library::open(&dir.path().join("index/library.db")).unwrap();
        for _ in 0..2 {
            assert_eq!(db.rescan(dir.path(), real_size).unwrap(), Changes::default());
            assert_eq!(db.list(&Filter::default()).unwrap().len(), 2);
            let archived = db.db.query_row(&format!("SELECT {COLUMNS} FROM replaced_clips WHERE id=?1"), [id], clip).unwrap();
            assert_eq!(archived.edit.as_ref(), Some(&edit));
            assert_eq!(archived.notes, "no hits taken");
            for name in ["a.mp4", "b.mp4"] {
                assert!(db.by_path(&dir.path().join(name)).unwrap().unwrap().edit.is_none());
            }
        }
    }

    #[test]
    fn moving_over_an_indexed_file_keeps_the_source_and_archives_the_displaced_clip() {
        let dir = tempfile::tempdir().unwrap();
        let (db, id, mut edit) = one_clip(dir.path());
        edit.set_muted(2, true);
        db.set_edit(id, Some(&edit)).unwrap();
        db.set_title(id, "Original").unwrap();
        let mut source = db.live(id).unwrap();
        let target = dir.path().join("Hades/occupied.mp4");
        std::fs::write(&target, b"the clip").unwrap();
        db.rescan(dir.path(), real_size).unwrap();
        let displaced = db.by_path(&target).unwrap().unwrap().id;
        db.set_notes(displaced, "displaced").unwrap();
        std::fs::rename(&source.path, &target).unwrap();
        assert_eq!(db.rescan(dir.path(), |_| panic!("already indexed")).unwrap(),
            Changes { moved: 1, removed: 1, added: 0 });
        drop(db);
        let db = Library::open(&dir.path().join("index/library.db")).unwrap();
        assert_eq!(db.rescan(dir.path(), real_size).unwrap(), Changes::default());
        source.path = target;
        assert_eq!(db.live(id).unwrap(), source);
        assert!(db.get(displaced).unwrap().is_none());
        let notes: String = db.db.query_row("SELECT notes FROM replaced_clips WHERE id=?1", [displaced], |r| r.get(0)).unwrap();
        assert_eq!(notes, "displaced");
    }

    #[test]
    fn a_refused_file_is_not_read_again_until_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let broken = d.join("broken.mp4");
        std::fs::write(&broken, b"").unwrap();
        let reads = std::cell::Cell::new(0);
        let probe = |p: &Path| {
            reads.set(reads.get() + 1);
            if std::fs::metadata(p).unwrap().len() == 0 { Err(ProbeError::Invalid("empty".into())) } else { Ok(meta(12.0)) }
        };
        let lib = Library::open(&d.join("index/library.db")).unwrap();
        for _ in 0..3 {
            assert_eq!(lib.rescan(d, probe).unwrap(), Changes::default());
        }
        assert_eq!(reads.get(), 1);
        std::fs::write(&broken, b"now a video").unwrap();
        assert_eq!(lib.rescan(d, probe).unwrap(), Changes { added: 1, ..Default::default() });
        assert_eq!(reads.get(), 2);
    }

    #[test]
    fn migrating_a_v2_library_preserves_ids_and_removes_invented_track_labels() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("library.db");
        let db = Connection::open(&file).unwrap();
        db.execute_batch(SCHEMA_V1).unwrap();
        db.execute_batch(STEPS[0]).unwrap();
        db.execute_batch("PRAGMA user_version=2;
            INSERT INTO clips(id,path,game,saved_at,seconds,width,height,fps,bytes,tracks,notes)
            VALUES (47,'old.mp4','Game',1,5,320,240,30,1,'[\"game\",\"chat\",\"microphone\",\"game\"]','mine');").unwrap();
        drop(db);
        let db = Library::open(&file).unwrap();
        let old = db.get(47).unwrap().unwrap();
        assert_eq!(old.tracks, [Track::Unknown; 4]);
        assert_eq!(old.notes, "mine");
        db.forget(47).unwrap();
        assert!(db.add(Path::new("new.mp4"), "Game", 2, &meta(5.0), &[]).unwrap() > 47);
        assert!(file.with_extension("v2.db").exists());
    }

    #[test]
    fn simultaneous_first_opens_all_see_the_same_schema() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("library.db");
        let start = std::sync::Barrier::new(8);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    start.wait();
                    let db = Library::open(&file).unwrap();
                    assert!(db.list(&Filter::default()).unwrap().is_empty());
                });
            }
        });
    }

    #[test]
    fn the_index_says_which_layout_it_has() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("library.db");
        drop(Library::open(&file).unwrap());
        let lib = Library::open(&file).unwrap();
        let version: i64 = lib.db.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, SCHEMA_VERSION);
    }

    /// An index as Zenith 0.5 left it: version 1's table, with what a user
    /// had set on some of its clips.
    fn version_1_index(file: &Path) -> Edit {
        let db = Connection::open(file).unwrap();
        db.pragma_update(None, "journal_mode", "WAL").unwrap();
        db.execute_batch(SCHEMA_V1).unwrap();
        db.pragma_update(None, "user_version", 1).unwrap();
        let mut edit = Edit::new(30.5, 2);
        edit.split(10.0);
        let tracks = serde_json::to_string(&[Track::Game, Track::Chat]).unwrap();
        for n in 1..=40i64 {
            let named = (n % 4 == 0).then(|| format!("Named {n}"));
            let edited = (n % 5 == 0).then(|| serde_json::to_string(&edit).unwrap());
            db.execute(
                "INSERT INTO clips (path, game, title, saved_at, seconds, width, height, fps, bytes, favorite, tracks, edit)
                 VALUES (?1, 'CS2', ?2, ?3, 30.5, 2560, 1440, 60.0, ?4, ?5, ?6, ?7)",
                params![format!("/c/CS2/{n}.mp4"), named, n * 100, n * 1000, n % 3 == 0, tracks, edited],
            )
            .unwrap();
        }
        edit
    }

    #[test]
    fn an_index_from_version_1_keeps_everything() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("library.db");
        let edit = version_1_index(&file);
        let lib = Library::open(&file).unwrap();
        let version: i64 = lib.db.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let clips = lib.list(&Filter { order: Order::Oldest, ..Default::default() }).unwrap();
        assert_eq!(clips.len(), 40, "every row");
        for (clip, n) in clips.iter().zip(1..=40i64) {
            assert_eq!(clip.path, PathBuf::from(format!("/c/CS2/{n}.mp4")));
            assert_eq!(clip.title, if n % 4 == 0 { format!("Named {n}") } else { n.to_string() }, "titles");
            assert_eq!(clip.favorite, n % 3 == 0, "favourites");
            assert_eq!(clip.edit, (n % 5 == 0).then(|| edit.clone()), "edits");
            assert_eq!((clip.saved_at, clip.seconds, clip.bytes, clip.width, clip.fps), (n * 100, 30.5, n as u64 * 1000, 2560, 60.0));
            assert_eq!(clip.tracks, [Track::Game, Track::Chat]);
            assert_eq!((clip.tags.len(), clip.notes.as_str()), (0, ""), "what is new starts empty");
        }
        // What version 2 added can be used on a row that came from version 1.
        lib.set_tags(clips[0].id, &["ace".into()]).unwrap();
        lib.set_notes(clips[0].id, "the first one").unwrap();
        lib.trash(&[clips[1].id], 5).unwrap();
        drop(lib);
        // Opened again, nothing is moved a second time and nothing is lost.
        let lib = Library::open(&file).unwrap();
        let again = lib.list(&Filter { order: Order::Oldest, ..Default::default() }).unwrap();
        assert_eq!(again.len(), 39);
        assert_eq!((again[0].tags.as_slice(), again[0].notes.as_str()), (&["ace".to_string()][..], "the first one"));
        assert_eq!(lib.restore().unwrap(), 1);
    }

    #[test]
    fn a_copy_of_the_older_index_is_kept_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("library.db");
        version_1_index(&file);
        drop(Library::open(&file).unwrap());
        let copy = Connection::open(dir.path().join("library.v1.db")).unwrap();
        let (rows, version): (i64, i64) =
            (copy.query_row("SELECT COUNT(*) FROM clips", [], |r| r.get(0)).unwrap(), copy.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap());
        assert_eq!((rows, version), (40, 1));
        assert!(copy.prepare("SELECT tags FROM clips").is_err(), "the copy is the index as it was");
        // A new index has nothing to keep a copy of.
        let fresh = tempfile::tempdir().unwrap();
        drop(Library::open(&fresh.path().join("library.db")).unwrap());
        drop(Library::open(&fresh.path().join("library.db")).unwrap());
        assert_eq!(std::fs::read_dir(fresh.path()).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains(".v")).count(), 0);
    }

    #[test]
    fn an_index_from_before_the_layouts_were_numbered_is_version_1() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("library.db");
        version_1_index(&file);
        Connection::open(&file).unwrap().pragma_update(None, "user_version", 0).unwrap();
        let lib = Library::open(&file).unwrap();
        assert_eq!(lib.list(&Filter::default()).unwrap().len(), 40);
        assert!(lib.list(&Filter::default()).unwrap().iter().all(|c| c.tags.is_empty()));
    }

    #[test]
    fn an_older_zenith_can_still_add_to_a_newer_index() {
        // The recorder of the version before, still running after an update:
        // it writes the columns it knows.
        let lib = Library::in_memory().unwrap();
        lib.db
            .execute(
                "INSERT INTO clips (path, game, saved_at, seconds, width, height, fps, bytes, tracks) VALUES ('/c/a.mp4', 'CS2', 1, 2.0, 3, 4, 5.0, 6, '[]')",
                [],
            )
            .unwrap();
        let clip = &lib.list(&Filter::default()).unwrap()[0];
        assert_eq!((clip.tags.len(), clip.notes.as_str()), (0, ""));
    }

    #[test]
    fn tags_are_tidied_and_found_by_search() {
        assert_eq!(tags_from(" Ace, #Clutch ,ace,, 1v5   retake #x"), ["ace", "clutch", "1v5 retake", "x"]);
        assert!(tags_from(" , # ").is_empty());
        let lib = library();
        let all = lib.list(&Filter { order: Order::Oldest, ..Default::default() }).unwrap();
        let (first, second, dota) = (all[0].id, all[1].id, all[2].id);
        lib.set_tags(first, &["Ace".into(), "clutch".into()]).unwrap();
        lib.add_tags(&[first, second, dota], &["Funny".into(), "ace".into()]).unwrap();
        lib.set_notes(dota, "  Roshan steal with the whole team watching ").unwrap();
        assert_eq!(lib.get(first).unwrap().unwrap().tags, ["ace", "clutch", "funny"]);
        assert_eq!(lib.get(dota).unwrap().unwrap().notes, "Roshan steal with the whole team watching");

        let found = |search: &str| lib.list(&Filter { search: search.into(), order: Order::Oldest, ..Default::default() }).unwrap();
        let ids = |clips: Vec<Clip>| clips.iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(ids(found("clutch")), [first]);
        assert_eq!(ids(found("FUNNY cs2")), [first, second], "a tag and the game together");
        assert_eq!(ids(found("roshan")), [dota], "words in the notes");
        assert_eq!(ids(found("#clu")), [first], "a # looks among the tags only");
        assert!(found("#roshan").is_empty());
        assert!(found("#").is_empty());
        assert_eq!(ids(lib.list(&Filter { tag: Some("clutch".into()), ..Default::default() }).unwrap()), [first]);
        assert_eq!(lib.list(&Filter { tag: Some("clu".into()), ..Default::default() }).unwrap().len(), 0, "a whole tag, not a part");

        assert_eq!(
            lib.tags().unwrap(),
            [TagCount { tag: "ace".into(), clips: 3 }, TagCount { tag: "funny".into(), clips: 3 }, TagCount { tag: "clutch".into(), clips: 1 }]
        );
        lib.set_tags(first, &[]).unwrap();
        assert_eq!(lib.tags().unwrap().len(), 2);
    }

    #[test]
    fn clips_sort_by_date_length_and_size() {
        let lib = Library::in_memory().unwrap();
        // (name, saved at, seconds, bytes)
        for (name, at, seconds, bytes) in [("a", 100, 30.0, 500u64), ("b", 200, 10.0, 900), ("c", 300, 30.0, 100), ("d", 400, 20.0, 900)] {
            lib.add(Path::new(&format!("/c/{name}.mp4")), "CS2", at, &Meta { bytes, ..meta(seconds) }, &[]).unwrap();
        }
        let order = |order: Order| lib.list(&Filter { order, ..Default::default() }).unwrap().iter().map(|c| c.title.clone()).collect::<Vec<_>>().join("");
        assert_eq!(order(Order::Newest), "dcba");
        assert_eq!(order(Order::Oldest), "abcd");
        assert_eq!(order(Order::Longest), "cadb", "as long as each other: the newer first");
        assert_eq!(order(Order::Shortest), "bdca");
        assert_eq!(order(Order::Largest), "dbac");
        assert_eq!(order(Order::Smallest), "cadb");
        for (name, order) in [("oldest", Order::Oldest), ("longest", Order::Longest), ("shortest", Order::Shortest), ("largest", Order::Largest), ("smallest", Order::Smallest), ("newest", Order::Newest), ("", Order::Newest)] {
            assert_eq!(Order::named(name), order);
        }
    }

    #[test]
    fn a_trashed_clip_is_out_of_sight_until_it_is_restored() {
        let lib = library();
        let all = lib.list(&Filter::default()).unwrap();
        lib.set_tags(all[0].id, &["only".into()]).unwrap();
        lib.trash(&[all[0].id, all[1].id], 1234).unwrap();
        assert_eq!(lib.list(&Filter::default()).unwrap().len(), 1);
        assert_eq!(lib.shelves().unwrap(), [Shelf { game: "CS2".into(), clips: 1, latest: 100 }]);
        assert!(lib.tags().unwrap().is_empty());
        assert_eq!(lib.in_trash().unwrap().len(), 2);
        // One could not be moved after all: it alone comes back.
        lib.restore_some(&[all[1].id]).unwrap();
        assert_eq!(lib.list(&Filter::default()).unwrap().len(), 2);
        assert_eq!(lib.restore().unwrap(), 1);
        assert_eq!(lib.restore().unwrap(), 0);
        let back = lib.get(all[0].id).unwrap().unwrap();
        assert_eq!(back.tags, ["only"], "with what it had");
        assert!(lib.in_trash().unwrap().is_empty());
    }

    /// A clip folder with one Hades clip that has a favourite, a tag, notes
    /// and an edit.
    fn one_clip(d: &Path) -> (Library, i64, Edit) {
        std::fs::create_dir_all(d.join("Hades")).unwrap();
        std::fs::write(d.join("Hades/Hades 2026-11-20 21-04-33.mp4"), b"the clip").unwrap();
        let lib = Library::open(&d.join("index/library.db")).unwrap();
        lib.rescan(d, real_size).unwrap();
        let id = lib.list(&Filter::default()).unwrap()[0].id;
        let mut edit = Edit::new(12.0, 3);
        edit.split(4.0);
        lib.set_favorite(id, true).unwrap();
        lib.set_tags(id, &["boss".into()]).unwrap();
        lib.set_notes(id, "no hits taken").unwrap();
        lib.set_edit(id, Some(&edit)).unwrap();
        (lib, id, edit)
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn btrfs_reboot_preserves_the_index_and_rejects_a_different_volume() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path();
        let (db, id, _) = one_clip(dir);
        let saved = db.live(id).unwrap();
        let actual = root_identity(dir).unwrap();
        let stable = btrfs::identity(dir).unwrap().1;
        if !stable.starts_with("btrfs-") {
            // Other filesystems must not adopt a Btrfs binding.
            db.db.execute("UPDATE library_roots SET stable='btrfs-other:256'", []).unwrap();
            assert!(db.prepare_root(dir).is_err());
            return;
        }
        let inode = actual.split_once(':').unwrap().1;
        let old = format!("999999:{inode}");
        let reboot = || {
            db.db.execute("UPDATE library_roots SET identity=?1", [&old]).unwrap();
            db.db.execute("UPDATE clips SET stamp='999999'||substr(stamp,instr(stamp,':'))", []).unwrap();
        };
        reboot();
        // An interrupted Settings save must roll both changes back.
        assert!(db.select_root_with(dir, || Err(std::io::Error::other("cancelled"))).is_err());
        assert_eq!(db.known_root(dir).unwrap().as_ref(), Some(&old));
        assert!(db.live(id).is_err());
        db.prepare_root(dir).unwrap();
        assert_eq!(db.live(id).unwrap(), saved);
        reboot();
        assert_eq!(db.rescan(dir, |_| panic!("already indexed")).unwrap(), Changes::default());
        assert_eq!(db.live(id).unwrap(), saved);
        reboot();
        assert_eq!(db.open_clip(dir, &saved.path, |_| panic!("already indexed")).unwrap(), Some(saved.clone()));
        assert_eq!(db.known_root(dir).unwrap(), Some(actual));
        db.db.execute("UPDATE library_roots SET stable='btrfs-other:256'", []).unwrap();
        assert!(db.prepare_root(dir).is_err());
        assert!(db.check_destination(&saved.path).is_err());
        assert_eq!(db.rescan(dir, |_| panic!("wrong drive")).unwrap(), Changes::default());
        assert_eq!(db.get(id).unwrap(), Some(saved));
        db.db.execute("UPDATE library_roots SET stable=NULL", []).unwrap();
        reboot();
        assert!(db.prepare_root(dir).is_err(), "never enrol an already disconnected legacy root");
    }

    #[cfg(windows)]
    #[test]
    fn windows_directory_and_qt_paths_share_one_clip_and_root() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("Clips");
        let file = dir.join("Game").join("a.mp4");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"recording").unwrap();
        let qt = |p: &Path| PathBuf::from(p.to_string_lossy().replace('\\', "/"));
        let db = Library::in_memory().unwrap();
        db.select_root(&qt(&dir)).unwrap();
        assert_eq!(db.known_root(&dir).unwrap(), Some(root_identity(&dir).unwrap()));
        let id = db.add(&qt(&file), "Game", 1, &real_size(&file).unwrap(), &[]).unwrap();
        assert_eq!(db.rescan(&dir, real_size).unwrap(), Changes::default());
        assert_eq!(db.by_path(&file).unwrap().unwrap().id, id);
        assert_eq!(db.open_clip(&dir, &qt(&file), |_| panic!("already indexed")).unwrap().unwrap().id, id);
    }

    #[test]
    fn wheel_gain_round_trips_before_the_next_edit() {
        let dir = tempfile::tempdir().unwrap();
        let (lib, id, mut edit) = one_clip(dir.path());
        let mut expected = lib.live(id).unwrap();
        // Five wheel notches down from unity. The editor keeps this exact
        // float as its guard against a second window changing the clip.
        edit.set_volume(0, 95.0 * 0.01);
        lib.save_edit(&expected, &edit).unwrap();
        expected.edit = Some(edit.clone());
        assert_eq!(lib.live(id).unwrap().edit, expected.edit);
        edit.set_muted(0, true);
        lib.save_edit(&expected, &edit).unwrap();
        assert!(lib.save_edit(&expected, &edit).is_err());
        assert_eq!(lib.live(id).unwrap().edit, Some(edit));
    }

    #[test]
    fn failed_details_roll_back_and_stale_edits_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let (lib, id, mut edit) = one_clip(dir.path());
        let before = lib.live(id).unwrap();
        lib.db.execute_batch("CREATE TRIGGER refuse BEFORE UPDATE OF notes ON clips BEGIN SELECT RAISE(ABORT, 'disk full'); END;").unwrap();
        assert!(lib.set_details(&Details::from(&before), "new", &[], "new notes", true).is_err());
        assert_eq!(lib.live(id).unwrap(), before);
        edit.split(7.0);
        lib.save_edit(&before, &edit).unwrap();
        assert!(lib.save_edit(&before, &Edit::new(12.0, 3)).is_err());
        assert_eq!(lib.live(id).unwrap().edit, Some(edit));
    }

    #[test]
    fn concurrent_forms_merge_independent_fields_and_reject_conflicts_before_renaming() {
        let home = tempfile::tempdir().unwrap();
        let (db, id, _) = one_clip(home.path());
        let other = Library::open(&home.path().join("index/library.db")).unwrap();
        let before = Details::from(&db.live(id).unwrap());
        other.set_details(&before, &before.title, &["new".into()], "new notes", false).unwrap();
        db.set_details(&before, "my title", &before.tags, &before.notes, false).unwrap();
        let current = db.live(id).unwrap();
        assert_eq!(current.title, "my title");
        assert_eq!(current.tags, ["new"]);
        assert_eq!(current.notes, "new notes");
        let later = Details::from(&current);
        other.set_notes(id, "newest").unwrap();
        assert!(db.set_details(&later, "unsafe", &[], "conflict", true).is_err());
        assert!(db.set_details(&before, "stale", &before.tags, &before.notes, false).is_err());
        assert!(db.set_details(&before, &before.title, &[], &before.notes, false).is_err());
        assert!(current.path.exists());
        assert_eq!(db.live(id).unwrap().notes, "newest");
        db.set_details(&later, "safe", &later.tags, &later.notes, true).unwrap();
        let renamed = other.live(id).unwrap();
        assert!(renamed.path.ends_with("safe.mp4"));
        assert_eq!(renamed.notes, "newest");
        assert_eq!(renamed.tags, ["new"]);
        assert!(other.set_details(&later, "safe", &later.tags, &later.notes, true).is_err());
    }

    #[test]
    fn a_failed_details_transaction_rolls_back_the_file_rename() {
        let home = tempfile::tempdir().unwrap();
        let (db, id, _) = one_clip(home.path());
        let before = db.live(id).unwrap();
        db.db.execute_batch("CREATE TRIGGER refuse BEFORE UPDATE OF title ON clips BEGIN SELECT RAISE(ABORT, 'disk full'); END;").unwrap();
        assert!(db.set_details(&Details::from(&before), "moved", &[], "changed", true).is_err());
        assert_eq!(db.live(id).unwrap(), before);
        assert!(!before.path.with_file_name("moved.mp4").exists());
    }

    #[test]
    fn renaming_a_clip_can_rename_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let (lib, id, edit) = one_clip(d);
        let saved = lib.get(id).unwrap().unwrap().saved_at;

        let now = lib.rename_file(id, "  Flawless Hydra ").unwrap();
        assert_eq!(now, d.join("Hades/Flawless Hydra.mp4"));
        assert!(now.is_file() && !d.join("Hades/Hades 2026-11-20 21-04-33.mp4").exists());
        let clip = lib.get(id).unwrap().unwrap();
        assert_eq!((clip.title.as_str(), clip.path.as_path(), clip.game.as_str()), ("Flawless Hydra", now.as_path(), "Hades"));
        assert_eq!((clip.favorite, clip.tags.as_slice(), clip.notes.as_str(), clip.edit.as_ref()), (true, &["boss".to_string()][..], "no hits taken", Some(&edit)));
        assert_eq!(clip.saved_at, saved, "it keeps its day though the name no longer says it");
        // The folder agrees: a rescan has nothing to do, and it is still one clip.
        assert_eq!(lib.rescan(d, real_size).unwrap(), Changes::default());
        assert_eq!(lib.list(&Filter::default()).unwrap().len(), 1);

        // What a file cannot be called is kept as the name shown.
        let now = lib.rename_file(id, "Ace: 1v5?").unwrap();
        assert_eq!(now, d.join("Hades/Ace 1v5.mp4"));
        assert_eq!(lib.get(id).unwrap().unwrap().title, "Ace: 1v5?");
        // The same name again moves nothing.
        assert_eq!(lib.rename_file(id, "Ace: 1v5?").unwrap(), now);
        // A name another file has: this one gets a number, and keeps the name.
        std::fs::write(d.join("Hades/Taken.mp4"), b"another").unwrap();
        let now = lib.rename_file(id, "Taken").unwrap();
        assert_eq!(now, d.join("Hades/Taken (2).mp4"));
        assert_eq!(lib.get(id).unwrap().unwrap().title, "Taken");
        assert_eq!(std::fs::read(d.join("Hades/Taken.mp4")).unwrap(), b"another");
        // Only the capitals changed: that is this file, not a taken name.
        assert_eq!(lib.rename_file(id, "taken (2)").unwrap(), d.join("Hades/taken (2).mp4"));
        // No name: back to the file's, which stays.
        assert_eq!(lib.rename_file(id, "  ").unwrap(), d.join("Hades/taken (2).mp4"));
        assert_eq!(lib.get(id).unwrap().unwrap().title, "taken (2)");
        assert!(matches!(lib.rename_file(9999, "x"), Err(LibraryError::Missing)));
    }

    #[test]
    fn a_file_that_cannot_be_renamed_leaves_the_clip_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let (lib, id, _) = one_clip(d);
        std::fs::remove_file(d.join("Hades/Hades 2026-11-20 21-04-33.mp4")).unwrap();
        assert!(matches!(lib.rename_file(id, "Gone"), Err(LibraryError::Io(_))));
        let clip = lib.get(id).unwrap().unwrap();
        assert_eq!((clip.title.as_str(), clip.path), ("Hades 2026-11-20 21-04-33", d.join("Hades/Hades 2026-11-20 21-04-33.mp4")));
    }

    #[test]
    fn a_clip_moves_to_another_game_with_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let (lib, id, edit) = one_clip(d);
        let now = lib.move_to_game(id, d, "Hades: II™").unwrap();
        assert_eq!(now, d.join("Hades II/Hades 2026-11-20 21-04-33.mp4"));
        assert!(now.is_file());
        let clip = lib.get(id).unwrap().unwrap();
        assert_eq!((clip.game.as_str(), clip.favorite, clip.edit.as_ref()), ("Hades II", true, Some(&edit)));
        assert_eq!(lib.rescan(d, real_size).unwrap(), Changes::default(), "the folder says the same");
        assert_eq!(lib.shelves().unwrap()[0].game, "Hades II");
        // To the game it is in already: nothing moves.
        assert_eq!(lib.move_to_game(id, d, "Hades II").unwrap(), now);
        // From a folder within a folder, it lands directly under the game.
        std::fs::create_dir_all(d.join("Hades II/2026/best")).unwrap();
        std::fs::rename(&now, d.join("Hades II/2026/best/run.mp4")).unwrap();
        lib.rescan(d, real_size).unwrap();
        assert_eq!(lib.get(id).unwrap().unwrap().game, "Hades II");
        assert_eq!(lib.move_to_game(id, d, "Best of").unwrap(), d.join("Best of/run.mp4"));
    }

    #[test]
    fn clips_in_folders_within_folders_are_indexed_under_their_game() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("Hades/2026/November")).unwrap();
        std::fs::write(d.join("Hades/2026/November/run.mp4"), b"deep").unwrap();
        std::fs::write(d.join("Hades/top.mp4"), b"shallow one").unwrap();
        let lib = Library::open(&d.join("index/library.db")).unwrap();
        assert_eq!(lib.rescan(d, real_size).unwrap(), Changes { added: 2, ..Default::default() });
        assert_eq!(lib.shelves().unwrap(), [Shelf { game: "Hades".into(), clips: 2, latest: lib.shelves().unwrap()[0].latest }]);
        // Sorted into a deeper folder by hand: still the same clip.
        let id = lib.list(&Filter { search: "top".into(), ..Default::default() }).unwrap()[0].id;
        lib.set_title(id, "Kept").unwrap();
        std::fs::rename(d.join("Hades/top.mp4"), d.join("Hades/2026/top.mp4")).unwrap();
        assert_eq!(lib.rescan(d, real_size).unwrap(), Changes { moved: 1, ..Default::default() });
        assert_eq!(lib.get(id).unwrap().unwrap().title, "Kept");
    }

    #[test]
    fn shelves_count_clips_by_game() {
        let shelves = library().shelves().unwrap();
        assert_eq!(shelves[0], Shelf { game: "Dota 2".into(), clips: 1, latest: 300 });
        assert_eq!(shelves[1], Shelf { game: "CS2".into(), clips: 2, latest: 200 });
    }

    #[test]
    fn what_the_user_set_survives_a_second_add() {
        let lib = library();
        let id = lib.list(&Filter::default()).unwrap()[0].id;
        lib.set_favorite(id, true).unwrap();
        lib.set_title(id, "  Rampage  ").unwrap();
        let mut edit = Edit::new(45.0, 1);
        edit.split(10.0);
        lib.set_edit(id, Some(&edit)).unwrap();
        let again = lib.add(Path::new("/c/Dota 2/Dota 2 2026-11-03 10-00-00.mp4"), "Dota 2", 999, &meta(45.25), &[]).unwrap();
        assert_eq!(again, id);
        let clip = lib.get(id).unwrap().unwrap();
        assert_eq!((clip.title.as_str(), clip.favorite, clip.seconds, clip.saved_at), ("Rampage", true, 45.25, 300));
        assert_eq!(clip.edit, Some(edit));
        assert_eq!(lib.list(&Filter { favorites: true, ..Default::default() }).unwrap().len(), 1);
        lib.set_title(id, " ").unwrap();
        lib.set_edit(id, Some(&Edit::new(45.0, 1))).unwrap();
        let clip = lib.get(id).unwrap().unwrap();
        assert_eq!(clip.title, "Dota 2 2026-11-03 10-00-00");
        assert_eq!(clip.edit, Some(Edit::new(45.0, 1)), "a clip put back as recorded keeps that, whatever the settings start one at");
        lib.set_edit(id, None).unwrap();
        assert_eq!(lib.get(id).unwrap().unwrap().edit, None);
        lib.forget(id).unwrap();
        assert_eq!(lib.get(id).unwrap(), None);
    }

    #[test]
    fn a_rescan_follows_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("Hades")).unwrap();
        let a = d.join("Hades/Hades 2026-11-20 21-04-33.mp4");
        let b = d.join("Hades/broken.mp4");
        std::fs::write(&a, b"video").unwrap();
        std::fs::write(&b, b"").unwrap();
        let probe = |p: &Path| {
            if p.ends_with("broken.mp4") { Err(ProbeError::Invalid("empty".into())) } else { Ok(meta(12.0)) }
        };
        let lib = Library::open(&d.join("index/library.db")).unwrap();
        assert_eq!(lib.rescan(d, probe).unwrap(), Changes { added: 1, ..Default::default() });
        assert_eq!(lib.rescan(d, probe).unwrap(), Changes::default(), "nothing new the second time");
        let clip = &lib.list(&Filter::default()).unwrap()[0];
        assert_eq!((clip.game.as_str(), clip.seconds), ("Hades", 12.0));
        assert_eq!(clip.tracks, [Track::Unknown; 3]);
        std::fs::remove_file(&a).unwrap();
        assert_eq!(lib.rescan(d, probe).unwrap(), Changes { removed: 1, ..Default::default() });
        assert!(lib.list(&Filter::default()).unwrap().is_empty());
    }

    fn real_size(p: &Path) -> std::result::Result<Meta, ProbeError> {
        Ok(Meta { bytes: std::fs::metadata(p).unwrap().len(), ..meta(12.0) })
    }

    #[test]
    fn a_folder_that_cannot_be_read_forgets_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("Clips");
        std::fs::create_dir_all(d.join("Hades")).unwrap();
        std::fs::write(d.join("Hades/a.mp4"), b"video").unwrap();
        let lib = Library::open(&dir.path().join("library.db")).unwrap();
        lib.rescan(&d, real_size).unwrap();
        let id = lib.list(&Filter::default()).unwrap()[0].id;
        lib.set_title(id, "Kept").unwrap();
        // The drive is unplugged: the folder is not there at all.
        let away = dir.path().join("away");
        std::fs::rename(&d, &away).unwrap();
        assert_eq!(lib.rescan(&d, real_size).unwrap(), Changes::default());
        std::fs::rename(&away, &d).unwrap();
        assert_eq!(lib.rescan(&d, real_size).unwrap(), Changes::default());
        assert_eq!(lib.get(id).unwrap().unwrap().title, "Kept");
    }

    #[test]
    fn offline_staging_does_not_drop_edits_or_bind_the_wrong_volume() {
        let home = tempfile::tempdir().unwrap();
        let d = home.path().join("Clips");
        let p = d.join("Game/a.mp4");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"recording").unwrap();
        let file = home.path().join("library.db");
        let db = Library::open(&file).unwrap();
        db.rescan(&d, real_size).unwrap();
        let id = db.by_path(&p).unwrap().unwrap().id;
        db.set_title(id, "Important").unwrap();
        db.set_notes(id, "Keep").unwrap();
        let mut edit = Edit::new(12.0, 3);
        edit.set_muted(2, true);
        db.set_edit(id, Some(&edit)).unwrap();
        let saved = db.live(id).unwrap();
        drop(db);
        let away = home.path().join("away");
        std::fs::rename(&d, &away).unwrap();
        let db = Library::open(&file).unwrap();
        assert!(db.prepare_root(&d).is_err());
        assert!(!d.exists());
        std::fs::create_dir_all(d.join(".incoming-example")).unwrap();
        for f in [".hidden", "unrelated", "new.mp4"] {
            std::fs::write(d.join(f), b"unrelated").unwrap();
            assert!(db.prepare_root(&d).is_err());
            assert_eq!(db.rescan(&d, real_size).unwrap(), Changes::default());
        }
        // Upgrade with no recorded volume identity while offline.
        db.db.execute("DELETE FROM library_roots", []).unwrap();
        assert_eq!(db.rescan(&d, real_size).unwrap(), Changes::default());
        assert!(db.prepare_root(&d).is_err());
        std::fs::rename(&d, home.path().join("placeholder")).unwrap();
        std::fs::rename(&away, &d).unwrap();
        db.prepare_root(&d).unwrap();
        assert_eq!(db.rescan(&d, real_size).unwrap(), Changes::default());
        assert_eq!(db.live(id).unwrap(), saved);
        std::fs::remove_file(p).unwrap();
        assert_eq!(db.rescan(&d, real_size).unwrap().removed, 1);
    }

    #[test]
    fn imports_require_the_bound_game_drive_even_under_a_connected_parent() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("Media");
        let game = root.join("Imported");
        let drive = home.path().join("Away");
        let src = home.path().join("new.mp4");
        let wanted = game.join("new.mp4");
        std::fs::write(&src, b"video").unwrap();
        let db = Library::in_memory().unwrap();
        db.select_root(&game).unwrap();
        db.select_root(&root).unwrap();
        std::fs::rename(&game, &drive).unwrap();
        std::fs::create_dir(&game).unwrap();
        assert!(db.check_destination(&wanted).is_err());
        assert!(db.import(&root, "Imported", &src).is_err());
        assert_eq!(std::fs::read_dir(&game).unwrap().count(), 0);
        std::fs::write(&wanted, b"wrong drive").unwrap();
        assert!(db.import(&root, "Other", &wanted).is_err());
        std::fs::rename(&game, home.path().join("Placeholder")).unwrap();
        std::fs::rename(&drive, &game).unwrap();
        assert_eq!(db.import(&root, "Imported", &src).unwrap(), wanted);
        assert_eq!(db.rescan(&root, real_size).unwrap().added, 1);
        assert_eq!(db.rescan(&root, real_size).unwrap(), Changes::default());
        assert_eq!(std::fs::read(&wanted).unwrap(), b"video");
        assert!(db.by_path(&wanted).unwrap().is_some());
    }

    #[test]
    fn selecting_an_offline_folder_or_its_parent_preserves_all_clip_metadata() {
        let home = tempfile::tempdir().unwrap();
        let parent = home.path().join("Media");
        let d = parent.join("Clips");
        let p = d.join("Game/a.mp4");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"recording").unwrap();
        let db = Library::open(&home.path().join("library.db")).unwrap();
        db.rescan(&d, real_size).unwrap();
        let id = db.by_path(&p).unwrap().unwrap().id;
        db.set_title(id, "Important").unwrap();
        db.set_notes(id, "Keep").unwrap();
        let mut edit = Edit::new(12.0, 3);
        edit.set_muted(2, true);
        db.set_edit(id, Some(&edit)).unwrap();
        let saved = db.live(id).unwrap();

        let away = home.path().join("away");
        std::fs::rename(&d, &away).unwrap();
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let other = home.path().join("Other");
        db.select_root(&other).unwrap();
        assert_eq!(db.rescan(&other, real_size).unwrap(), Changes::default());
        assert!(db.select_root_with(&d, || panic!("cannot persist an offline selection")).is_err());
        assert!(db.select_root(&d.join("Game")).is_err());
        assert_eq!(db.rescan(&d, real_size).unwrap(), Changes::default());
        db.select_root(&parent).unwrap();
        assert_eq!(db.rescan(&parent, real_size).unwrap(), Changes::default());
        // A same-named substitute cannot replace the original row either.
        std::fs::write(&p, b"unrelated").unwrap();
        assert_eq!(db.rescan(&parent, |_| panic!("offline media was probed")).unwrap(), Changes::default());
        assert!(db.open_clip(&parent, &p, real_size).is_err());
        assert!(db.add(&p, "Game", 1, &meta(12.0), &[]).is_err());
        std::fs::rename(&d, home.path().join("placeholder")).unwrap();
        std::fs::rename(&away, &d).unwrap();
        db.select_root(&d).unwrap();
        assert_eq!(db.rescan(&d, real_size).unwrap(), Changes::default());
        assert_eq!(db.live(id).unwrap(), saved);
    }

    #[test]
    fn a_failed_settings_write_does_not_bind_a_folder() {
        let home = tempfile::tempdir().unwrap();
        let d = home.path().join("Clips");
        let db = Library::in_memory().unwrap();
        assert!(db.select_root_with(&d, || {
            assert!(d.is_dir());
            Err(std::io::Error::other("settings unavailable"))
        }).is_err());
        assert!(db.known_root(&d).unwrap().is_none());
    }

    #[test]
    fn migrating_an_all_renamed_v3_library_needs_matching_file_evidence() {
        let home = tempfile::tempdir().unwrap();
        let d = home.path().join("Clips");
        let p = d.join("Game/a.mp4");
        let new = d.join("Game/b.mp4");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"recording").unwrap();
        let file = home.path().join("library.db");
        let db = Library::open(&file).unwrap();
        db.rescan(&d, real_size).unwrap();
        let id = db.by_path(&p).unwrap().unwrap().id;
        db.set_title(id, "Important").unwrap();
        db.set_notes(id, "Keep").unwrap();
        let mut saved = db.live(id).unwrap();
        db.db.execute_batch("DROP TABLE library_roots; DROP INDEX clips_by_trash; PRAGMA user_version=3;").unwrap();
        drop(db);

        std::fs::rename(&p, &new).unwrap();
        let away = home.path().join("away");
        std::fs::rename(&d, &away).unwrap();
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"unrelated").unwrap();
        let db = Library::open(&file).unwrap();
        assert!(db.prepare_root(&d).is_err());
        assert_eq!(db.rescan(&d, real_size).unwrap(), Changes::default());
        assert!(db.known_root(&d).unwrap().is_none());
        std::fs::remove_file(&p).unwrap();
        let other = home.path().join("Other");
        db.select_root(&other).unwrap();
        assert_eq!(db.rescan(&other, real_size).unwrap(), Changes::default());
        assert_eq!(db.get(id).unwrap().as_ref(), Some(&saved));
        std::fs::rename(&d, home.path().join("placeholder")).unwrap();
        std::fs::rename(&away, &d).unwrap();
        db.prepare_root(&d).unwrap();
        assert_eq!(db.rescan(&d, real_size).unwrap(), Changes { moved: 1, ..Changes::default() });
        saved.path = new;
        assert_eq!(db.live(id).unwrap(), saved);
    }

    #[test]
    fn direct_registration_never_transfers_an_old_batch_or_edit() {
        for pending in [false, true] {
            let home = tempfile::tempdir().unwrap();
            let (db, id, _) = one_clip(home.path());
            let other = Library::open(&home.path().join("index/library.db")).unwrap();
            let path = db.live(id).unwrap().path;
            let batch = pending.then(|| db.trash(&[id], 1000).unwrap());
            if pending { assert!(other.add(&path, "Game", 2, &meta(12.0), &[]).is_err()); }
            std::fs::rename(&path, home.path().join("old")).unwrap();
            std::fs::write(&path, b"replacement").unwrap();
            let tracks = [Track::Unknown; 8];
            let fresh = other.add(&path, "Game", 2, &real_size(&path).unwrap(), &tracks).unwrap();
            assert_ne!(id, fresh);
            assert!(db.claim_trash(batch, 12000).unwrap().is_empty());
            let c = db.live(fresh).unwrap();
            assert!(c.notes.is_empty() && c.edit.is_none() && !c.favorite && c.tags.is_empty());
            assert_eq!(c.tracks, tracks);
            assert_eq!(db.db.query_row("SELECT notes FROM replaced_clips WHERE id=?1", [id], |r| r.get::<_,String>(0)).unwrap(), "no hits taken");
            assert_eq!(db.rescan(home.path(), real_size).unwrap(), Changes::default());
        }
    }

    #[test]
    fn an_empty_clip_folder_is_a_drive_that_is_not_there() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("Clips");
        std::fs::create_dir_all(d.join("Hades")).unwrap();
        std::fs::write(d.join("Hades/a.mp4"), b"video").unwrap();
        std::fs::write(d.join("Hades/b.mp4"), b"another").unwrap();
        let lib = Library::open(&dir.path().join("library.db")).unwrap();
        lib.rescan(&d, real_size).unwrap();
        let id = lib.list(&Filter::default()).unwrap()[0].id;
        lib.set_title(id, "Kept").unwrap();
        // Unmounted: the folder it was mounted on is there, with nothing in it.
        let away = dir.path().join("away");
        std::fs::rename(&d, &away).unwrap();
        std::fs::create_dir(&d).unwrap();
        assert_eq!(lib.rescan(&d, real_size).unwrap(), Changes::default());
        assert_eq!(lib.list(&Filter::default()).unwrap().len(), 2);
        std::fs::remove_dir(&d).unwrap();
        std::fs::rename(&away, &d).unwrap();
        assert_eq!(lib.rescan(&d, real_size).unwrap(), Changes::default());
        assert_eq!(lib.get(id).unwrap().unwrap().title, "Kept");
        // Deleted by hand, the game's folder still there: those are gone.
        std::fs::remove_file(d.join("Hades/a.mp4")).unwrap();
        std::fs::remove_file(d.join("Hades/b.mp4")).unwrap();
        assert_eq!(lib.rescan(&d, real_size).unwrap().removed, 2);
    }

    #[test]
    fn unrelated_scans_keep_edits_until_the_original_folder_can_reconcile_moves() {
        let home = tempfile::tempdir().unwrap();
        let old = home.path().join("Old");
        let new = home.path().join("New");
        let (db, id, mut edit) = one_clip(&old);
        edit.set_muted(2, true);
        db.set_edit(id, Some(&edit)).unwrap();
        let mut saved = db.live(id).unwrap();
        db.select_root(&new).unwrap();
        let renamed = old.join("Hades/renamed.mp4");
        std::fs::rename(&saved.path, &renamed).unwrap();
        assert_eq!(db.rescan(&new, real_size).unwrap(), Changes::default());
        drop(db);
        let db = Library::open(&old.join("index/library.db")).unwrap();
        assert_eq!(db.rescan(&new, real_size).unwrap(), Changes::default());
        assert_eq!(db.get(id).unwrap(), Some(saved.clone()));
        db.select_root(&old).unwrap();
        assert_eq!(db.rescan(&old, real_size).unwrap().moved, 1);
        saved.path = renamed;
        saved.title = "renamed".into();
        assert_eq!(db.live(id).unwrap(), saved);

        // A verified, unique cross-root move can still be reconciled.
        let target = new.join("again.mp4");
        std::fs::rename(saved.path, &target).unwrap();
        assert_eq!(db.rescan(&new, real_size).unwrap().moved, 1);
        assert_eq!(db.live(id).unwrap().path, target);
        assert_eq!(db.live(id).unwrap().edit, Some(edit));
    }

    #[test]
    fn a_clip_from_another_clip_folder_is_kept_while_that_folder_is_away() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("Old"), dir.path().join("New"));
        std::fs::create_dir_all(old.join("Hades")).unwrap();
        std::fs::create_dir_all(new.join("Celeste")).unwrap();
        std::fs::write(old.join("Hades/a.mp4"), b"from before").unwrap();
        std::fs::write(new.join("Celeste/b.mp4"), b"new").unwrap();
        let lib = Library::open(&dir.path().join("library.db")).unwrap();
        lib.rescan(&old, real_size).unwrap();
        lib.rescan(&new, real_size).unwrap();
        assert_eq!(lib.list(&Filter::default()).unwrap().len(), 2);
        // The old folder's drive is unplugged.
        let away = dir.path().join("away");
        std::fs::rename(&old, &away).unwrap();
        assert_eq!(lib.rescan(&new, real_size).unwrap(), Changes::default());
        std::fs::create_dir_all(old.join("Hades")).unwrap();
        assert_eq!(lib.rescan(&new, real_size).unwrap(), Changes::default());
        std::fs::rename(&old, dir.path().join("placeholder")).unwrap();
        // Back, and the clip deleted from it: only scanning Old confirms it.
        std::fs::rename(&away, &old).unwrap();
        std::fs::remove_file(old.join("Hades/a.mp4")).unwrap();
        assert_eq!(lib.rescan(&new, real_size).unwrap(), Changes::default());
        assert_eq!(lib.rescan(&old, real_size).unwrap().removed, 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_may_not_be_looked_into_forgets_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("Hades")).unwrap();
        std::fs::create_dir_all(d.join("Celeste")).unwrap();
        std::fs::write(d.join("Hades/a.mp4"), b"video").unwrap();
        std::fs::write(d.join("Celeste/b.mp4"), b"another").unwrap();
        let lib = Library::open(&d.join("library.db")).unwrap();
        lib.rescan(d, real_size).unwrap();
        let shut = |mode| std::fs::set_permissions(d.join("Hades"), std::fs::Permissions::from_mode(mode)).unwrap();
        shut(0o000);
        // Whoever may read everything (root) is not shut out by this.
        if std::fs::read_dir(d.join("Hades")).is_err() {
            assert_eq!(lib.rescan(d, real_size).unwrap(), Changes::default());
        }
        shut(0o755);
        assert_eq!(lib.list(&Filter::default()).unwrap().len(), 2);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_new_name_in_other_capitals_does_not_replace_another_clip() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("Hades")).unwrap();
        std::fs::write(d.join("Hades/Ace.mp4"), b"the first").unwrap();
        std::fs::write(d.join("Hades/ace.mp4"), b"the second one").unwrap();
        let lib = Library::open(&d.join("index/library.db")).unwrap();
        lib.rescan(d, real_size).unwrap();
        let first = lib.list(&Filter::default()).unwrap().into_iter().find(|c| c.path.ends_with("Ace.mp4")).unwrap().id;
        let now = lib.rename_file(first, "ace").unwrap();
        assert_eq!(now, d.join("Hades/ace (2).mp4"));
        assert_eq!(std::fs::read(&now).unwrap(), b"the first");
        assert_eq!(std::fs::read(d.join("Hades/ace.mp4")).unwrap(), b"the second one");
        // Its own name in other capitals is still just a rename.
        assert_eq!(lib.rename_file(first, "ACE (2)").unwrap(), d.join("Hades/ACE (2).mp4"));
    }

    #[test]
    fn a_second_window_cannot_settle_a_live_undo() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path();
        let writer = Library::open(&folder.join("db")).unwrap();
        std::fs::write(folder.join("video.mp4"), b"video").unwrap();
        writer.rescan(folder, real_size).unwrap();
        let id = writer.list(&Filter::default()).unwrap()[0].id;
        let batch = writer.trash(&[id], 1000).unwrap();
        let other = Library::open(&folder.join("db")).unwrap();
        assert!(other.claim_trash(None, 8000).unwrap().is_empty());
        assert_eq!(writer.undo_batch(batch).unwrap(), 1);
        assert_eq!(writer.undo_batch(batch).unwrap(), 0);
        let batch = writer.trash(&[id], 9000).unwrap();
        assert_eq!(other.claim_trash(None, 20000).unwrap().len(), 1);
        assert!(writer.claim_trash(Some(batch), 20001).unwrap().is_empty());
        assert_eq!(writer.undo_batch(batch).unwrap(), 0);
        writer.restore_some(&[id]).unwrap();
        let batch = writer.trash(&[id], 30000).unwrap();
        std::fs::write(folder.join("video.mp4"), b"different").unwrap();
        assert!(writer.claim_trash(Some(batch), 40000).unwrap().is_empty());
    }

    #[test]
    fn claimed_path_stays_reserved_and_an_expired_worker_cannot_delete_it() {
        let home = tempfile::tempdir().unwrap();
        let (db, id, _) = one_clip(home.path());
        let batch = db.trash(&[id], 1000).unwrap();
        assert!(!db.trash_due(10999).unwrap());
        assert!(db.trash_due(11000).unwrap());
        let c = db.claim_trash(Some(batch), 11000).unwrap().remove(0);
        assert!(db.claimed_file(&c, 11000).unwrap());
        assert!(!db.trash_due(611000).unwrap());
        assert!(db.trash_due(611001).unwrap());
        let next = db.claim_trash(None, 611001).unwrap().remove(0);
        db.finish_claim(id, 11000, true).unwrap();
        assert!(!db.claimed_file(&c, 11000).unwrap());
        assert!(db.claimed_file(&next, 611001).unwrap());
        std::fs::rename(&c.path, home.path().join("old")).unwrap();
        assert_ne!(db.export_path(&c.path).unwrap(), c.path);
        std::fs::write(&c.path, b"another export").unwrap();
        assert!(db.add(&c.path, "new", 7, &real_size(&c.path).unwrap(), &[]).is_err());
        assert!(!db.claimed_file(&next, 611001).unwrap());
        db.finish_claim(id, 611001, false).unwrap();
        db.rescan(home.path(), real_size).unwrap();
        let fresh = db.by_path(&c.path).unwrap().unwrap();
        assert_ne!(fresh.id, id);
        assert!(fresh.edit.is_none());
        assert!(db.in_trash().unwrap().is_empty());
    }

    fn touch(file: &Path) {
        let modified = file.metadata().unwrap().modified().unwrap() + std::time::Duration::from_secs(10);
        std::fs::File::options().write(true).open(file).unwrap().set_modified(modified).unwrap();
    }

    #[test]
    fn timestamp_changes_offer_explicit_recovery_after_reopening_and_protect_new_work() {
        let home = tempfile::tempdir().unwrap();
        let (db, id, mut edit) = one_clip(home.path());
        edit.set_muted(2, true);
        db.set_edit(id, Some(&edit)).unwrap();
        let original = db.live(id).unwrap();
        touch(&original.path);
        db.rescan(home.path(), real_size).unwrap();
        let fresh = db.by_path(&original.path).unwrap().unwrap();
        assert_ne!(fresh.id, id);
        assert!(fresh.edit.is_none());
        assert_eq!(db.recoverable().unwrap().get(&fresh.id), Some(&id));
        assert!(db.restore_previous(fresh.id, id + 123).is_err());
        let other = Library::open(&home.path().join("index/library.db")).unwrap();
        other.set_notes(fresh.id, "new work").unwrap();
        assert!(db.restore_previous(fresh.id, id).is_err());
        assert_eq!(db.live(fresh.id).unwrap().notes, "new work");
        other.set_notes(fresh.id, "").unwrap();
        other.restore_previous(fresh.id, id).unwrap();
        assert!(db.recoverable().unwrap().is_empty());
        assert_eq!(db.rescan(home.path(), real_size).unwrap(), Changes::default());
        assert_eq!(db.live(id).unwrap(), original);
    }

    #[test]
    fn same_length_replacements_and_stale_recovery_requests_keep_their_own_identity() {
        let home = tempfile::tempdir().unwrap();
        let (db, id, _) = one_clip(home.path());
        let path = db.live(id).unwrap().path;
        touch(&path);
        db.rescan(home.path(), real_size).unwrap();
        let fresh = db.by_path(&path).unwrap().unwrap();
        std::fs::write(&path, b"not same").unwrap();
        touch(&path);
        assert!(db.restore_previous(fresh.id, id).is_err());
        db.rescan(home.path(), real_size).unwrap();
        assert!(db.recoverable().unwrap().is_empty());
        let unrelated = db.by_path(&path).unwrap().unwrap();
        assert!(unrelated.edit.is_none() && unrelated.notes.is_empty());
        // Even identical bytes at the same path on another inode are not
        // enough to authorize recovery.
        std::fs::rename(&path, home.path().join("away")).unwrap();
        std::fs::write(&path, b"the clip").unwrap();
        touch(&path);
        db.rescan(home.path(), real_size).unwrap();
        assert!(db.recoverable().unwrap().is_empty());
    }

    #[test]
    fn replacements_do_not_reuse_clip_identity_or_edits() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("Clips");
        std::fs::create_dir(&folder).unwrap();
        let a = folder.join("a.mp4");
        let b = folder.join("b.mp4");
        std::fs::write(&a, b"one").unwrap();
        let db = Library::in_memory().unwrap();
        db.rescan(&folder, real_size).unwrap();
        let first = db.list(&Filter::default()).unwrap()[0].id;
        db.set_notes(first, "old notes").unwrap();
        std::fs::rename(&a, root.path().join("away")).unwrap();
        std::fs::write(&b, b"two").unwrap();
        assert_eq!(db.rescan(&folder, real_size).unwrap().moved, 0);
        let next = db.list(&Filter::default()).unwrap().remove(0);
        assert!(next.notes.is_empty());
        std::fs::write(&b, b"longer").unwrap();
        assert!(db.live(next.id).is_err());
        db.rescan(&folder, real_size).unwrap();
        let last = db.list(&Filter::default()).unwrap().remove(0);
        assert_eq!(last.bytes, 6);
        assert_ne!(last.id, next.id);
        db.forget(last.id).unwrap();
        db.rescan(&folder, real_size).unwrap();
        assert!(db.set_title(last.id, "stale").is_err());
    }

    #[test]
    fn a_direct_open_does_not_wait_for_an_unrelated_probe() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("Clips");
        std::fs::create_dir(&dir).unwrap();
        let db_path = home.path().join("library.db");
        let scanner = Library::open(&db_path).unwrap();
        let indexed = dir.join("indexed.mp4");
        std::fs::write(&indexed, b"indexed").unwrap();
        scanner.rescan(&dir, real_size).unwrap();
        let slow = dir.join("slow.mp4");
        std::fs::write(&slow, b"slow").unwrap();
        let (entered, ready) = std::sync::mpsc::channel();
        let (resume, blocked) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let root = &dir;
            scope.spawn(move || {
                scanner.rescan(root, |p| {
                    assert_eq!(p, slow);
                    entered.send(()).unwrap();
                    blocked.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
                    real_size(p)
                }).unwrap();
            });
            ready.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
            let db = Library::open(&db_path).unwrap();
            let clip = db.open_clip(&dir, &indexed, |_| panic!("already indexed")).unwrap().unwrap();
            assert_eq!(clip.path, indexed);
            let new = dir.join("new.mp4");
            std::fs::write(&new, b"new").unwrap();
            let clip = db.open_clip(&dir, &new, |p| {
                assert_eq!(p, new);
                // The recorder finishes registration during discovery.
                db.add(p, "Recorded", 123, &meta(9.0), &[Track::Chat]).unwrap();
                real_size(p)
            }).unwrap().unwrap();
            assert_eq!((clip.saved_at, clip.tracks), (123, vec![Track::Chat]));
            resume.send(()).unwrap();
        });
    }

    #[test]
    fn direct_opens_reject_missing_replaced_and_unavailable_files() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("Clips");
        let file = dir.join("clip.mp4");
        let db = Library::in_memory().unwrap();
        assert!(db.open_clip(&dir, &file, |_| panic!("missing")).is_err());
        assert!(!dir.exists());
        std::fs::create_dir(&dir).unwrap();
        let outside = home.path().join("outside.mp4");
        std::fs::write(&outside, b"outside").unwrap();
        assert!(db.open_clip(&dir, &outside, |_| panic!("outside")).is_err());
        std::fs::write(&file, b"clip").unwrap();
        let clip = db.open_clip(&dir, &file, real_size).unwrap().unwrap();
        db.set_notes(clip.id, "private").unwrap();
        let renamed = dir.join("renamed.mp4");
        std::fs::rename(&file, &renamed).unwrap();
        assert!(db.open_clip(&dir, &renamed, real_size).unwrap().is_none());
        db.rescan(&dir, real_size).unwrap();
        assert_eq!(db.open_clip(&dir, &renamed, real_size).unwrap().unwrap().notes, "private");
        std::fs::write(&renamed, b"replacement").unwrap();
        assert!(db.open_clip(&dir, &renamed, real_size).is_err());
        std::fs::rename(&dir, home.path().join("Disconnected")).unwrap();
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(&file, b"unrelated").unwrap();
        assert!(db.open_clip(&dir, &file, |_| panic!("different drive")).is_err());
    }

    #[test]
    fn idle_polls_notice_subfolders_retry_probes_and_eventually_reconcile_in_place_writes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let folder = root.join("Game");
        std::fs::create_dir(&folder).unwrap();
        let db = Library::in_memory().unwrap();
        db.rescan_if_due(root, real_size).unwrap();
        let file = folder.join("new.mp4");
        std::fs::write(&file, b"new").unwrap();
        // Make the changed directory time deterministic on coarse filesystems.
        db.last_scan.borrow_mut().as_mut().unwrap().folders[1].1 = Some(std::time::UNIX_EPOCH);
        db.rescan_if_due(root, |_| Err(ProbeError::Spawn(std::io::ErrorKind::TimedOut.into()))).unwrap();
        assert_eq!(db.rescan_if_due(root, real_size).unwrap().added, 1);
        let first = db.last_scan.borrow().as_ref().unwrap().at;
        std::fs::write(&file, b"changed in place").unwrap();
        db.rescan_if_due(root, |_| panic!("idle poll did not need a full walk")).unwrap();
        assert_eq!(db.last_scan.borrow().as_ref().unwrap().at, first);
        db.last_scan.borrow_mut().as_mut().unwrap().at -= std::time::Duration::from_secs(61);
        assert_eq!(db.rescan_if_due(root, real_size).unwrap().added, 1);
        assert_eq!(db.by_path(&file).unwrap().unwrap().bytes, 16);
    }

    #[test]
    fn a_bulk_move_of_clips_with_identical_samples_preserves_each_identity() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("Old");
        let new = dir.path().join("New");
        std::fs::create_dir(&old).unwrap();
        for i in 0..256 { std::fs::write(old.join(format!("{i}.mp4")), b"same").unwrap(); }
        let db = Library::in_memory().unwrap();
        db.rescan(dir.path(), real_size).unwrap();
        let before = db.list(&Filter::default()).unwrap();
        std::fs::rename(old, &new).unwrap();
        let changes = db.rescan(dir.path(), |_| panic!("a move does not require probing")).unwrap();
        assert_eq!(changes, Changes { moved: 256, ..Default::default() });
        for clip in before {
            assert_eq!(db.live(clip.id).unwrap().path, new.join(clip.path.file_name().unwrap()));
        }
    }

    #[test]
    fn a_moved_file_is_still_the_same_clip() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("Hades")).unwrap();
        std::fs::create_dir_all(d.join("Best of")).unwrap();
        std::fs::write(d.join("Hades/a.mp4"), b"the one that moves").unwrap();
        std::fs::write(d.join("Hades/b.mp4"), b"stays").unwrap();
        let lib = Library::open(&d.join("index/library.db")).unwrap();
        lib.rescan(d, real_size).unwrap();
        let id = lib.list(&Filter::default()).unwrap().iter().find(|c| c.path.ends_with("a.mp4")).unwrap().id;
        lib.set_favorite(id, true).unwrap();
        lib.set_title(id, "Ace").unwrap();
        std::fs::rename(d.join("Hades/a.mp4"), d.join("Best of/renamed.mp4")).unwrap();
        assert_eq!(lib.rescan(d, real_size).unwrap(), Changes { moved: 1, ..Default::default() });
        let clip = lib.get(id).unwrap().unwrap();
        assert_eq!((clip.title.as_str(), clip.favorite, clip.game.as_str()), ("Ace", true, "Best of"));
        assert_eq!(clip.path, d.join("Best of/renamed.mp4"));
        assert_eq!(lib.list(&Filter::default()).unwrap().len(), 2);
    }

    #[test]
    fn the_recorder_can_add_a_clip_while_a_rescan_reads_new_files() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("Hades")).unwrap();
        std::fs::write(d.join("Hades/a.mp4"), b"one").unwrap();
        std::fs::write(d.join("Hades/b.mp4"), b"another").unwrap();
        std::fs::write(d.join("Hades/saved.mp4"), b"just saved").unwrap();
        let index = dir.path().join("index/library.db");
        let lib = Library::open(&index).unwrap();
        // The recorder has the index open too. It does not wait long here,
        // so that being kept out shows as a failure and not as a slow test.
        let recorder = Library::open(&index).unwrap();
        recorder.db.busy_timeout(std::time::Duration::from_millis(100)).unwrap();
        let adds = std::cell::Cell::new(0);
        let probe = |p: &Path| {
            // While each file is read, the recorder files the clip it saved,
            // spelled as the folder's listing spells it (on Windows, with
            // backward slashes throughout).
            recorder.add(&d.join("Hades").join("saved.mp4"), "Hades", 500, &meta(20.0), &[Track::Game]).unwrap();
            adds.set(adds.get() + 1);
            real_size(p)
        };
        assert_eq!(lib.rescan(d, probe).unwrap(), Changes { added: 2, ..Default::default() }, "the one the recorder added is its own");
        assert_eq!(adds.get(), 3);
        let clips = lib.list(&Filter::default()).unwrap();
        assert_eq!(clips.len(), 3);
        let saved = clips.iter().find(|c| c.path.ends_with("saved.mp4")).unwrap();
        assert_eq!((saved.saved_at, saved.seconds, saved.tracks.as_slice()), (500, 20.0, &[Track::Game][..]), "as the recorder knows it");
        assert_eq!(lib.rescan(d, probe).unwrap(), Changes::default());
    }

    #[test]
    fn a_rescan_with_nothing_to_write_and_an_open_wait_for_no_writer() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("Hades")).unwrap();
        std::fs::write(d.join("Hades/a.mp4"), b"one").unwrap();
        let index = dir.path().join("index/library.db");
        let lib = Library::open(&index).unwrap();
        lib.rescan(d, real_size).unwrap();
        // Someone is in the middle of a write to the index.
        let writer = Connection::open(&index).unwrap();
        writer.execute_batch("BEGIN IMMEDIATE; UPDATE clips SET notes = 'being written'").unwrap();
        let started = std::time::Instant::now();
        assert_eq!(lib.rescan(d, real_size).unwrap(), Changes::default());
        let window = Library::open(&index).unwrap();
        assert_eq!(window.list(&Filter::default()).unwrap().len(), 1);
        assert!(started.elapsed() < std::time::Duration::from_secs(3), "neither waited for the lock");
        writer.execute_batch("COMMIT").unwrap();
        assert_eq!(window.list(&Filter::default()).unwrap()[0].notes, "being written");
    }

    #[test]
    fn a_kept_edit_that_does_not_fit_the_file_is_not_handed_out() {
        let lib = library();
        let id = lib.list(&Filter::default()).unwrap()[0].id;
        let kept = |json: &str| {
            lib.db.execute("UPDATE clips SET edit = ?2 WHERE id = ?1", params![id, json]).unwrap();
            lib.get(id).unwrap().unwrap().edit
        };
        // Stretches that would make a trim panic are put right as it is read.
        let mut edit = kept(r#"{"duration":45.0,"segments":[{"start":44.99,"end":45.0},{"start":80.0,"end":20.0}],"gains":[{"volume":1.0,"muted":false}]}"#).unwrap();
        assert_eq!(edit, Edit::new(45.0, 1));
        edit.trim_end(0.0);
        edit.trim_start(45.0);
        // The file was replaced by a shorter one: the edit was of the other.
        let mut long = Edit::new(45.0, 1);
        long.trim_start(40.0);
        lib.set_edit(id, Some(&long)).unwrap();
        assert_eq!(lib.get(id).unwrap().unwrap().edit, Some(long));
        lib.add(Path::new("/c/Dota 2/Dota 2 2026-11-03 10-00-00.mp4"), "Dota 2", 300, &meta(12.0), &[Track::Game]).unwrap();
        let clip = lib.get(id).unwrap().unwrap();
        assert_eq!((clip.seconds, clip.edit), (12.0, None));
    }

    #[test]
    fn what_cannot_be_read_of_a_clip_is_kept_aside_before_it_is_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let (lib, id, edit) = one_clip(d);
        let aside = d.join("index/library.unread.jsonl");
        // What reads is simply replaced.
        lib.set_edit(id, Some(&edit)).unwrap();
        lib.set_tags(id, &["again".into()]).unwrap();
        assert!(!aside.exists());
        // An edit and tags as a newer Zenith might keep them.
        let newer = r#"{"version":9,"cuts":[[0,4]]}"#;
        lib.db.execute("UPDATE clips SET edit = ?2, tags = 'boss, flawless' WHERE id = ?1", params![id, newer]).unwrap();
        let clip = lib.get(id).unwrap().unwrap();
        assert_eq!((clip.edit, clip.tags.len()), (None, 0), "shown as a clip with neither");
        lib.set_edit(id, Some(&edit)).unwrap();
        lib.add_tags(&[id], &["new".into()]).unwrap();
        let clip = lib.get(id).unwrap().unwrap();
        assert_eq!((clip.edit, clip.tags.as_slice()), (Some(edit), &["new".to_string()][..]), "the clip can be worked on again");
        let lines: Vec<serde_json::Value> = std::fs::read_to_string(&aside).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0]["clip"].as_i64(), lines[0]["what"].as_str(), lines[0]["was"].as_str()), (Some(id), Some("edit"), Some(newer)));
        assert_eq!((lines[1]["what"].as_str(), lines[1]["was"].as_str()), (Some("tags"), Some("boss, flawless")));
        assert!(lines[0]["path"].as_str().unwrap().ends_with("Hades 2026-11-20 21-04-33.mp4"));
    }

    #[test]
    fn imports_do_not_invent_track_sources() {
        assert_eq!(guess_tracks(0), []);
        assert_eq!(guess_tracks(2), [Track::Unknown; 2]);
        assert_eq!(guess_tracks(3), [Track::Unknown; 3]);
    }
}
