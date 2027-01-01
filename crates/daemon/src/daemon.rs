//! The daemon: it keeps the recorder running when it should be, saves a clip
//! when asked, files it under the game being played, and says so. Every
//! decision about the recorder is the supervisor's (in the core crate); this
//! is the part that owns the process, the socket and the timers.

use crate::control::{Control, Link};
use crate::hotkey::Hotkeys;
use crate::{feedback, host, server, tray};
use zenith_core::recorder::outputs;
use zenith_core::config::{Activation, Config};
use zenith_core::games::{DESKTOP, Game, Scanner, folder_name};
use zenith_core::ipc::{Request, Response, Status};
use zenith_core::library::{self, Library, Meta};
use zenith_core::paths;
use zenith_core::recorder::supervisor::{Problem, save_timeout};
use zenith_core::recorder::{self, Action, Event, State, Supervisor};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::sync::{mpsc, oneshot};

/// How often the processes are looked through for a game.
const SCAN_EVERY: Duration = Duration::from_secs(3);
/// A recorder younger than this may not be listening for the save signal
/// yet, and a signal nobody listens for would end it.
const READY_AFTER: Duration = Duration::from_millis(1500);
/// How long the recorder gets to stop by itself before it is killed.
const STOP_GRACE: Duration = Duration::from_secs(3);
/// How long capture goes on after the game's last process is gone. A crash,
/// or a match that ends with the game closing, is often the moment to clip.
pub const GAME_GRACE: Duration = Duration::from_secs(30);
/// A recorder that would not stay up is tried again this often, for as long
/// as capture is wanted: what was wrong at login may have settled since.
const RETRY_FAILED_EVERY: Duration = Duration::from_secs(120);
/// How long ffprobe gets to read a clip that was just filed.
const PROBE_WITHIN: Duration = Duration::from_secs(30);
/// Quit callers can defer an update, even while the daemon stays alive
/// to finish the save. This is not a deadline for the writer.
const QUIT_REPLY_WITHIN: Duration = Duration::from_secs(60);
/// Upper bound for an IPC client with no knowledge of the current
/// buffer size. The writer and filing have their own shorter deadlines.
pub const SAVE_REPLY_WITHIN: Duration = Duration::from_secs(40 * 60);

/// Usually a rename. Allow a cross-device copy at 20 MB/s and a probe.
fn filing_timeout(megabytes: u32) -> Duration {
    PROBE_WITHIN + Duration::from_secs(30 + u64::from(megabytes).div_ceil(20))
}

pub struct Options {
    pub config: PathBuf,
    pub socket: PathBuf,
    pub index: PathBuf,
    /// The recorder's program: `gpu-screen-recorder` (`zenith-rec` on
    /// Windows), or a stand-in for tests.
    pub recorder: String,
    /// How that program is told to save and to stop.
    pub control: Control,
    /// How long a save may take, instead of what the buffer's size gives.
    pub save_timeout: Option<Duration>,
    /// How long capture goes on after the game is gone: `GAME_GRACE`.
    pub game_grace: Duration,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    Waiting,
    Starting,
    Ready,
}

pub enum Msg {
    Devices { generation: u64, monitors: Vec<outputs::Output>, devices: Vec<outputs::AudioDevice> },
    MicrophoneChanged(u64),
    Readiness { generation: u64, state: Readiness },
    /// A line the recorder printed: the path of a clip it wrote.
    Line { generation: u64, line: String },
    Exited { generation: u64, ran: Duration, detail: String },
    AudioRoute { generation: u64, index: usize, paused: bool },
    /// The recorder said how it is recording.
    Way { generation: u64, way: String },
    Ipc(Request, oneshot::Sender<Response>),
    SaveTimeout(u64),
    RetryDue,
    /// Read the settings again, asked for by a signal. Windows has none:
    /// there it is only ever asked over the pipe.
    #[cfg_attr(windows, allow(dead_code))]
    Reload,
    Shutdown,
    /// A clip has been filed, or could not be.
    Filed(Filed),
    /// How taking the save hotkey went: the combination now held, or what
    /// is wrong with it, which the user is told. Windows holds one itself;
    /// on Linux the desktop gives one, and only ever says it is held.
    Hotkey(Result<String, String>),
    /// The desktop gives no save hotkey, and why (Linux). Not a fault:
    /// `zenithd save` bound to a key by hand works without one.
    #[cfg_attr(windows, allow(dead_code))]
    NoHotkey(String),
}

/// A clip the recorder wrote, after the work of filing it, which is done
/// aside: a clip folder on another disk makes it a copy of the whole file.
pub struct Filed {
    tracks: Vec<recorder::Track>,
    game: String,
    target: PathBuf,
    /// Why it could not be moved into the library; or, moved, what
    /// reading it gave.
    outcome: Result<Result<Meta, String>, String>,
    /// Who asked for this clip.
    waiting: Vec<oneshot::Sender<Response>>,
}

/// Move a clip the recorder wrote to its place in the library.
fn move_clip(db: &Library, written: &Path, target: &Path) -> std::io::Result<PathBuf> {
    // The game folder can itself be a registered removable volume. Never
    // create it or move a recording into the directory underneath it.
    db.check_destination(target).map_err(std::io::Error::other)?;
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder)?;
    }
    match library::publish(written, target) {
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            let actual = library::copy_to_new(written, target)?;
            let _ = std::fs::remove_file(written);
            Ok(actual)
        }
        other => other,
    }
}

// Journal only paths the current recorder has acknowledged, never a scan of
// the hidden directory. The receipt lives with the index, on a volume that
// may still be writable when the clips volume is full.
fn receipt(index: &Path, written: &Path, target: &Path) -> std::io::Result<PathBuf> {
    let dir = index.with_file_name("pending-recordings");
    std::fs::create_dir_all(&dir)?;
    let stamp = library::db::stamp(written).ok_or(std::io::ErrorKind::NotFound)?;
    let mut file = tempfile::Builder::new().prefix("clip-").suffix(".json").tempfile_in(dir)?;
    serde_json::to_writer(&mut file, &(written, target, stamp))?;
    file.as_file().sync_all()?;
    Ok(file.keep()?.1)
}

fn pending_recordings(index: &Path) -> Vec<std::fs::DirEntry> {
    let dir = index.with_file_name("pending-recordings");
    std::fs::read_dir(dir).into_iter().flatten().flatten().collect()
}

