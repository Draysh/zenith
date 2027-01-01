//! The editor's state for the screens: the clip being edited, its edit
//! with undo and redo, and exporting the result. The edit is kept in the
//! library as it changes, so closing the window loses nothing.

use zenith_core::config::Config;
use zenith_core::edit::{Edit, History};
use zenith_core::export::ffmpeg::{ExportError, Job, Picture, PublishedExport, Sound, run_identified};
use zenith_core::export::{Preset, Source, plan};
use zenith_core::library::{self as lib, Clip};
use zenith_core::paths;
use zenith_core::volumes::Volumes;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::pin::Pin;
use std::cell::OnceCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type Editor = super::EditorRust;

        /// Start editing a clip. Returns the state (see `state`), or `{}`
        /// when the clip is gone.
        #[qinvokable]
        fn open(self: Pin<&mut Editor>, id: i64) -> QString;
        /// The preview must not keep reading an old path after a move.
        #[qinvokable]
        fn source_current(self: &Editor) -> bool;
        /// Whether a handle or slider is held (between `grab` and `release`).
        #[qinvokable]
        fn held(self: &Editor) -> bool;
        /// `{duration, segments: [{start, end}], gains: [{volume, muted}],
        /// audioOffsetMs, kept, changed, canUndo, canRedo}` as JSON.
        #[qinvokable]
        fn state(self: &Editor) -> QString;

        /// Cut the kept stretch at `t` in two.
        #[qinvokable]
        fn split(self: Pin<&mut Editor>, t: f64) -> QString;
        /// Drop a kept stretch.
        #[qinvokable]
        fn remove(self: Pin<&mut Editor>, index: i32) -> QString;
        /// Move a stretch's start or end (while a handle is dragged: call
        /// `grab` first and `release` after, so the drag is one undo step).
        #[qinvokable]
        fn set_start(self: Pin<&mut Editor>, index: i32, t: f64) -> QString;
        #[qinvokable]
        fn set_end(self: Pin<&mut Editor>, index: i32, t: f64) -> QString;
        #[qinvokable]
        fn set_volume(self: Pin<&mut Editor>, track: i32, volume: f64) -> QString;
        #[qinvokable]
        fn set_muted(self: Pin<&mut Editor>, track: i32, muted: bool) -> QString;
        /// Put this clip's sound later (or, below zero, earlier) against
        /// its picture, in milliseconds. One small step after another (the
        /// wheel's notches, a key held down) is one step to undo, and is
        /// kept in the library when the stepping rests: `settle` says when.
        #[qinvokable]
        fn set_audio_offset(self: Pin<&mut Editor>, ms: i32) -> QString;
        /// The stepping of `setAudioOffset` has come to rest (or the page
        /// is going): what it came to is kept, and the next step is a new
        /// one to undo. Returns the state.
        #[qinvokable]
        fn settle(self: Pin<&mut Editor>) -> QString;
        #[qinvokable]
        fn discard(self: Pin<&mut Editor>);
        #[qinvokable]
        fn grab(self: Pin<&mut Editor>);
        #[qinvokable]
        fn release(self: Pin<&mut Editor>) -> QString;
        #[qinvokable]
        fn undo(self: Pin<&mut Editor>) -> QString;
        #[qinvokable]
        fn redo(self: Pin<&mut Editor>) -> QString;

        /// How loud the editor played last time, 0 to 1, and keeping it
        /// for the next.
        #[qinvokable]
        fn listening(self: &Editor) -> f64;
        #[qinvokable]
        fn set_listening(self: &Editor, volume: f64);

        /// Where playback at clip time `t` should be: `t`, the start of the
        /// next kept stretch, or -1 past the end of the last.
        #[qinvokable]
        fn playable(self: &Editor, t: f64) -> f64;

        /// What an export to a size would look like: `{width, height, fps,
        /// videoKbps, audioKbps, bytes}`, or `{error}` when it cannot fit.
        /// `megabytes` 0 means full quality.
        #[qinvokable]
        fn plan(self: &Editor, megabytes: i32) -> QString;
        /// Export the edit. `megabytes` 0 keeps full quality and the audio
        /// tracks apart, as a new clip in the library; otherwise the result
        /// fits that size, with one mixed track. `exportProgress` and
        /// `exportFinished` follow, each with the id of the clip it is
        /// about (-1 when there was no clip to export). One export runs at
        /// a time: a second is refused through `exportFinished`.
        #[qinvokable]
        fn export_start(self: Pin<&mut Editor>, megabytes: i32);
        #[qinvokable]
        fn export_cancel(self: &Editor);
        /// Whether an export is running (or still stopping after a cancel).
        #[qinvokable]
        fn export_busy(self: &Editor) -> bool;
        #[qinvokable]
        fn export_current(self: &Editor, path: &QString) -> bool;

        #[qsignal]
        fn export_progress(self: Pin<&mut Editor>, clip: i64, fraction: f64);
        /// `error` is empty when it worked.
        #[qsignal]
        fn export_finished(self: Pin<&mut Editor>, clip: i64, path: QString, bytes: f64, error: QString);
    }

    impl cxx_qt::Threading for Editor {}
}

