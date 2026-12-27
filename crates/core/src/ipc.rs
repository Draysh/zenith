//! What the daemon is asked over its socket: one JSON request on a line,
//! one JSON response on a line.
//!
//! The app and the daemon are updated together but not restarted together,
//! so for a while after an update one may be talking to an older or newer
//! other. Nothing here is numbered: a field that is not known is passed
//! over, one that is missing takes its default, and a request or response
//! of a kind the reader does not know is told apart from nonsense and
//! reported as coming from another version. `Status::version` says which.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "request", rename_all = "snake_case")]
pub enum Request {
    /// Save the replay buffer as a clip (the shortcut).
    Save,
    Status,
    /// Capture on, off, or decided by the settings (`None`).
    Capture { force: Option<bool> },
    /// Read the settings file again.
    Reload,
    Quit,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "response", rename_all = "snake_case")]
pub enum Response {
    Ok,
    /// The clip was written here.
    Saved { path: PathBuf },
    Status(Status),
    Error { message: String },
}

// Every field has a default, so a status from another version that lacks
// one is still read.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Status {
    /// `consent`, `idle`, `checking`, `waiting`, `starting`, `capturing`,
    /// `saving`, `stopping`, `restarting` or `failed`. Only capturing and saving can save.
    pub state: String,
    /// Why it failed, when it has.
    pub detail: Option<String>,
    pub game: Option<String>,
    pub forced: Option<bool>,
    pub buffer_secs: u32,
    pub clips_saved: u32,
    /// How it is recording, while it is: the capture method and encoder.
    pub recording: Option<String>,
    pub display: Option<String>,
    pub audio_warning: bool,
    pub grace_secs: Option<u32>,
    /// The daemon's version. Empty from a daemon too old to say.
    pub version: String,
    /// The save hotkey the daemon has: the combination it holds itself
    /// (Windows), or the one the desktop bound for it (Linux), as the
    /// desktop describes it.
    pub hotkey: Option<String>,
    /// Why the desktop gives no save hotkey, where it gives none (Linux):
    /// `zenithd save` has to be bound to a key by hand then.
    pub hotkey_missing: Option<String>,
}

impl Status {
    /// Whether this status is from a daemon of another version than
    /// `mine`: the one left running across an update, most likely.
    pub fn other_version(&self, mine: &str) -> bool {
        self.version != mine
    }
}

#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    #[error("the Zenith daemon is not running")]
    NotRunning,
    #[error("the daemon did not answer: {0}")]
    Io(#[from] std::io::Error),
    #[error("the daemon's answer was not understood: {0}")]
    Protocol(#[from] serde_json::Error),
    /// A proper answer, of a kind this version does not know.
    #[error("the recorder is a different version of Zenith and answered \"{0}\", which this one does not know: restart the recorder")]
    OtherVersion(String),
}

/// Only an absent endpoint warrants launching a daemon. A slow or
/// unexpected response is a distinct, retryable state in every view.
pub fn status_result(answer: Result<Response, IpcError>) -> Option<Status> {
    match answer {
        Ok(Response::Status(status)) => Some(status),
        Err(IpcError::NotRunning) => None,
        _ => Some(Status {
            state: "unavailable".into(),
            detail: Some("The recorder has not answered. Try again shortly.".into()),
            ..Default::default()
        }),
    }
}

/// What kind of message a line that could not be read claims to be: the
/// text under `tag` (`request` or `response`), when the line is a JSON
/// object with one. That is a message from another version of Zenith,
/// which is something else than a line of nonsense.
pub fn kind_of(line: &str, tag: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    Some(value.as_object()?.get(tag)?.as_str()?.to_string())
}

/// Read the daemon's answer.
fn read_answer(answer: &str) -> Result<Response, IpcError> {
    serde_json::from_str(answer).map_err(|e| match kind_of(answer, "response") {
        Some(kind) => IpcError::OtherVersion(kind),
        None => IpcError::Protocol(e),
    })
}

/// The longest answer that is read: the daemon's are a line of a few
/// hundred bytes, and whatever sits at the other end is not given the
/// chance to send without end.
const MOST: u64 = 1024 * 1024;

/// Whether the socket is in a folder of this user's. The usual place is
/// the user's own runtime directory; without one it is a folder in the
/// shared temporary directory, which someone else could have made first
/// to answer in the daemon's place.
#[cfg(unix)]
fn ours(socket: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Some(dir) = socket.parent().filter(|dir| *dir == crate::paths::fallback_runtime_dir()) else { return true };
    let me = std::fs::metadata("/proc/self").map(|m| m.uid());
    match (std::fs::symlink_metadata(dir), me) {
        (Ok(folder), Ok(me)) => folder.is_dir() && folder.uid() == me,
        // No folder: no daemon either, which connecting will say.
        _ => true,
    }
}

/// Ask the daemon at `socket` one thing and wait for its answer.
#[cfg(unix)]
pub fn ask(socket: &Path, request: &Request, timeout: Duration) -> Result<Response, IpcError> {
    if !ours(socket) {
        return Err(IpcError::Io(std::io::Error::new(std::io::ErrorKind::PermissionDenied, format!("{} is someone else's", socket.display()))));
    }
    let mut stream = std::os::unix::net::UnixStream::connect(socket).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused => IpcError::NotRunning,
        _ => IpcError::Io(e),
    })?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    let mut line = serde_json::to_string(request)?;
    line.push('\n');
    stream.write_all(line.as_bytes())?;
    let mut answer = String::new();
    BufReader::new(stream.take(MOST)).read_line(&mut answer)?;
    read_answer(&answer)
}