fn recover_recordings(db: &Library, files: Vec<std::fs::DirEntry>, active: Option<&Path>) {
    for entry in files {
        let path = entry.path();
        if path.is_symlink() || !entry.file_name().to_string_lossy().starts_with("clip-") || !path.is_file() {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let Ok((source, target, saved)) = serde_json::from_slice::<(PathBuf, PathBuf, String)>(&bytes) else { continue };
        let Some(stage) = source.parent() else { continue };
        if !stage.file_name().is_some_and(|n| n.to_string_lossy().starts_with(".incoming-"))
            || !source.is_absolute() || stage.parent() != target.parent().and_then(Path::parent)
            || source.is_symlink() || stage.is_symlink() || target.parent().is_some_and(Path::is_symlink)
        {
            continue;
        }
        // Check before even retiring an old receipt. An unrelated file on
        // the exposed mount point must not count as a successful move.
        if db.check_destination(&target).is_err() { continue; }
        if library::db::stamp(&source) != Some(saved) {
            // A missing drive may return later. Never file a replacement.
            if matches!(source.try_exists(), Ok(false)) && target.is_file() && stage.parent().is_some_and(Path::is_dir) {
                let _ = std::fs::remove_file(path);
            }
            continue;
        }
        match move_clip(db, &source, &target) {
            Ok(actual) => {
                log(format!("Recovered recording at {}", actual.display()));
                let _ = std::fs::remove_file(path);
                if Some(stage) != active { let _ = std::fs::remove_dir(stage); }
            }
            Err(e) => log(format!("Recording still available at {}. {e}", source.display())),
        }
    }
}

/// A session owns only its empty directory. Leave failed saves for recovery.
struct Staging(PathBuf);

impl Drop for Staging {
    fn drop(&mut self) {
        if std::fs::remove_dir(&self.0).is_err() && self.0.exists() {
            log(format!("Unfiled recordings retained for recovery in {}", self.0.display()));
        }
    }
}

/// Answer those waiting on a save.
fn tell(waiting: impl IntoIterator<Item = oneshot::Sender<Response>>, response: &Response) {
    for waiting in waiting {
        let _ = waiting.send(response.clone());
    }
}

/// What the task that owns the recorder's process is asked to do with it.
enum Order {
    Save,
    /// Ask zenith-rec to stop taking frames while its join finishes.
    FinishSave,
    Stop,
}

/// The sound cards, as the kernel lists them. `None` where it does not.
fn sound_cards() -> Option<String> {
    let list = std::env::var_os("ZENITH_SOUND_CARDS").map_or_else(|| PathBuf::from("/proc/asound/cards"), PathBuf::from);
    std::fs::read_to_string(list).ok()
}

/// When to ask the recorder for its sound devices again. Asking starts a
/// program, which every few seconds of a game costs more than reading the
/// kernel's list: a card that came or went is asked about at once, and
/// devices without one (Bluetooth) every `ASK_ANYWAY` looks.
struct SoundWatch {
    cards: Option<String>,
    looks: u32,
    /// Looks left at which to ask: a card is there before its devices are.
    soon: u32,
}

impl SoundWatch {
    const ASK_ANYWAY: u32 = 5;
    const AFTER_A_CHANGE: u32 = 3;

    fn new(cards: Option<String>) -> Self {
        Self { cards, looks: 0, soon: 0 }
    }

    fn due(&mut self, cards: Option<String>) -> bool {
        if cards != self.cards {
            self.cards = cards;
            self.soon = Self::AFTER_A_CHANGE;
        }
        self.looks += 1;
        if self.cards.is_some() && self.soon == 0 && self.looks < Self::ASK_ANYWAY {
            return false;
        }
        self.soon = self.soon.saturating_sub(1);
        self.looks = 0;
        true
    }
}

/// Dropping the probe task also stops its subprocess. A hung hardware
/// query must not outlive a reconfiguration or hold up Quit.
async fn query(program: &str, question: &str) -> String {
    let mut command = tokio::process::Command::from(paths::command(program));
    command.arg(question).stdin(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true);
    match tokio::time::timeout(outputs::ASK_WITHIN, command.output()).await {
        Ok(Ok(out)) if out.status.success() || question == "--list-capture-options" => String::from_utf8_lossy(&out.stdout).into_owned(),
        _ => String::new(),
    }
}

struct Child {
    readiness: Readiness,
    microphone: Option<String>,
    microphone_missing: bool,
    output_fallback: bool,
    paused_audio: std::collections::BTreeSet<usize>,
    staging: std::sync::Arc<Staging>,
    root: PathBuf,
    display: String,
    buffer_secs: u32,
    tracks: Vec<recorder::Track>,
    generation: u64,
    /// Dropped, it means stop as well: the daemon let go of the recorder.
    orders: mpsc::UnboundedSender<Order>,
    done: tokio::task::JoinHandle<()>,
}

struct Daemon {
    opts: Options,
    cfg: Config,
    sup: Supervisor,
    scanner: Scanner,
    game: Option<Game>,
    /// The game that just ended, and until when capture goes on for it.
    lingering: Option<(String, Instant)>,
    /// Since when the recorder has been given up on.
    failed_since: Option<Instant>,
    /// The last reason for giving up that the user was told, so the same
    /// one is not told again at every retry.
    reported: Option<String>,
    /// Roughly how much the running recorder's buffer holds.
    buffer_megabytes: u32,
    filing: u32,
    /// Retry acknowledged but unfiled clips when a disconnected drive
    /// returns. Never take a receipt from an active publisher.
    recovery_needed: bool,
    recovery: Option<tokio::task::JoinHandle<()>>,
    /// Once the last writer has reported, outstanding filing work gets
    /// its own bounded wait. A later recorder may have a smaller buffer.
    file_until: tokio::time::Instant,
    /// The settings that were not valid when last read, as the user was told.
    ignored: Vec<String>,
    /// Capture switched on or off by hand, over what the settings say.
    forced: Option<bool>,
    acknowledged: bool,
    child: Option<Child>,
    probe: Option<tokio::task::JoinHandle<()>>,
    /// Closes once the previous recorder exits. A new probe can be cancelled
    /// without losing the obligation to wait for that recorder.
    stopping: Option<tokio::sync::watch::Receiver<()>>,
    generation: u64,
    save_seq: u64,
    /// The game being played when the shortcut was pressed.
    save_game: Option<String>,
    waiting: Vec<oneshot::Sender<Response>>,
    /// Who asked it to quit, answered once it has cleaned up.
    quitting: Vec<oneshot::Sender<Response>>,
    library: Library,
    clips_saved: u32,
    hotkeys: Hotkeys,
    /// What is wrong with the save hotkey, while something is.
    hotkey_problem: Option<String>,
    /// The save hotkey that is held, and why none is where none is.
    hotkey_held: Option<String>,
    hotkey_missing: Option<String>,
    /// How the recorder said it is recording, for the one running now.
    way: Option<String>,
    tx: mpsc::UnboundedSender<Msg>,
}

fn log(text: impl std::fmt::Display) {
    crate::warn(format_args!("zenithd: {text}"));
}

/// Read lines until the other end closes. Bytes that are not text (a device
/// name in another encoding) are replaced, not a reason to stop reading.
async fn each_line(from: impl AsyncRead + Unpin, mut each: impl FnMut(String)) {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    loop {
        line.clear();
        match from.read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => break,
            Ok(_) => each(String::from_utf8_lossy(&line).trim_end_matches(['\n', '\r']).to_string()),
        }
    }
}

impl Daemon {
    /// Manual On starts immediately, even when automatic capture would
    /// wait for a game window. Compare and launch using the same policy.
    fn launch_config(&self) -> Config {
        let mut cfg = self.cfg.clone();
        if self.forced == Some(true) {
            cfg.capture.activation = Activation::Always;
        }
        cfg
    }