#[derive(Default)]
pub struct EditorRust {
    clip: Option<Clip>,
    history: Option<History<Edit>>,
    /// The edit as it was when a handle was grabbed.
    grabbed: Option<Edit>,
    /// The sound's place is being stepped (see `set_audio_offset`): the
    /// steps so far are one state in the history, not yet in the library.
    nudging: bool,
    /// The library, opened once: every step of an edit is kept in it, on
    /// the window's thread, which opening it anew each time would hold up.
    db: OnceCell<lib::Library>,
    save_error: Option<String>,
    published: Option<(PublishedExport, Clip, Edit)>,
}

/// The export that is running: the flag that stops it. Kept apart from the
/// editor's own state so that `stop_export` can reach it once the window is
/// gone. The export takes it out again when it ends.
static EXPORT: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn export() -> std::sync::MutexGuard<'static, Option<Arc<AtomicBool>>> {
    // Whoever held it last only put a flag in or took one out.
    EXPORT.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Stop the export that is running, if one is, and wait for it to end: for
/// when the program is leaving. ffmpeg is stopped and what it had written
/// so far removed by the export itself; this waits for that, up to `most`.
pub fn stop_export(most: Duration) {
    let Some(cancel) = export().clone() else { return };
    cancel.store(true, Ordering::Relaxed);
    let until = Instant::now() + most;
    while export().is_some() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn library() -> Option<lib::Library> {
    lib::Library::open(&paths::data_dir().join("library.db")).inspect_err(|e| eprintln!("zenith-clips: {e}")).ok()
}

/// A name that is safe as a file name.
fn file_name(title: &str) -> String {
    zenith_core::games::folder_name(title)
}

impl EditorRust {
    fn edit(&self) -> Option<&Edit> {
        self.history.as_ref().map(History::now)
    }

    /// The window's own connection to the library (the export's thread
    /// opens one of its own).
    fn db(&self) -> Option<&lib::Library> {
        if self.db.get().is_none() { let _ = self.db.set(library()?); }
        self.db.get()
    }

    fn state(&self) -> String {
        self.state_json().to_string()
    }

    fn state_json(&self) -> Value {
        let (Some(history), Some(edit)) = (&self.history, self.edit()) else { return json!({}) };
        json!({
            "error": self.save_error,
            "duration": edit.duration,
            "segments": edit.segments,
            "gains": edit.gains,
            "audioOffsetMs": edit.audio_offset_ms,
            "kept": edit.kept(),
            "changed": edit.is_changed(),
            "canUndo": history.can_undo(),
            "canRedo": history.can_redo(),
        })
    }

    fn live_source(&self) -> Option<Clip> {
        let opened = self.clip.as_ref()?;
        let current = self.db()?.live(opened.id).ok()?;
        (opened.path == current.path && opened.tracks == current.tracks && opened.bytes == current.bytes).then_some(current)
    }

    // Compare both the actual draft (including unreleased handles) and the
    // persisted edit. An untouched clip can have default gains only in memory.
    fn matches_export(&self, source: &Clip, edit: &Edit) -> bool {
        self.edit() == Some(edit) && self.live_source().is_some_and(|live| {
            live.id == source.id && live.path == source.path && live.edit == source.edit
        })
    }

    /// Keep the edit in the library. Also one that is back at the clip as
    /// recorded: the clip then stays so, instead of starting again from the
    /// volumes the settings give a clip not edited yet.
    fn persist(&mut self) {
        let (Some(clip), Some(edit)) = (&self.clip, self.edit()) else { return };
        let edit = edit.clone();
        let result = self.db().ok_or(lib::LibraryError::Missing).and_then(|db| db.save_edit(clip, &edit));
        self.save_error = result.err().map(|e| format!("Edit not saved. {e}"));
        if self.save_error.is_none() && let Some(clip) = self.clip.as_mut() {
            clip.edit = Some(edit);
        }
    }

    /// End a run of sync steps: what they came to is kept in the library.
    /// Before anything else is done to the edit, so that it is a step of
    /// its own.
    fn settle(&mut self) {
        if std::mem::take(&mut self.nudging) || self.save_error.is_some() {
            self.persist();
        }
    }

    /// Change the edit. While a handle is grabbed the change replaces the
    /// current state; otherwise it is a step of its own.
    fn change(&mut self, f: impl FnOnce(&mut Edit)) -> String {
        self.settle();
        if let Some(history) = &mut self.history {
            let mut next = history.now().clone();
            f(&mut next);
            if self.grabbed.is_some() {
                history.amend(next);
            } else {
                history.push(next);
                self.persist();
            }
        }
        self.state()
    }

    fn source(&self) -> Option<Source> {
        let (clip, edit) = (self.clip.as_ref()?, self.edit()?);
        Some(Source { width: clip.width, height: clip.height, fps: clip.fps, seconds: edit.kept(), has_audio: edit.audible() })
    }
}

impl ffi::Editor {
    fn open(mut self: Pin<&mut Self>, id: i64) -> QString {
        let mut this = self.as_mut().rust_mut();
        // The clip open until now keeps what its last steps came to.
        this.settle();
        let clip = this.db().and_then(|db| db.live(id).ok());
        this.published = None;
        this.grabbed = None;
        this.history = clip.as_ref().map(|c| {
            // An edit kept for a file that has since changed length is dropped.
            let fits = |e: &Edit| (e.duration - c.seconds).abs() < 0.5 && e.gains.len() == c.tracks.len();
            History::new(c.edit.clone().filter(fits).unwrap_or_else(|| {
                // A clip not edited before starts at the volumes the
                // settings give each kind of track. From its first change
                // on, its volumes are its own.
                let mut edit = Edit::new(c.seconds, c.tracks.len());
                let start = Config::load_usable(&paths::config_file()).editor;
                for (i, track) in c.tracks.iter().enumerate() {
                    edit.set_volume(i, start.initial_volume(*track));
                }
                edit
            }))
        });
        this.save_error = None;
        this.clip = clip;
        let mut state = this.state_json();
        if let Some(clip) = &this.clip {
            state["clip"] = super::library::clip_json(clip);
        }
        QString::from(&state.to_string())
    }

    fn source_current(&self) -> bool {
        self.rust().live_source().is_some()
    }

    fn state(&self) -> QString {
        QString::from(&self.rust().state())
    }

    fn held(&self) -> bool {
        self.rust().grabbed.is_some()
    }

    fn split(mut self: Pin<&mut Self>, t: f64) -> QString {
        QString::from(&self.as_mut().rust_mut().change(|e| {
            e.split(t);
        }))
    }

    fn remove(mut self: Pin<&mut Self>, index: i32) -> QString {
        QString::from(&self.as_mut().rust_mut().change(|e| {
            e.remove(index.max(0) as usize);
        }))
    }

    fn set_start(mut self: Pin<&mut Self>, index: i32, t: f64) -> QString {
        QString::from(&self.as_mut().rust_mut().change(|e| {
            e.set_start(index.max(0) as usize, t);
        }))
    }

    fn set_end(mut self: Pin<&mut Self>, index: i32, t: f64) -> QString {
        QString::from(&self.as_mut().rust_mut().change(|e| {
            e.set_end(index.max(0) as usize, t);
        }))
    }

    fn set_volume(mut self: Pin<&mut Self>, track: i32, volume: f64) -> QString {
        QString::from(&self.as_mut().rust_mut().change(|e| e.set_volume(track.max(0) as usize, volume)))
    }

    fn set_muted(mut self: Pin<&mut Self>, track: i32, muted: bool) -> QString {
        QString::from(&self.as_mut().rust_mut().change(|e| e.set_muted(track.max(0) as usize, muted)))
    }

    fn set_audio_offset(mut self: Pin<&mut Self>, ms: i32) -> QString {
        let mut this = self.as_mut().rust_mut();
        // Held with something else: part of that hold, as any change is.
        if this.grabbed.is_some() {
            return QString::from(&this.change(|e| e.set_audio_offset(ms)));
        }
        let this = &mut *this;
        if let Some(history) = this.history.as_mut() {
            let mut next = history.now().clone();
            next.set_audio_offset(ms);
            // The first step of a run is a step to undo; the ones after it
            // move that step along. `settle` ends the run and keeps it.
            if this.nudging {
                history.amend(next);
            } else if next != *history.now() {
                // (A step that changes nothing, at the furthest the sound
                // goes, starts no run: there would be no step to move along.)
                history.push(next);
                this.nudging = true;
            }
        }
        QString::from(&this.state())
    }

    fn settle(mut self: Pin<&mut Self>) -> QString {
        let mut this = self.as_mut().rust_mut();
        this.settle();
        QString::from(&this.state())
    }

    fn discard(mut self: Pin<&mut Self>) {
        let mut this = self.as_mut().rust_mut();
        this.published = None;
        this.clip = None;
        this.history = None;
        this.grabbed = None;
        this.nudging = false;
        this.save_error = None;
    }

    fn grab(mut self: Pin<&mut Self>) {
        let mut this = self.as_mut().rust_mut();
        this.settle();
        this.grabbed = this.edit().cloned();
    }

    fn release(mut self: Pin<&mut Self>) -> QString {
        let mut this = self.as_mut().rust_mut();
        this.settle();
        if let (Some(before), Some(history)) = (this.grabbed.take(), this.history.as_mut()) {
            // The whole drag becomes one step from where it began.
            let after = history.now().clone();
            history.amend(before);
            history.push(after);
        }
        this.persist();
        QString::from(&this.state())
    }

    fn undo(mut self: Pin<&mut Self>) -> QString {
        let mut this = self.as_mut().rust_mut();
        this.settle();
        if let Some(history) = this.history.as_mut() {
            history.undo();
        }
        this.persist();
        QString::from(&this.state())
    }

    fn redo(mut self: Pin<&mut Self>) -> QString {
        let mut this = self.as_mut().rust_mut();
        this.settle();
        if let Some(history) = this.history.as_mut() {
            history.redo();
        }
        this.persist();
        QString::from(&this.state())
    }

    fn listening(&self) -> f64 {
        Volumes::load(&Volumes::file()).listening
    }

    fn set_listening(&self, volume: f64) {
        let mut kept = Volumes::load(&Volumes::file());
        kept.listening = volume.clamp(0.0, 1.0);
        let _ = kept.save(&Volumes::file());
    }

    fn playable(&self, t: f64) -> f64 {
        self.rust().edit().and_then(|e| e.playable(t)).unwrap_or(-1.0)
    }

    fn plan(&self, megabytes: i32) -> QString {
        let Some(source) = self.rust().source() else { return QString::from("{}") };
        let value: Value = if megabytes <= 0 {
            json!({ "width": source.width, "height": source.height, "fps": source.fps, "full": true })
        } else {
            match plan(source, Preset::Custom { megabytes: megabytes as u32 }) {
                Ok(p) => json!({
                    "width": p.width, "height": p.height, "fps": p.fps,
                    "videoKbps": p.video_kbps, "audioKbps": p.audio_kbps,
                    "bytes": p.expected_bytes(source.seconds),
                }),
                Err(e) => json!({ "error": e.to_string() }),
            }
        };
        QString::from(&value.to_string())
    }

    fn export_start(mut self: Pin<&mut Self>, megabytes: i32) {
        self.as_mut().rust_mut().settle();
        self.as_mut().rust_mut().published = None;
        let this = self.rust();
        if let Some(error) = this.save_error.clone() {
            return self.export_finished(-1, QString::default(), 0.0, QString::from(&error));
        }
        if this.grabbed.is_some() {
            return self.export_finished(-1, QString::default(), 0.0, QString::from("Finish dragging before exporting."));
        }
        let clip = this.live_source().filter(|c| this.clip.as_ref().is_some_and(|old| old.edit == c.edit));
        let (Some(clip), Some(edit), Some(source)) = (clip, this.edit().cloned(), this.source()) else {
            let message = QString::from("This clip changed or is unavailable. Reopen it before exporting.");
            return self.export_finished(-1, QString::default(), 0.0, message);
        };
        let id = clip.id;
        if export().is_some() {
            let message = QString::from("Another export is still running. Try again when it has finished.");
            return self.export_finished(id, QString::default(), 0.0, message);
        }
        let clip_dir = Config::load_usable(&paths::config_file()).library.dir;
        let full = megabytes <= 0;
        let preset = Preset::Custom { megabytes: megabytes.max(1) as u32 };
        let (output, picture, sound, limit) = if full {
            // A new clip beside the one it was made from.
            let folder = clip.path.parent().map(PathBuf::from).unwrap_or(clip_dir);
            let wanted = folder.join(format!("{} (edit).mp4", file_name(&clip.title)));
            let Some(output) = this.db().and_then(|db| db.export_path(&wanted).ok()) else {
                return self.export_finished(id, QString::default(), 0.0, QString::from("Cannot check pending deletions. Try exporting again."));
            };
            (output, Picture::Full, Sound::Tracks, None)
        } else {
            let planned = match plan(source, preset) {
                Ok(p) => p,
                Err(e) => {
                    let message = QString::from(&e.to_string());
                    return self.export_finished(id, QString::default(), 0.0, message);
                }
            };
            let folder = clip_dir.parent().map(PathBuf::from).unwrap_or(clip_dir.clone()).join("Clip Exports");
            // Under the clip's name and nothing else. (Another export of
            // that name already there is kept: this one gets a number.)
            let name = format!("{}.mp4", file_name(&clip.title));
            (lib::free_path(&folder.join(name)), Picture::Fit(planned), Sound::Mixed, Some(preset.max_bytes()))
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let qt = self.qt_thread();
        *export() = Some(cancel.clone());
        std::thread::spawn(move || {
            use zenith_core::ipc::{self, Request};
            let answer = ipc::ask(&paths::socket(), &Request::Status, std::time::Duration::from_millis(500));
            let beside_game = ipc::status_result(answer).is_some_and(|status| status.game.is_some());
            let job = Job { input: clip.path.clone(), output: output.clone(), edit, picture, sound, beside_game };
            let progress_qt = qt.clone();
            let mut last = -1.0;
            let result = run_identified(&job, limit, &cancel, move |fraction: f64| {
                // A hundred steps are plenty for a bar.
                if fraction - last >= 0.01 || fraction >= 1.0 {
                    last = fraction;
                    let _ = progress_qt.queue(move |editor| editor.export_progress(id, fraction));
                }
            });
            let (published, error) = match result {
                Ok(file) => {
                    let output = &file.path;
                    let register = || -> Result<(), String> {
                        let db = library().ok_or("Cannot open the library.")?;
                        let meta = lib::probe(output).map_err(|e| e.to_string())?;
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
                        let new = db.add(output, &clip.game, now, &meta, &clip.tracks).map_err(|e| e.to_string())?;
                        // Its starting volumes are already in the file.
                        db.set_edit(new, Some(&Edit::new(meta.seconds, clip.tracks.len()))).map_err(|e| e.to_string())
                    };
                    let error = if !file.current() {
                        "Export changed or disappeared. Export again before sharing.".to_string()
                    } else if full && let Err(why) = register() {
                        format!("File saved at {}. Could not finish indexing it. {why}", output.display())
                    } else {
                        String::new()
                    };
                    (Some(file), error)
                }
                Err(ExportError::Cancelled) => (None, "cancelled".to_string()),
                Err(e) => (None, e.to_string()),
            };
            // Ended, and its half-made files with it: nothing is left to stop.
            *export() = None;
            let _ = qt.queue(move |mut editor| {
                let (path, bytes) = published.as_ref().map(|file| (file.path.to_string_lossy().into_owned(), file.bytes as f64)).unwrap_or_default();
                // Check on the GUI thread at delivery, after any changes
                // that arrived while the finished job waited in the queue.
                let error = if error.is_empty() && !editor.rust().matches_export(&clip, &job.edit) {
                    format!("Saved an earlier edit at {path}. The clip changed. Export again to copy your latest changes.")
                } else {
                    error
                };
                if error.is_empty() {
                    editor.as_mut().rust_mut().published = published.map(|file| (file, clip, job.edit));
                }
                editor.export_finished(id, QString::from(&path), bytes, QString::from(&error));
            });
        });
    }

    fn export_cancel(&self) {
        if let Some(cancel) = export().as_ref() {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    fn export_busy(&self) -> bool {
        export().is_some()
    }

    fn export_current(&self, path: &QString) -> bool {
        let this = self.rust();
        this.published.as_ref().is_some_and(|(file, clip, edit)| {
            file.path == std::path::Path::new(&path.to_string()) && file.current() && this.matches_export(clip, edit)
        })
    }
}