/// Ask the daemon at `socket` one thing and wait for its answer. On
/// Windows the socket is a named pipe, opened like a file; a pipe has no
/// time limit of its own, so the asking is done aside and waited for.
#[cfg(windows)]
pub fn ask(socket: &Path, request: &Request, timeout: Duration) -> Result<Response, IpcError> {
    let mut line = serde_json::to_string(request)?;
    line.push('\n');
    let pipe = socket.to_path_buf();
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let answer = (|| -> std::io::Result<String> {
            let mut pipe = open_pipe(&pipe)?;
            pipe.write_all(line.as_bytes())?;
            let mut answer = String::new();
            BufReader::new(pipe.take(MOST)).read_line(&mut answer)?;
            Ok(answer)
        })();
        let _ = tell.send(answer);
    });
    match told.recv_timeout(timeout) {
        Ok(Ok(answer)) => read_answer(&answer),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => Err(IpcError::NotRunning),
        Ok(Err(e)) => Err(IpcError::Io(e)),
        Err(_) => Err(IpcError::Io(std::io::Error::new(std::io::ErrorKind::TimedOut, "no answer in time"))),
    }
}

/// Open the daemon's pipe. While it is answering someone else there is a
/// moment with no free end to connect to (the system says the pipe is
/// busy), which is waited out rather than reported.
#[cfg(windows)]
fn open_pipe(pipe: &Path) -> std::io::Result<std::fs::File> {
    // ERROR_PIPE_BUSY
    const BUSY: i32 = 231;
    let mut tries = 0;
    loop {
        // Whoever holds the other end may learn who is asking, and no
        // more: it cannot act as this user (SECURITY_IDENTIFICATION).
        use std::os::windows::fs::OpenOptionsExt;
        match std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(0x0001_0000).open(pipe) {
            Err(e) if e.raw_os_error() == Some(BUSY) && tries < 50 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            opened => return opened,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_daemon_offers_to_start_it() {
        let late = status_result(Err(IpcError::Io(std::io::ErrorKind::TimedOut.into()))).unwrap();
        assert_eq!(late.state, "unavailable");
        assert_eq!(status_result(Ok(Response::Ok)), Some(late));
        assert_eq!(status_result(Err(IpcError::NotRunning)), None);
    }

    #[test]
    fn requests_and_responses_have_a_stable_shape() {
        assert_eq!(serde_json::to_string(&Request::Save).unwrap(), r#"{"request":"save"}"#);
        assert_eq!(
            serde_json::from_str::<Request>(r#"{"request":"capture","force":true}"#).unwrap(),
            Request::Capture { force: Some(true) }
        );
        let saved = Response::Saved { path: "/c/a.mp4".into() };
        assert_eq!(serde_json::to_string(&saved).unwrap(), r#"{"response":"saved","path":"/c/a.mp4"}"#);
        let status = Response::Status(Status { state: "capturing".into(), buffer_secs: 60, ..Default::default() });
        assert_eq!(serde_json::from_str::<Response>(&serde_json::to_string(&status).unwrap()).unwrap(), status);
    }

    #[test]
    fn another_version_is_read_as_far_as_it_is_known() {
        // An older daemon: no version, no way of recording.
        let old = r#"{"response":"status","state":"idle","detail":null,"game":null,"forced":null,"buffer_secs":60,"clips_saved":3}"#;
        let Response::Status(status) = read_answer(old).unwrap() else { panic!("not a status") };
        assert_eq!((status.clips_saved, status.version.as_str()), (3, ""));
        assert!(status.other_version("0.12.0") && !Status { version: "0.12.0".into(), ..Default::default() }.other_version("0.12.0"));
        // A newer one: fields this version has not heard of, and one it has gone without.
        let new = r#"{"response":"status","state":"capturing","version":"9.0.0","uptime":12,"clips_saved":1}"#;
        let Response::Status(status) = read_answer(new).unwrap() else { panic!("not a status") };
        assert_eq!((status.state.as_str(), status.version.as_str(), status.buffer_secs), ("capturing", "9.0.0", 0));
        assert_eq!(serde_json::from_str::<Request>(r#"{"request":"save","quietly":true}"#).unwrap(), Request::Save);
        assert_eq!(serde_json::from_str::<Request>(r#"{"request":"capture"}"#).unwrap(), Request::Capture { force: None });
    }

    #[test]
    fn a_message_of_an_unknown_kind_is_told_apart_from_nonsense() {
        let err = read_answer(r#"{"response":"paused","since":4}"#).unwrap_err();
        assert!(matches!(&err, IpcError::OtherVersion(kind) if kind == "paused"), "{err}");
        assert!(err.to_string().contains("different version"), "{err}");
        assert!(matches!(read_answer("hello").unwrap_err(), IpcError::Protocol(_)));
        assert!(matches!(read_answer("").unwrap_err(), IpcError::Protocol(_)));
        assert_eq!(kind_of(r#"{"request":"pause"}"#, "request").as_deref(), Some("pause"));
        assert_eq!(kind_of(r#"{"request":7}"#, "request"), None);
        assert_eq!(kind_of("[1]", "request"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_missing_daemon_is_said_plainly() {
        let dir = tempfile::tempdir().unwrap();
        let err = ask(&dir.path().join("none.sock"), &Request::Status, Duration::from_secs(1)).unwrap_err();
        assert!(matches!(err, IpcError::NotRunning));
    }

    #[cfg(unix)]
    #[test]
    fn a_request_gets_its_answer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("d.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            assert_eq!(serde_json::from_str::<Request>(&line).unwrap(), Request::Save);
            (&stream).write_all(b"{\"response\":\"saved\",\"path\":\"/c/a.mp4\"}\n").unwrap();
        });
        let answer = ask(&path, &Request::Save, Duration::from_secs(2)).unwrap();
        assert_eq!(answer, Response::Saved { path: "/c/a.mp4".into() });
        server.join().unwrap();
    }
}