    fn window_rules(&self) -> Vec<String> {
        if self.opts.control != Control::Stdin { return Vec::new(); }
        // Only settings that affect the command line. Changing a game's
        // display name should not throw away the replay buffer.
        recorder::args::for_zenith_rec(&self.launch_config(), &[])
    }

    fn wanted(&self) -> bool {
        self.acknowledged && self.forced.unwrap_or(match self.cfg.capture.activation {
            Activation::Always => true,
            Activation::Game => self.game.is_some() || self.lingering.is_some(),
        })
    }

    /// The game a clip saved now belongs to: the one running, or the one
    /// that just ended.
    fn game_name(&self) -> Option<String> {
        self.game.as_ref().map(|g| g.name.clone()).or_else(|| self.lingering.as_ref().map(|(name, _)| name.clone()))
    }

    /// Take in what a look through the processes found.
    fn saw(&mut self, game: Option<Game>) {
        if game != self.game {
            log(match &game {
                Some(g) => format!("game running: {}", g.name),
                None => "no game running".into(),
            });
            self.lingering = match (&self.game, &game) {
                (Some(ended), None) => Some((ended.name.clone(), Instant::now() + self.opts.game_grace)),
                _ => None,
            };
            self.game = game;
        }
        if self.lingering.as_ref().is_some_and(|(_, until)| Instant::now() >= *until) {
            self.lingering = None;
        }
    }

    /// A recorder that was given up on is tried again after a while.
    async fn retry_failed(&mut self) {
        if self.wanted() && self.failed_since.is_some_and(|since| since.elapsed() >= RETRY_FAILED_EVERY) {
            log("trying the recorder again");
            self.failed_since = None;
            self.apply(Event::Want(true)).await;
        }
    }

    /// Keep track of how long the recorder has been given up on.
    fn note_state(&mut self) {
        let failed = matches!(self.sup.state(), State::Failed { .. });
        self.failed_since = if failed { self.failed_since.or_else(|| Some(Instant::now())) } else { None };
    }

    /// Give the supervisor an event and carry out what it decides, including
    /// what follows from that.
    async fn apply(&mut self, event: Event) {
        let stopping = self.sup.stopping_after_save();
        let mut queue: VecDeque<Action> = self.sup.handle(event).into();
        // The stdin protocol orders Stop after Save and lets the join
        // finish. A signal to gpu-screen-recorder could interrupt the save,
        // so wait for its path before ending that process.
        if !stopping && self.sup.stopping_after_save() && self.opts.control == Control::Stdin
            && let Some(child) = &self.child
        {
            let _ = child.orders.send(Order::FinishSave);
        }
        while let Some(action) = queue.pop_front() {
            if let Some(next) = self.act(action).await {
                queue.extend(self.sup.handle(next));
            }
        }
    }

    async fn sync_wanted(&mut self) {
        let wanted = self.wanted();
        if wanted != self.sup.wanted() {
            log(if wanted { "capture starts" } else { "capture stops" });
            self.apply(Event::Want(wanted)).await;
        }
    }

    async fn act(&mut self, action: Action) -> Option<Event> {
        match action {
            Action::Spawn => {
                self.probe_devices();
                None
            }
            Action::Kill => {
                self.stop_child();
                None
            }
            Action::SignalSave => {
                let Some(child) = &self.child else { return Some(Event::SaveTimedOut) };
                // Queue Save synchronously, before a later Off can
                // retire this buffer or send FinishSave.
                if child.orders.send(Order::Save).is_err() { return Some(Event::SaveTimedOut); }
                self.save_seq += 1;
                let (tx, seq) = (self.tx.clone(), self.save_seq);
                let within = self.opts.save_timeout.unwrap_or_else(|| save_timeout(self.buffer_megabytes));
                tokio::spawn(async move {
                    tokio::time::sleep(within).await;
                    let _ = tx.send(Msg::SaveTimeout(seq));
                });
                None
            }
            Action::RetryIn(wait) => {
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(wait).await;
                    let _ = tx.send(Msg::RetryDue);
                });
                None
            }
            Action::ClipSaved(path) => {
                self.file_clip(&path);
                None
            }
            Action::Report(Problem::RecorderUnsteady(why)) => {
                // Nobody is waiting on this, and it goes on being restarted.
                let detail = format!("The recorder stops after a short while, again and again. It is started again each time; clips may be missing. It last said: {why}");
                log(format!("Capture keeps stopping: {detail}"));
                if self.cfg.feedback.notification {
                    feedback::problem("Capture keeps stopping", &detail);
                }
                None
            }
            Action::Report(problem) => {
                let gave_up = matches!(problem, Problem::RecorderFailed(_));
                let (summary, detail) = match problem {
                    Problem::NotCapturing => (
                        "Nothing to clip",
                        match self.sup.state() {
                            State::Failed { reason } => format!("The recorder is not running: {reason}"),
                            State::Restarting { .. } => "The recorder stopped and is being restarted.".to_string(),
                            _ if self.forced == Some(false) => "Capture is switched off.".to_string(),
                            _ => "Capture runs while a game is running, and none was found.".to_string(),
                        },
                    ),
                    Problem::SaveFailed(why) => ("The clip was not saved", why),
                    Problem::RecorderFailed(why) | Problem::RecorderUnsteady(why) => ("Capture stopped", why),
                };
                log(format!("{summary}: {detail}"));
                self.answer(Response::Error { message: format!("{summary}: {detail}") });
                // Giving up for the same reason again, at a retry, is not news.
                let news = !gave_up || self.reported.as_deref() != Some(detail.as_str());
                if gave_up {
                    self.reported = Some(detail.clone());
                }
                if self.cfg.feedback.notification && news {
                    feedback::problem(summary, &detail);
                }
                None
            }
        }
    }

    /// Answer everyone waiting on a save.
    fn answer(&mut self, response: Response) {
        tell(self.waiting.drain(..), &response);
    }

    fn cancel_probe(&mut self) {
        if let Some(task) = self.probe.take() {
            task.abort();
        }
    }

    fn probe_devices(&mut self) {
        self.cancel_probe();
        self.generation += 1;
        self.way = None;
        let generation = self.generation;
        let recorder = self.opts.recorder.clone();
        let tx = self.tx.clone();
        let stopping = self.stopping.clone();
        let tracks_hotplug = self.opts.control == Control::Stdin;
        let mic = &self.cfg.audio;
        let named = (mic.microphone && mic.input_device != outputs::DEFAULT_INPUT).then(|| mic.input_device.clone());
        self.probe = Some(tokio::spawn(async move {
            if let Some(mut old) = stopping {
                let _ = old.changed().await;
            }
            let (video, audio) = tokio::join!(query(&recorder, "--list-capture-options"), query(&recorder, "--list-audio-devices"));
            let monitors = outputs::named(&video);
            let devices = outputs::parse_audio_devices(&audio);
            let present = named.as_ref().is_some_and(|id| outputs::microphone_available(id, &devices));
            if tx.send(Msg::Devices { generation, monitors, devices }).is_err() { return; }
            // zenith-rec follows a named input itself once opened. It can
            // silence and restore the track without losing the rolling video.
            if present && tracks_hotplug { return; }
            // A missing input is omitted from the command line. Rebuild the
            // stream layout on disconnect/reconnect, never on a default change.
            let Some(id) = named else { return };
            let mut watch = SoundWatch::new(sound_cards());
            loop {
                tokio::time::sleep(SCAN_EVERY).await;
                // One that is missing is waited for closely: every clip until
                // it is back goes without it.
                if !watch.due(sound_cards()) && present { continue; }
                let list = query(&recorder, "--list-audio-devices").await;
                if outputs::microphone_available(&id, &outputs::parse_audio_devices(&list)) != present {
                    let _ = tx.send(Msg::MicrophoneChanged(generation));
                    return;
                }
            }
        }));
    }

    fn spawn(&mut self, monitors: &[outputs::Output], devices: &[outputs::AudioDevice]) -> Result<(), String> {
        let root = self.cfg.library.dir.clone();
        if !root.is_absolute() { return Err("Choose an absolute clips folder.".into()); }
        self.library.prepare_root(&root).map_err(|e| e.to_string())?;
        let dir = tempfile::Builder::new().prefix(".incoming-").tempdir_in(&root)
            .map_err(|e| format!("Cannot create a recording folder in {}: {e}", root.display()))?.keep();
        let staging = std::sync::Arc::new(Staging(dir.clone()));

        let (source, native) = outputs::resolve(&self.cfg.capture.source, monitors);
        let display = monitors.iter().find(|m| m.name == source).map_or(source.as_str(), |m| m.label()).to_string();
        let mut cfg = self.launch_config();
        cfg.capture.source = source;
        let output = outputs::output_device(&cfg.audio.output_device, devices);
        let output_fallback = cfg.audio.output_device != output && recorder::tracks(&cfg).iter().any(|(track, _)| *track == recorder::Track::Output);
        cfg.audio.output_device = output;
        let microphone = cfg.audio.microphone.then(|| {
            let id = &cfg.audio.input_device;
            if id == outputs::DEFAULT_INPUT { return "system default".into(); }
            devices.iter().find(|d| d.name == *id && !d.label.is_empty()).map_or_else(|| id.clone(), |d| d.label.clone())
        });
        let microphone_missing = cfg.audio.microphone && !outputs::microphone_available(&cfg.audio.input_device, devices);
        if microphone_missing {
            log("Selected microphone unavailable. Recording without a microphone.");
            cfg.audio.microphone = false;
        }
        let args = recorder::args::command_line_for(&cfg, native, &dir, self.opts.control == Control::Stdin);
        self.buffer_megabytes = cfg.capture.buffer_megabytes(native, recorder::tracks(&cfg).len() as u32);
        let mut command = self.opts.control.command(&self.opts.recorder);
        command.args(&args).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        let mut child = command
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => format!("{} is not installed", self.opts.recorder),
                _ => format!("{} could not be started: {e}", self.opts.recorder),
            })?;
        let mut link: Link = self.opts.control.link(&mut child).ok_or("the recorder ended as it started")?;
        let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
            return Err("the recorder's output could not be read".into());
        };
        let generation = self.generation;
        // gpu-screen-recorder does not say how it records; it is always the
        // graphics card's own way. Zenith's recorder says, a moment on.
        self.way = (self.opts.control != Control::Stdin).then(|| format!("gpu-screen-recorder -> {}", cfg.capture.codec.as_str()));
        log(format!("recorder started (pid {}): {} {}", link.pid(), self.opts.recorder, args.join(" ")));
        crate::control::note_recorder(&self.opts.socket, link.pid());

        let tx = self.tx.clone();
        let lines = tokio::spawn(each_line(stdout, move |line| {
            let _ = tx.send(Msg::Line { generation, line });
        }));
        // The last thing it said is the best account of why it stopped.
        let last_words = Arc::new(Mutex::new(String::new()));
        let words = last_words.clone();
        let tx = self.tx.clone();
        let errors = tokio::spawn(each_line(stderr, move |line| {
            if !line.trim().is_empty() {
                *words.lock().unwrap_or_else(|e| e.into_inner()) = line.trim().to_string();
            }
            if let Some((index, state)) = line.split_once("audio-route track ").and_then(|(_, data)| data.split_once(' '))
                && let Ok(index) = index.parse::<usize>()
                && matches!(state.trim(), "paused" | "ready")
            {
                let _ = tx.send(Msg::AudioRoute { generation, index, paused: state.trim() == "paused" });
            }
            if let Some((_, value)) = line.rsplit_once("buffer-state ") {
                let state = match value {
                    "waiting" => Some(Readiness::Waiting),
                    "starting" => Some(Readiness::Starting),
                    "ready" => Some(Readiness::Ready),
                    _ => None,
                };
                if let Some(state) = state {
                    let _ = tx.send(Msg::Readiness { generation, state });
                }
            }
            if let Some(way) = recorder::way_from_line(&line) {
                let _ = tx.send(Msg::Way { generation, way });
            }
        }));

        // A signal recorder does not announce readiness. Apply the
        // startup grace here instead of delaying an accepted save until
        // after capture may have been switched off.
        if self.opts.control != Control::Stdin {
            let tx = self.tx.clone();
            tokio::spawn(async move {
                tokio::time::sleep(READY_AFTER).await;
                let _ = tx.send(Msg::Readiness { generation, state: Readiness::Ready });
            });
        }
        let (orders, mut ordered) = mpsc::unbounded_channel();
        let tx = self.tx.clone();
        let started = Instant::now();
        let done = tokio::spawn(async move {
            loop {
                tokio::select! {
                    status = child.wait() => {
                        // What it printed last is read by other tasks, and
                        // must be handed on before the news that it ended:
                        // a recorder may print a clip's path and end at
                        // once. A helper of its that lives on may hold the
                        // pipes open: what it said so far has to do.
                        let _ = tokio::time::timeout(Duration::from_millis(300), async move {
                            let _ = lines.await;
                            let _ = errors.await;
                        })
                        .await;
                        let said = last_words.lock().unwrap_or_else(|e| e.into_inner()).clone();
                        let status = status.map_or_else(|e| e.to_string(), |s| s.to_string());
                        let detail = if said.is_empty() { status } else { format!("{said} ({status})") };
                        let _ = tx.send(Msg::Exited { generation, ran: started.elapsed(), detail });
                        return;
                    }
                    order = ordered.recv() => match order {
                        Some(Order::Save) => link.save().await,
                        Some(Order::FinishSave) => link.stop().await,
                        // Asked to stop, or the daemon let go of it.
                        Some(Order::Stop) | None => break,
                    },
                }
            }
            link.stop().await;
            if tokio::time::timeout(STOP_GRACE, child.wait()).await.is_err() {
                let _ = child.start_kill();
                let _ = child.wait().await;
            }
        });
        let tracks = recorder::tracks(&cfg).into_iter().map(|t| t.0).collect();
        self.child = Some(Child {
            generation, orders, done, staging, tracks, root,
            microphone, microphone_missing, output_fallback,
            readiness: Readiness::Starting,
            display, buffer_secs: cfg.capture.buffer_secs, paused_audio: Default::default(),
        });
        Ok(())
    }

    /// Do not hold up status requests while the old process winds down.
    fn stop_child(&mut self) {
        self.cancel_probe();
        self.generation += 1;
        if let Some(child) = self.child.take() {
            let _ = child.orders.send(Order::Stop);
            let socket = self.opts.socket.clone();
            let (finished, stopping) = tokio::sync::watch::channel(());
            self.stopping = Some(stopping);
            tokio::spawn(async move {
                let _staging = child.staging;
                let _ = child.done.await;
                crate::control::forget_recorder(&socket);
                log("recorder stopped");
                drop(finished);
            });
        }
    }

    /// File a clip the recorder wrote: under its game, into the library.
    /// The moving and the reading are done aside and come back as
    /// `Msg::Filed`; whoever asked for the clip is answered then.
    fn file_clip(&mut self, written: &Path) {
        let Some(child) = &self.child else { return };
        let staging = child.staging.clone();
        let tracks = child.tracks.clone();
        let game = self.save_game.take().or_else(|| self.game_name()).unwrap_or_else(|| DESKTOP.into());
        let target = library::clip_path(&child.root, &game, chrono::Local::now());
        let pending = receipt(&self.opts.index, written, &target).map_err(|why| {
            log(format!("Cannot journal {} for automatic recovery. {why}", written.display()));
        }).ok();
        let waiting = std::mem::take(&mut self.waiting);
        if let Err(e) = self.library.prepare_root(&child.root).and_then(|_| self.library.check_destination(&target)) {
            self.recovery_needed |= pending.is_some();
            let message = format!("Recover the recording from {}. Filing failed: {e}", written.display());
            log(&message);
            tell(waiting, &Response::Error { message: message.clone() });
            if self.cfg.feedback.notification { feedback::problem("The clip could not be filed", &message); }
            return;
        }
        self.filing += 1;
        self.file_until = self.file_until.max(tokio::time::Instant::now() + filing_timeout(self.buffer_megabytes));
        let (tx, written, index) = (self.tx.clone(), written.to_path_buf(), self.opts.index.clone());
        tokio::spawn(async move {
            let (to, src) = (target.clone(), written.clone());
            let moved = tokio::task::spawn_blocking(move || {
                let _guard = staging;
                let db = Library::open(&index).map_err(std::io::Error::other)?;
                let actual = move_clip(&db, &src, &to)?;
                if let Some(path) = pending { let _ = std::fs::remove_file(path); }
                Ok(actual)
            }).await.unwrap_or_else(|e| Err(std::io::Error::other(e)));
            let (target, outcome) = match moved {
                Err(e) => (target, Err(format!("Recover the recording from {}. Filing failed: {e}", written.display()))),
                Ok(actual) => {
                    let file = actual.clone();
                    let read = tokio::time::timeout(PROBE_WITHIN, tokio::task::spawn_blocking(move || library::probe(&file).map_err(|e| e.to_string()))).await;
                    let result = match read {
                        Ok(Ok(read)) => read,
                        Ok(Err(e)) => Err(e.to_string()),
                        Err(_) => Err("ffprobe did not answer in time".to_string()),
                    };
                    (actual, Ok(result))
                }
            };
            let _ = tx.send(Msg::Filed(Filed { game, target, outcome, waiting, tracks }));
        });
    }

    fn retry_recovery(&mut self) {
        if !self.recovery_needed || self.filing != 0 || self.recovery.as_ref().is_some_and(|job| !job.is_finished()) {
            return;
        }
        let pending = pending_recordings(&self.opts.index);
        if pending.is_empty() {
            self.recovery_needed = false;
            return;
        }
        let index = self.opts.index.clone();
        let active = self.child.as_ref().map(|child| child.staging.clone());
        self.recovery = Some(tokio::task::spawn_blocking(move || {
            if let Ok(db) = Library::open(&index) {
                recover_recordings(&db, pending, active.as_ref().map(|stage| stage.0.as_path()));
            }
        }));
    }

    fn filed(&mut self, Filed { game, target, outcome, waiting, mut tracks }: Filed) {
        self.filing = self.filing.saturating_sub(1);
        if self.filing == 0 { self.file_until = tokio::time::Instant::now(); }
        let read = match outcome {
            Ok(read) => read,
            Err(why) => {
                self.recovery_needed = true;
                log(&why);
                tell(waiting, &Response::Error { message: why.clone() });
                if self.cfg.feedback.notification {
                    feedback::problem("The clip could not be filed", &why);
                }
                return;
            }
        };
        match &read {
            Ok(meta) => {
                if tracks.len() != meta.audio_tracks as usize {
                    log("Unexpected audio stream count. Using numbered tracks.");
                    tracks = library::db::guess_tracks(meta.audio_tracks);
                }
                let saved_at = library::saved_at(&target);
                if let Err(e) = self.library.add(&target, &folder_name(&game), saved_at, meta, &tracks) {
                    // The file is safe; the index is rebuilt from the folder.
                    log(format!("the clip is saved but not indexed: {e}"));
                }
                log(format!("clip saved: {} ({:.1} s)", target.display(), meta.seconds));
            }
            // Without ffprobe, or with a file it will not read, there is
            // nothing to index it with. The app looks through the folder
            // when it opens and takes the clip in once it can be read.
            Err(why) => log(format!("clip saved: {}; it could not be read, so the library takes it in later: {why}", target.display())),
        }
        self.clips_saved += 1;
        self.reported = None;
        tell(waiting, &Response::Saved { path: target.clone() });
        if self.cfg.feedback.sound {
            feedback::play_saved();
        }
        if self.cfg.feedback.notification {
            feedback::clip_saved(&game, read.as_ref().ok().map(|meta| meta.seconds), &target);
        }
    }

    /// Whether a clip is on its way: being written by the recorder, or
    /// being filed.
    fn saving(&self) -> bool {
        *self.sup.state() == State::Saving || self.filing > 0
    }

    /// Told to stop while a clip is on its way: wait for it, for a while,
    /// rather than throw it away. Nothing new is started meanwhile.
    async fn finish_saves(&mut self, rx: &mut mpsc::UnboundedReceiver<Msg>) {
        if !self.saving() {
            return;
        }
        log("a clip is being saved; stopping once it is");
        // No longer wanted: the recorder is stopped when its clip is out,
        // not started afresh.
        self.forced = Some(false);
        self.apply(Event::Want(false)).await;
        let defer = tokio::time::Instant::now() + QUIT_REPLY_WITHIN;
        let outer = tokio::time::Instant::now() + SAVE_REPLY_WITHIN;
        while self.saving() {
            // The original SaveTimeout message is still armed, whether
            // shutdown began with Quit, SIGTERM or the service manager.
            let until = if *self.sup.state() == State::Saving { outer } else { self.file_until };
            let until = if self.quitting.is_empty() { until } else { until.min(defer) };
            let Ok(Some(msg)) = tokio::time::timeout_at(until, rx.recv()).await else {
                if !self.quitting.is_empty() && !rx.is_closed() {
                    tell(self.quitting.drain(..), &Response::Error { message: "Still saving a clip. Retry the update later.".into() });
                    continue;
                }
                log("the clip took too long; stopping without it");
                break;
            };
            match msg {
                Msg::Ipc(Request::Quit, reply) => self.quitting.push(reply),
                Msg::Ipc(Request::Status, reply) => {
                    let _ = reply.send(Response::Status(self.status()));
                }
                Msg::Ipc(_, reply) => {
                    let _ = reply.send(Response::Error { message: "the daemon is shutting down".into() });
                }
                // Told a second time: now.
                Msg::Shutdown => break,
                Msg::Reload | Msg::RetryDue | Msg::Hotkey(_) | Msg::NoHotkey(_) => {}
                // What the recorder says and does, the save's timer, the filing.
                about_the_clip => {
                    self.on(about_the_clip).await;
                }
            }
        }
    }

    /// The supervisor requests a process before it exists. Only the current
    /// process can announce that it has something to save.
    fn not_ready(&self) -> Option<(&'static str, &'static str)> {
        if !self.acknowledged {
            return Some(("consent", "Finish setup in Zenith to enable recording."));
        }
        if self.sup.stopping_after_save() {
            let why = if self.sup.wanted() {
                "Finishing the current save before starting a fresh buffer."
            } else {
                "Stopping capture after the current save."
            };
            return Some(("stopping", why));
        }
        if *self.sup.state() != State::Capturing { return None; }
        match self.child.as_ref().map(|c| c.readiness) {
            None => Some(("checking", "Checking displays and audio devices. No replay is available yet.")),
            Some(Readiness::Waiting) => Some(("waiting", "Waiting up to two minutes for a game window. If none appears, the monitor will be recorded.")),
            Some(Readiness::Starting) => Some(("starting", "Waiting for the first replay frames.")),
            Some(Readiness::Ready) => None,
        }
    }

    fn status(&self) -> Status {
        let (state, detail) = match self.sup.state() {
            State::Idle => ("idle", None),
            State::Capturing => ("capturing", None),
            State::Saving => ("saving", None),
            State::Restarting { attempt } => ("restarting", Some(format!("attempt {attempt}"))),
            State::Failed { reason } => ("failed", Some(reason.clone())),
        };
        let (state, detail) = self.not_ready().map_or((state, detail), |(state, why)| (state, Some(why.into())));
        let mut notes: Vec<String> = detail.into_iter().collect();
        let mut audio_warning = false;
        if let Some(child) = &self.child {
            if !child.paused_audio.is_empty() {
                let names = child.paused_audio.iter().map(|&i| child.tracks[i].label()).collect::<Vec<_>>().join(", ");
                notes.push(format!("{names} may be silent. Check your devices and voice apps before sharing."));
                audio_warning = true;
            }
            if let Some(mic) = &child.microphone {
                if child.microphone_missing {
                    notes.push(format!("Microphone paused. {mic} is unavailable. Reconnect it or select another input."));
                    audio_warning = true;
                } else {
                    notes.push(format!("Microphone input: {mic}."));
                }
            }
            if child.output_fallback {
                notes.push("Selected speakers unavailable. Recording the system default output.".into());
                audio_warning = true;
            }
        }
        notes.extend(self.hotkey_problem.clone());
        // Looked up each time: it is changed in an editor, and says nothing.
        let set_in_desktop = (!cfg!(windows))
            .then(|| zenith_core::hotkey::set_in_desktop(&zenith_core::paths::settings_folder()))
            .flatten()
            .map(|(key, file)| zenith_core::hotkey::said_of_desktop(&key, &file));
        Status {
            state: state.into(),
            detail: (!notes.is_empty()).then(|| notes.join(" ")),
            game: self.game.as_ref().map(|g| g.name.clone()),
            forced: self.forced,
            audio_warning,
            display: self.child.as_ref().map(|c| {
                if self.way.as_ref().is_some_and(|way| way.starts_with("the game's window")) {
                    "game window".into()
                } else {
                    c.display.clone()
                }
            }),
            grace_secs: self.lingering.as_ref().filter(|_| self.forced.is_none() && self.cfg.capture.activation == Activation::Game)
                .map(|(_, until)| until.saturating_duration_since(Instant::now()).as_secs() as u32),
            buffer_secs: self.child.as_ref().map_or(self.cfg.capture.buffer_secs, |c| c.buffer_secs),
            clips_saved: self.clips_saved,
            recording: self.way.clone().filter(|_| matches!(state, "capturing" | "saving")),
            version: env!("CARGO_PKG_VERSION").into(),
            hotkey: set_in_desktop.clone().or_else(|| self.hotkey_held.clone()),
            hotkey_missing: self.hotkey_missing.clone().filter(|_| set_in_desktop.is_none()),
        }
    }

    /// Take in which settings were not valid, and say so when it is news.
    fn note_ignored(&mut self, ignored: Vec<String>, notify: bool) {
        if ignored != self.ignored && !ignored.is_empty() {
            // The rest of the settings count; these are at their defaults.
            let names = ignored.join(", ");
            log(format!("settings that are not valid were ignored: {names}"));
            if notify {
                feedback::problem("Some of Zenith's settings are not valid", &format!("Ignored, until they are fixed: {names}"));
            }
        }
        self.ignored = ignored;
    }

    /// Read the settings again, the way they are read at the start: one
    /// value that is not valid is left at its default and named, and does
    /// not keep the rest from counting. Only a file that cannot be read at
    /// all is refused, and the settings stay as they were.
    async fn reload(&mut self) -> Result<(), String> {
        let (cfg, ignored) = Config::load_lenient(&self.opts.config).map_err(|e| e.to_string())?;
        if cfg.library.dir != self.cfg.library.dir {
            cfg.check_folder().map_err(|e| e.to_string())?;
        }
        self.note_ignored(ignored, cfg.feedback.notification);
        // A new combination, or another try at one that could not be taken.
        if cfg.capture.hotkey != self.cfg.capture.hotkey || self.hotkey_problem.is_some() {
            self.hotkeys.set(&cfg.capture.hotkey);
        }
        if cfg != self.cfg {
            let rules = self.window_rules();
            let before = self.launch_config();
            self.cfg = cfg;
            log("settings reloaded");
            if !self.launch_config().capture.records_like(&before.capture) || self.cfg.audio != before.audio
                || self.cfg.library != before.library || rules != self.window_rules()
            {
                self.apply(Event::Reconfigure).await;
            }
        }
        // Setup may have completed without changing any settings.
        self.acknowledged = self.opts.index.with_file_name("welcomed").is_file();
        self.sync_wanted().await;
        Ok(())
    }

    /// Returns whether to keep running.
    async fn on(&mut self, msg: Msg) -> bool {
        match msg {
            Msg::Devices { generation, monitors, devices } => {
                if generation == self.generation && self.wanted() && self.child.is_none()
                    && *self.sup.state() == State::Capturing
                    && let Err(why) = self.spawn(&monitors, &devices)
                {
                    self.cancel_probe();
                    self.apply(Event::SpawnFailed(why)).await;
                }
            }
            Msg::MicrophoneChanged(generation) => {
                if self.child.as_ref().is_some_and(|c| c.generation == generation) {
                    self.apply(Event::Reconfigure).await;
                }
            }
            Msg::Readiness { generation, state } => {
                if let Some(child) = self.child.as_mut().filter(|c| c.generation == generation) {
                    child.readiness = state;
                }
            }
            Msg::Line { generation, line } => {
                let path = PathBuf::from(line.trim());
                let ours = self.child.as_ref().is_some_and(|c| c.generation == generation);
                if ours && self.child.as_ref().is_some_and(|c| path.parent() == Some(&c.staging.0)) && path.is_file() && !path.is_symlink() {
                    self.apply(Event::Saved(path)).await;
                } else if ours && let Some(why) = recorder::save_failure_from_line(&line) {
                    // Said at once, and the recorder left running: waiting
                    // for the save's time to run out would end it too.
                    log(format!("the recorder could not save the clip: {why}"));
                    self.apply(Event::SaveFailed(why)).await;
                }
            }
            Msg::Exited { generation, ran, detail } => {
                if self.child.as_ref().is_some_and(|c| c.generation == generation) {
                    self.child = None;
                    self.cancel_probe();
                    crate::control::forget_recorder(&self.opts.socket);
                    log(format!("recorder ended after {:.1} s: {detail}", ran.as_secs_f64()));
                    self.apply(Event::Exited { ran, detail }).await;
                }
            }
            Msg::AudioRoute { generation, index, paused } => {
                if let Some(child) = self.child.as_mut().filter(|c| c.generation == generation && index < c.tracks.len()) {
                    if paused { child.paused_audio.insert(index); } else { child.paused_audio.remove(&index); }
                }
            }
            Msg::Way { generation, way } => {
                if generation == self.generation {
                    if recorder::is_fallback(&way) {
                        log(format!("recording the slower way: {way}"));
                    }
                    self.way = Some(way);
                }
            }
            Msg::SaveTimeout(seq) => {
                if seq == self.save_seq && *self.sup.state() == State::Saving {
                    self.apply(Event::SaveTimedOut).await;
                }
            }
            Msg::RetryDue => self.apply(Event::RetryDue).await,
            Msg::Reload => {
                if let Err(e) = self.reload().await {
                    log(format!("the settings were not reloaded: {e}"));
                }
            }
            Msg::Ipc(request, reply) => match request {
                Request::Save => {
                    if let Some((_, why)) = self.not_ready() {
                        let _ = reply.send(Response::Error { message: format!("Nothing to clip: {why}") });
                        if self.cfg.feedback.notification { feedback::problem("Nothing to clip", why); }
                        return true;
                    }
                    if self.waiting.is_empty() { self.save_game = Some(self.game_name().unwrap_or_else(|| DESKTOP.into())); }
                    self.waiting.push(reply);
                    self.apply(Event::SaveRequested).await;
                    // This clip is lost, but the press says capture is
                    // missed: a recorder that was given up on is tried again.
                    if self.wanted() && matches!(self.sup.state(), State::Failed { .. }) {
                        self.failed_since = None;
                        self.apply(Event::Want(true)).await;
                    }
                }
                Request::Status => {
                    let _ = reply.send(Response::Status(self.status()));
                }
                Request::Capture { force } => {
                    if !self.acknowledged && force == Some(true) {
                        let message = "Finish setup in Zenith to enable recording.";
                        let _ = reply.send(Response::Error { message: message.into() });
                        if self.cfg.feedback.notification { feedback::problem("Setup required", message); }
                        return true;
                    }
                    let rules = self.window_rules();
                    self.forced = force;
                    self.reported = None;
                    if self.sup.wanted() && self.wanted() && rules != self.window_rules() {
                        self.apply(Event::Reconfigure).await;
                    } else if force == Some(true) {
                        // Asked for by hand: also a way to start a recorder
                        // that was given up on.
                        self.apply(Event::Want(true)).await;
                    } else {
                        self.sync_wanted().await;
                    }
                    let _ = reply.send(Response::Ok);
                }
                Request::Reload => {
                    self.reported = None;
                    let answer = self.reload().await.map_or_else(|message| Response::Error { message }, |_| Response::Ok);
                    let _ = reply.send(answer);
                }
                Request::Quit => {
                    self.quitting.push(reply);
                    return false;
                }
            },
            Msg::Shutdown => return false,
            Msg::Filed(filed) => self.filed(filed),
            Msg::Hotkey(outcome) => self.hotkey_went(outcome),
            Msg::NoHotkey(why) => {
                // One plain line, and not the same one twice running.
                if self.hotkey_missing.as_deref() != Some(why.as_str()) {
                    log(format!("no save hotkey from the desktop: {why}. `zenithd save` bound to a key in the desktop's settings works as before"));
                }
                self.hotkey_held = None;
                self.hotkey_missing = Some(why);
            }
        }
        true
    }

    /// Take in how holding the save hotkey went, and say so when it is
    /// news: a hotkey that silently does nothing is the worst of it.
    fn hotkey_went(&mut self, outcome: Result<String, String>) {
        self.hotkey_missing = None;
        self.hotkey_held = outcome.as_ref().ok().cloned();
        let problem = match outcome {
            Ok(held) => {
                log(format!("the save hotkey is {held}"));
                None
            }
            Err(why) => {
                log(&why);
                if self.cfg.feedback.notification && self.hotkey_problem.as_deref() != Some(why.as_str()) {
                    feedback::problem("The save hotkey does not work", &why);
                }
                Some(why)
            }
        };
        self.hotkey_problem = problem;
    }
}

pub async fn run(opts: Options) -> Result<(), String> {
    let (tx, mut rx) = mpsc::unbounded_channel();
    // Listening is also what makes this the only daemon. Requests that
    // come in from here on wait in the channel until the loop below runs.
    let _only: server::Only = server::listen(&opts.socket, tx.clone())?;
    // Windows has no journal to keep what a background program says. Only
    // now: a second daemon, which ends above, must not put aside the log
    // the first is writing.
    if cfg!(windows)
        && let Err(e) = crate::logfile::start(&paths::data_dir().join("logs").join("zenithd.log"))
    {
        crate::warn(format_args!("zenithd: no log file is kept: {e}"));
    }

    // A daemon that was killed may have left its recorder running, and
    // that one would record on beside the one started here.
    crate::control::stop_leftover(&opts.socket).await;

    let (cfg, ignored) = match Config::load_lenient(&opts.config) {
        Ok(read) => read,
        Err(e) => {
            // Clipping with the defaults beats not clipping.
            log(format!("{e}; the defaults are used"));
            feedback::problem("Zenith's settings are not valid", &e.to_string());
            (Config::default(), Vec::new())
        }
    };
    let library = Library::open(&opts.index).map_err(|e| e.to_string())?;
    let home = if cfg!(windows) { paths::home() } else { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default() };
    let mut daemon = Daemon {
        cfg,
        sup: Supervisor::default(),
        scanner: Scanner::new(&home),
        game: None,
        lingering: None,
        failed_since: None,
        reported: None,
        buffer_megabytes: 0,
        filing: 0,
        recovery_needed: true,
        recovery: None,
        file_until: tokio::time::Instant::now(),
        ignored: Vec::new(),
        forced: None,
        acknowledged: opts.index.with_file_name("welcomed").is_file(),
        child: None,
        probe: None,
        stopping: None,
        generation: 0,
        save_seq: 0,
        save_game: None,
        waiting: Vec::new(),
        quitting: Vec::new(),
        library,
        clips_saved: 0,
        hotkeys: Hotkeys::start(tx.clone()),
        hotkey_problem: None,
        hotkey_held: None,
        hotkey_missing: None,
        way: None,
        tx: tx.clone(),
        opts,
    };
    daemon.note_ignored(ignored, true);
    daemon.hotkeys.set(&daemon.cfg.capture.hotkey);
    host::signals(&tx)?;

    let no_tray = std::env::var_os("ZENITH_NO_TRAY").is_some();
    let icon = if no_tray { None } else { tray::start(daemon.status(), daemon.cfg.library.dir.clone(), tx.clone()).await };
    let mut shown = (daemon.status(), daemon.cfg.library.dir.clone());
    let mut asleep = host::slept();
    log(format!("ready; clips go to {}", daemon.cfg.library.dir.display()));
    let mut scan = tokio::time::interval(SCAN_EVERY);
    scan.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = scan.tick() => {
                daemon.retry_recovery();
                let game = daemon.scanner.scan(&daemon.cfg.games.added);
                daemon.saw(game);
                daemon.sync_wanted().await;
                daemon.retry_failed().await;
                // Awake again: the monitors and the sound may not be what
                // the recorder was started with.
                let now = host::slept();
                if now > asleep + Duration::from_secs(1) {
                    log("the machine woke up");
                    daemon.apply(Event::Refresh).await;
                }
                asleep = now;
            }
            msg = rx.recv() => {
                let Some(msg) = msg else { break };
                if !daemon.on(msg).await {
                    break;
                }
            }
        }
        daemon.note_state();
        let now = (daemon.status(), daemon.cfg.library.dir.clone());
        if now != shown {
            tray::show(&icon, now.0.clone(), &now.1).await;
            shown = now;
        }
    }
    tray::stop(icon).await;

    daemon.finish_saves(&mut rx).await;
    daemon.stop_child();
    if let Some(mut stopping) = daemon.stopping.take() {
        let _ = stopping.changed().await;
    }
    daemon.answer(Response::Error { message: "the daemon is shutting down".into() });
    server::close(&daemon.opts.socket);
    tell(daemon.quitting.drain(..), &Response::Ok);
    // Let the answers still being written go out before the runtime ends.
    tokio::time::sleep(Duration::from_millis(50)).await;
    log("stopped");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_devices_are_asked_for_when_a_card_changes_and_now_and_then() {
        let cards = |s: &str| Some(s.to_string());
        let mut watch = SoundWatch::new(cards("one"));
        let asked = (0..30).filter(|_| watch.due(cards("one"))).count();
        assert_eq!(asked, 6);
        assert!(!watch.due(cards("one")));
        // Plugged in: at once, and twice more while its devices appear.
        let after: Vec<bool> = (0..5).map(|_| watch.due(cards("one, two"))).collect();
        assert_eq!(after, [true, true, true, false, false]);
        // No list to compare: asked every time, as the only way to know.
        let mut blind = SoundWatch::new(None);
        assert!((0..5).all(|_| blind.due(None)));
    }

    #[test]
    fn a_maximum_buffer_can_be_written_and_filed_before_client_or_service_timeouts() {
        let mut cfg = Config::default();
        cfg.capture.buffer_secs = zenith_core::config::MAX_BUFFER_SECS;
        let mb = cfg.capture.buffer_megabytes((16384, 16384), 3);
        assert!(mb > 10_000);
        let total = READY_AFTER + save_timeout(mb) + filing_timeout(mb) + STOP_GRACE;
        assert!(total < SAVE_REPLY_WITHIN, "{total:?}");
        let service = include_str!("../../../dist/zenithd.service");
        assert!(service.lines().any(|line| line == "KillMode=mixed"));
        let minutes = service.lines().find_map(|line| line.strip_prefix("TimeoutStopSec="))
            .unwrap().strip_suffix("min").unwrap().parse::<u64>().unwrap();
        assert!(Duration::from_secs(minutes * 60) > SAVE_REPLY_WITHIN + STOP_GRACE);
    }

    #[test]
    fn recovery_never_publishes_to_an_unmounted_game_folder() {
        let home = tempfile::tempdir().unwrap();
        let index = home.path().join("library.db");
        let db = Library::open(&index).unwrap();
        let root = home.path().join("Media");
        let game = root.join("Game");
        db.select_root(&game).unwrap();
        db.select_root(&root).unwrap();
        let stage = root.join(".incoming-recovery");
        std::fs::create_dir(&stage).unwrap();
        let source = stage.join("done.mp4");
        let target = game.join("clip.mp4");
        std::fs::write(&source, b"recording").unwrap();
        let pending = receipt(&index, &source, &target).unwrap();
        std::fs::rename(&game, home.path().join("away")).unwrap();
        std::fs::create_dir(&game).unwrap();
        recover_recordings(&db, pending_recordings(&index), None);
        assert!(pending.is_file() && source.is_file() && !target.exists());
        std::fs::rename(&game, home.path().join("placeholder")).unwrap();
        std::fs::rename(home.path().join("away"), &game).unwrap();
        recover_recordings(&db, pending_recordings(&index), None);
        recover_recordings(&db, pending_recordings(&index), None);
        assert!(!pending.exists() && !source.exists());
        assert_eq!(std::fs::read(target).unwrap(), b"recording");
        assert_eq!(std::fs::read_dir(game).unwrap().count(), 1);
    }

    #[test]
    fn recovery_only_files_the_acknowledged_recording_and_never_replaces_anything() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let index = dir.join("library.db");
        let db = Library::open(&index).unwrap();
        let stage = dir.join(".incoming-example");
        std::fs::create_dir(&stage).unwrap();
        let source = stage.join("done.mp4");
        let unknown = stage.join("unknown.mp4");
        let target = dir.join("Game/clip.mp4");
        std::fs::write(&source, b"recording").unwrap();
        std::fs::write(&unknown, b"unknown").unwrap();
        std::fs::write(dir.join("Game"), b"blocked destination").unwrap();
        receipt(&index, &source, &target).unwrap();
        assert!(move_clip(&db, &source, &target).is_err());
        assert_eq!(std::fs::read(&source).unwrap(), b"recording");
        assert!(!target.exists());
        std::fs::remove_file(dir.join("Game")).unwrap();
        std::fs::create_dir(dir.join("Game")).unwrap();
        std::fs::write(&target, b"other").unwrap();
        recover_recordings(&db, pending_recordings(&index), None);
        recover_recordings(&db, pending_recordings(&index), None);
        assert_eq!(std::fs::read(&target).unwrap(), b"other");
        assert_eq!(std::fs::read(dir.join("Game/clip (2).mp4")).unwrap(), b"recording");
        assert_eq!(std::fs::read(unknown).unwrap(), b"unknown");
        assert!(!source.exists());
        assert_eq!(std::fs::read_dir(dir.join("Game")).unwrap().count(), 2);
    }
}
