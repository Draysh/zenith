//! Pictures and sound shapes of a clip, made with ffmpeg and kept in the
//! cache: the thumbnail on a card, the strip of frames along the timeline,
//! and each audio track's waveform. Everything here is made again when the
//! clip's file changes, and can be deleted at any time.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Drain both pipes concurrently. A timeout must stop and reap the actual
/// process, including when a caller has given up waiting on its worker.
pub fn output_within(cmd: &mut Command, within: Duration) -> std::io::Result<Output> {
    use std::io::{Error, ErrorKind, Read};
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    fn drain(mut stream: impl Read + Send + 'static) -> std::sync::mpsc::Receiver<std::io::Result<Vec<u8>>> {
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut data = Vec::new();
            let read = stream.read_to_end(&mut data).map(|_| data);
            let _ = send.send(read);
        });
        receive
    }
    let stdout = drain(child.stdout.take().expect("piped"));
    let stderr = drain(child.stderr.take().expect("piped"));
    let until = Instant::now() + within;
    let timeout = || Error::new(ErrorKind::TimedOut, format!("{} timed out", cmd.get_program().to_string_lossy()));
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(result.err().unwrap_or_else(timeout));
            }
        }
    };
    let stdout = stdout.recv_timeout(until.saturating_duration_since(Instant::now())).map_err(|_| timeout())??;
    let stderr = stderr.recv_timeout(until.saturating_duration_since(Instant::now())).map_err(|_| timeout())??;
    Ok(Output { status, stdout, stderr })
}

#[cfg(all(test, unix))]
#[test]
fn a_stalled_process_does_not_block_the_next_job() {
    let bad = output_within(Command::new("sleep").arg("8"), Duration::from_millis(50)).unwrap_err();
    assert_eq!(bad.kind(), std::io::ErrorKind::TimedOut);
    let ok = output_within(Command::new("printf").arg("done"), Duration::from_secs(2)).unwrap();
    assert_eq!(ok.stdout, b"done");
}

/// Put before a file handed to ffmpeg or ffprobe to look at: what it reads
/// is that file and nothing a file can point to. A clip is a file on this
/// computer; one that names an address on the network, or another file,
/// is not followed there. (Every video dropped into the clip folder is
/// looked at without anyone asking.)
pub const FILES_ONLY: [&str; 2] = ["-protocol_whitelist", "file"];

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("ffmpeg could not be started: {0}")]
    Spawn(#[from] std::io::Error),
    #[error("ffmpeg failed: {0}")]
    Failed(String),
}

/// A name for what is cached about a file: it changes when the file's
/// path, size or modification time does.
pub fn cache_key(file: &Path) -> String {
    let meta = std::fs::metadata(file).ok();
    let size = meta.as_ref().map_or(0, |m| m.len());
    let modified = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    // FNV-1a: the same on every machine and every build.
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in file.as_os_str().as_encoded_bytes().iter().copied().chain(size.to_le_bytes()).chain(modified.to_le_bytes()) {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn ffmpeg(args: &[&str], input: &Path, tail: &[&str], out: &Path) -> Result<(), MediaError> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Written under another name and renamed: a reader never sees half a file.
    // The name is this process's and this call's own: two makers of the same
    // picture never write the same file.
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let ext = out.extension().and_then(|e| e.to_str()).unwrap_or("tmp");
    let partial = out.with_extension(format!("{}-{call}.part.{ext}", std::process::id()));
    let done = output_within(crate::paths::command("ffmpeg")
        .args(["-hide_banner", "-nostdin", "-y", "-loglevel", "error"])
        .args(args)
        .args(FILES_ONLY)
        .arg("-i")
        .arg(input)
        .args(tail)
        .arg(&partial), Duration::from_secs(90)).inspect_err(|_| { let _ = std::fs::remove_file(&partial); })?;
    if !done.status.success() || !partial.metadata().is_ok_and(|m| m.is_file() && m.len() > 0) {
        let _ = std::fs::remove_file(&partial);
        let text = String::from_utf8_lossy(&done.stderr);
        return Err(MediaError::Failed(text.lines().last().unwrap_or("no message").trim().to_string()));
    }
    std::fs::rename(&partial, out)?;
    Ok(())
}

/// The frame at `at` seconds, `width` pixels wide, as a JPEG at `out`.
pub fn thumbnail(file: &Path, at: f64, width: u32, out: &Path) -> Result<(), MediaError> {
    let at = format!("{:.3}", at.max(0.0));
    let scale = format!("scale={width}:-2:flags=bilinear");
    ffmpeg(&["-ss", &at], file, &["-frames:v", "1", "-vf", &scale, "-q:v", "4", "-f", "mjpeg"], out)
}

/// `count` frames spread over a clip of `seconds`, side by side in one JPEG,
/// each `tile_width` wide. Only keyframes are decoded, so this is quick.
pub fn filmstrip(file: &Path, seconds: f64, count: u32, tile_width: u32, out: &Path) -> Result<(), MediaError> {
    let count = count.clamp(1, 120);
    let rate = format!("{:.6}", count as f64 / seconds.max(0.1));
    // Keyframe-only decoding can end well before the clip. Fill remaining
    // slots with the final sample so tile never adds empty black cells.
    let filter = format!(
        "fps={rate}:start_time=0:eof_action=pass,scale={tile_width}:-2:flags=bilinear,tpad=stop_mode=clone:stop={count},tile={count}x1"
    );
    ffmpeg(&["-skip_frame", "nokey"], file, &["-frames:v", "1", "-vf", &filter, "-q:v", "5", "-f", "mjpeg"], out)
}

/// The loudest moment in each of `buckets` equal stretches of samples, 0 to 1.
pub fn peaks(samples: &[i16], buckets: usize) -> Vec<f32> {
    if buckets == 0 || samples.is_empty() {
        return vec![0.0; buckets];
    }
    (0..buckets)
        .map(|b| {
            let start = b * samples.len() / buckets;
            let end = ((b + 1) * samples.len() / buckets).max(start + 1).min(samples.len());
            let peak = samples[start..end].iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            peak as f32 / 32768.0
        })
        .collect()
}

/// The shape of each of a file's first `tracks` audio tracks in `buckets`
/// steps, read in one pass over the file. `scratch` is a folder the sound
/// is written to on the way.
pub fn waveforms(file: &Path, tracks: u32, buckets: usize, scratch: &Path) -> Result<Vec<Vec<f32>>, MediaError> {
    std::fs::create_dir_all(scratch)?;
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let raw: Vec<PathBuf> = (0..tracks).map(|t| scratch.join(format!("{}-{call}-{t}.part.raw", std::process::id()))).collect();
    let mut cmd = crate::paths::command("ffmpeg");
    cmd.args(["-hide_banner", "-nostdin", "-y", "-loglevel", "error"]).args(FILES_ONLY).arg("-i").arg(file);
    for (track, out) in raw.iter().enumerate() {
        cmd.args(["-map", &format!("0:a:{track}"), "-ac", "1", "-ar", "4000", "-f", "s16le"]).arg(out);
    }
    let done = output_within(&mut cmd, Duration::from_secs(120));
    let read = |out: &PathBuf| {
        let bytes = std::fs::read(out)?;
        let samples: Vec<i16> = bytes.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
        Ok::<_, MediaError>(peaks(&samples, buckets))
    };
    let waves = match done {
        Ok(done) if done.status.success() => raw.iter().map(read).collect(),
        Ok(done) => {
            let text = String::from_utf8_lossy(&done.stderr);
            Err(MediaError::Failed(text.lines().last().unwrap_or("no message").trim().to_string()))
        }
        Err(e) => Err(MediaError::Spawn(e)),
    };
    for out in &raw {
        let _ = std::fs::remove_file(out);
    }
    waves
}

/// The shape of audio track `track` (0 is the first) in `buckets` steps.
pub fn waveform(file: &Path, track: u32, buckets: usize) -> Result<Vec<f32>, MediaError> {
    let map = format!("0:a:{track}");
    let done = output_within(crate::paths::command("ffmpeg")
        .args(["-hide_banner", "-nostdin", "-loglevel", "error"])
        .args(FILES_ONLY)
        .arg("-i")
        .arg(file)
        .args(["-map", &map, "-ac", "1", "-ar", "4000", "-f", "s16le", "-"])
        , Duration::from_secs(120))?;
    if !done.status.success() {
        let text = String::from_utf8_lossy(&done.stderr);
        return Err(MediaError::Failed(text.lines().last().unwrap_or("no message").trim().to_string()));
    }
    let samples: Vec<i16> = done.stdout.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
    Ok(peaks(&samples, buckets))
}

/// Where a clip's cached pictures and waveforms are kept.
pub struct Cache {
    dir: PathBuf,
}

/// Only recognize paths produced by the media cache. Never recurse into
/// user directories or remove unrelated files that happen to be nearby.
fn media_key<'a>(kind: &str, name: &'a str) -> Option<&'a str> {
    // Also cover the unversioned thumbnails and strips from 0.12.2.
    let (key, tail) = name.split_at_checked(16)?;
    if !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let numeric = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let ours = match kind {
        "thumbs" => matches!(tail, ".jpg" | "-v2.jpg" | "-still-v1.jpg"),
        "strips" => tail == "-card-v1-640-4x3.jpg"
            || tail.strip_prefix("-v2-").or_else(|| tail.strip_prefix('-'))
                .and_then(|s| s.strip_suffix(".jpg")).is_some_and(numeric),
        "waves" => tail.strip_prefix('-').and_then(|s| s.strip_suffix(".json")).and_then(|s| s.split_once('-'))
            .is_some_and(|(track, buckets)| numeric(track) && numeric(buckets)),
        _ => false,
    };
    ours.then_some(key)
}

/// Recognise only the scratch names written by ffmpeg and waveforms.
/// Neither a user file containing ".part." nor a new write is disposable.
fn media_partial(kind: &str, name: &str) -> bool {
    let ids = |value: &str, count: usize| {
        let mut parts = value.split('-');
        (0..count).all(|_| parts.next().is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())))
            && parts.next().is_none()
    };
    if kind == "waves" {
        return name.strip_suffix(".part.raw").is_some_and(|n| ids(n, 3));
    }
    let Some((stem, writer)) = name.strip_suffix(".part.jpg").and_then(|n| n.rsplit_once('.')) else { return false };
    ids(writer, 2) && media_key(kind, &format!("{stem}.jpg")).is_some()
}

/// The folders of the cache: thumbnails, filmstrips, waveforms.
const KINDS: [&str; 3] = ["thumbs", "strips", "waves"];

/// The most the cache holds after it is tidied. What is kept is named after
/// its clip's path, size and time, so every rename, move and new export of
/// a clip leaves a set behind that nothing asks for again; the oldest go
/// first, and one that was still wanted is made again when it is.
pub const CACHE_BYTES: u64 = 512 * 1024 * 1024;

/// How often a running app tidies the cache, at most.
const TIDY_EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);

/// A half-made file this old was left by a Zenith that is not running any
/// more: no picture takes this long to make.
const LEFT_BEHIND: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// Held by whoever is making a file's waveforms (see `Cache::waveform`).
struct Making<'a>(&'a Path);

static MAKING: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
static MADE: std::sync::Condvar = std::sync::Condvar::new();

impl<'a> Making<'a> {
    /// Wait until nobody else is making this file's waveforms, then be
    /// the one who is.
    fn of(file: &'a Path) -> Self {
        let mut making = MAKING.lock().unwrap_or_else(|e| e.into_inner());
        while making.iter().any(|other| other == file) {
            making = MADE.wait(making).unwrap_or_else(|e| e.into_inner());
        }
        making.push(file.to_path_buf());
        Self(file)
    }
}

impl Drop for Making<'_> {
    fn drop(&mut self) {
        MAKING.lock().unwrap_or_else(|e| e.into_inner()).retain(|other| other != self.0);
        MADE.notify_all();
    }
}

impl Cache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Scan only completed, recognized previews. In-progress files belong
    /// to their writer. A missing cache is normal on a fresh install.
    fn inspect(&self, remove: impl Fn(&str) -> bool) -> std::io::Result<u64> {
        use std::fs;
        use std::io::{Error, ErrorKind};
        let directory = |path: &Path| match fs::symlink_metadata(path) {
            Ok(m) if m.is_dir() && !m.is_symlink() => Ok(true),
            Ok(_) => Err(Error::other("Preview cache path is not a regular directory")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        };
        if !directory(&self.dir)? { return Ok(0); }
        let mut bytes = 0;
        for kind in KINDS {
            let folder = self.dir.join(kind);
            if !directory(&folder)? { continue; }
            for entry in fs::read_dir(folder)? {
                let entry = entry?;
                let name = entry.file_name();
                let Some(key) = name.to_str().and_then(|s| media_key(kind, s)) else { continue };
                match entry.metadata() {
                    Ok(meta) if meta.is_file() => {
                        if remove(key) {
                            if let Err(e) = fs::remove_file(entry.path()) && e.kind() != ErrorKind::NotFound {
                                return Err(e);
                            }
                        } else {
                            bytes += meta.len();
                        }
                    }
                    Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
            }
        }
        Ok(bytes)
    }

    pub fn preview_bytes(&self) -> std::io::Result<u64> {
        self.inspect(|_| false)
    }

    pub fn clear_previews(&self) -> std::io::Result<()> {
        self.inspect(|_| true).map(|_| ())
    }

    /// Keys must be collected while the original files still exist.
    pub fn forget_previews(&self, keys: &std::collections::HashSet<String>) -> std::io::Result<()> {
        if !keys.is_empty() { self.inspect(|key| keys.contains(key))?; }
        Ok(())
    }

    pub fn thumbnail_path(&self, file: &Path) -> PathBuf {
        self.dir.join("thumbs").join(format!("{}-v2.jpg", cache_key(file)))
    }

    pub fn still_path(&self, file: &Path) -> PathBuf {
        self.dir.join("thumbs").join(format!("{}-still-v1.jpg", cache_key(file)))
    }

    pub fn filmstrip_path(&self, file: &Path, count: u32) -> PathBuf {
        self.dir.join("strips").join(format!("{}-v2-{count}.jpg", cache_key(file)))
    }

    pub fn card_preview_path(&self, file: &Path) -> PathBuf {
        self.dir.join("strips").join(format!("{}-card-v1-640-4x3.jpg", cache_key(file)))
    }

    /// Twelve hover frames matching the still's 640 px detail. The 4×3 layout
    /// bounds both texture dimensions even for portrait recordings. Keep these
    /// in the same eviction budget as the smaller timeline filmstrips.
    pub fn card_preview(&self, file: &Path, seconds: f64) -> Result<PathBuf, MediaError> {
        let out = self.card_preview_path(file);
        if !out.is_file() {
            let rate = 12.0 / seconds.max(0.1);
            let filter = format!(
                "fps={rate:.6}:start_time=0:eof_action=pass,\
                 scale=640:640:force_original_aspect_ratio=decrease:force_divisible_by=2:flags=lanczos,\
                 tpad=stop_mode=clone:stop=12,tile=4x3"
            );
            ffmpeg(&["-skip_frame", "nokey"], file, &["-frames:v", "1", "-vf", &filter, "-q:v", "2", "-f", "mjpeg"], &out)?;
            self.finish_preview(file, &out)?;
        }
        Ok(out)
    }

    // A worker can finish after the clip has already been moved to
    // Trash. Do not leave a late preview behind under the old identity.
    fn finish_preview(&self, file: &Path, out: &Path) -> Result<(), MediaError> {
        let key = cache_key(file);
        if !out.file_name().is_some_and(|s| s.to_string_lossy().starts_with(&key)) {
            let _ = std::fs::remove_file(out);
            return Err(MediaError::Failed("the clip changed while making a preview".into()));
        }
        self.tidy_now_and_then();
        Ok(())
    }

    fn waveform_path(&self, key: &str, track: u32, buckets: usize) -> PathBuf {
        self.dir.join("waves").join(format!("{key}-{track}-{buckets}.json"))
    }

    /// Avoid picking a fade to black as the card picture. Bound decoding
    /// before the filter so even long dark clips only need two brief seeks.
    pub fn thumbnail(&self, file: &Path, seconds: f64) -> Result<PathBuf, MediaError> {
        self.picture(file, seconds, 640, self.thumbnail_path(file))
    }

    /// The thumbnail's moment, large enough to fill the top of the library.
    pub fn still(&self, file: &Path, seconds: f64) -> Result<PathBuf, MediaError> {
        self.picture(file, seconds, 1920, self.still_path(file))
    }

    fn picture(&self, file: &Path, seconds: f64, width: u32, out: PathBuf) -> Result<PathBuf, MediaError> {
        if !out.is_file() {
            let at = format!("{:.3}", seconds.max(0.0) / 3.0);
            let filter = format!(
                "scale={width}:-2:flags=bilinear,blackframe=amount=0:threshold=32,metadata=mode=select:key=lavfi.blackframe.pblack:value=96:function=less"
            );
            let first = ffmpeg(
                &["-ss", &at, "-t", "0.12"],
                file,
                &["-frames:v", "1", "-vf", &filter, "-q:v", "4", "-f", "mjpeg"],
                &out,
            );
            match first {
                Ok(()) => {}
                // Empty output or a build without these optional filters.
                Err(MediaError::Failed(_)) => thumbnail(file, seconds * 2.0 / 3.0, width, &out)?,
                Err(error) => return Err(error),
            }
            self.finish_preview(file, &out)?;
        }
        Ok(out)
    }

    pub fn filmstrip(&self, file: &Path, seconds: f64, count: u32) -> Result<PathBuf, MediaError> {
        let out = self.filmstrip_path(file, count);
        if !out.is_file() {
            filmstrip(file, seconds, count, 160, &out)?;
            self.finish_preview(file, &out)?;
        }
        Ok(out)
    }

    fn cached_waveform(&self, key: &str, track: u32, buckets: usize) -> Option<Vec<f32>> {
        let path = self.waveform_path(key, track, buckets);
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<Vec<f32>>(&b).ok()).filter(|w| w.len() == buckets)
    }

    /// One request per timeline, using the index's track count. No additional
    /// probe, and no worker per track waiting for the first one to finish.
    pub fn waveforms(&self, file: &Path, tracks: u32, buckets: usize) -> Result<Vec<Vec<f32>>, MediaError> {
        let _making = Making::of(file);
        let key = cache_key(file);
        if let Some(cached) = (0..tracks).map(|t| self.cached_waveform(&key, t, buckets)).collect::<Option<Vec<_>>>() {
            return Ok(cached);
        }
        self.make_waveforms(file, &key, tracks, buckets)
    }

    fn make_waveforms(&self, file: &Path, key: &str, tracks: u32, buckets: usize) -> Result<Vec<Vec<f32>>, MediaError> {
        let waves = waveforms(file, tracks, buckets, &self.dir.join("waves"))?;
        if key != cache_key(file) { return Err(MediaError::Failed("the clip changed while reading audio".into())); }
        for (t, wave) in waves.iter().enumerate() {
            if let Ok(json) = serde_json::to_vec(wave) {
                let _ = std::fs::write(self.waveform_path(key, t as u32, buckets), json);
            }
        }
        if key != cache_key(file) {
            for t in 0..tracks {
                let _ = std::fs::remove_file(self.waveform_path(key, t, buckets));
            }
            return Err(MediaError::Failed("the clip changed while saving audio peaks".into()));
        }
        self.tidy_now_and_then();
        Ok(waves)
    }

    /// The shape of one audio track. The first one asked for of a file
    /// makes every track's, in a single pass over the file, so the others
    /// are there when they are asked for.
    pub fn waveform(&self, file: &Path, track: u32, buckets: usize) -> Result<Vec<f32>, MediaError> {
        if let Some(cached) = self.cached_waveform(&cache_key(file), track, buckets) {
            return Ok(cached);
        }
        // One at a time for each file: whoever asks for the next track of
        // the same file meanwhile waits here, then finds it made. Another
        // file's waveforms are not kept waiting behind this one's.
        let _making = Making::of(file);
        let key = cache_key(file);
        if let Some(cached) = self.cached_waveform(&key, track, buckets) {
            return Ok(cached);
        }
        let tracks = crate::library::probe(file).map(|m| m.audio_tracks).unwrap_or(0);
        if track >= tracks {
            // Not a track the file is known to have: ask ffmpeg for it alone.
            return waveform(file, track, buckets);
        }
        let waves = self.make_waveforms(file, &key, tracks, buckets)?;
        Ok(waves.into_iter().nth(track as usize).unwrap_or_default())
    }

    /// Tidy the cache when something new was put in it, the first time in
    /// a run of the app and then every few hours: often enough to keep it
    /// in bounds, and never in the way of a screen that is waiting.
    fn tidy_now_and_then(&self) {
        static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
        {
            let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
            if last.is_some_and(|at| at.elapsed() < TIDY_EVERY) {
                return;
            }
            *last = Some(std::time::Instant::now());
        }
        self.tidy(CACHE_BYTES);
    }

    /// Bring the cache under `most` bytes by taking away what was made
    /// longest ago, and take away half-made files a Zenith that fell over
    /// left behind. Returns how many bytes were freed. Anything taken away
    /// that is still wanted is made again when it is asked for.
    pub fn tidy(&self, most: u64) -> u64 {
        let now = std::time::SystemTime::now();
        let mut freed = 0;
        let mut kept: Vec<(std::time::SystemTime, u64, PathBuf)> = Vec::new();
        for kind in KINDS {
            let folder = self.dir.join(kind);
            if !std::fs::symlink_metadata(&self.dir).is_ok_and(|m| m.is_dir())
                || !std::fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) { continue; }
            let Ok(entries) = std::fs::read_dir(folder) else { continue };
            for entry in entries.flatten() {
                let Ok(meta) = entry.metadata() else { continue };
                if !meta.is_file() {
                    continue;
                }
                let made = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
                let name = entry.file_name();
                let Some(name) = name.to_str() else { continue };
                if media_partial(kind, name) {
                    // Someone may be writing it at this moment.
                    if now.duration_since(made).is_ok_and(|age| age > LEFT_BEHIND) && std::fs::remove_file(entry.path()).is_ok() {
                        freed += meta.len();
                    }
                    continue;
                }
                if media_key(kind, name).is_some() {
                    kept.push((made, meta.len(), entry.path()));
                }
            }
        }
        let mut total: u64 = kept.iter().map(|(_, bytes, _)| bytes).sum();
        if total <= most {
            return freed;
        }
        // Down to a little under the most, so the next few pictures do not
        // each call for another tidying.
        let enough = most / 10 * 9;
        kept.sort();
        for (_, bytes, path) in kept {
            if total <= enough {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                freed += bytes;
            }
            // Counted as gone either way: one that cannot be removed is
            // not a reason to remove everything after it.
            total -= bytes;
        }
        freed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_find_the_loudest_sample_of_each_stretch() {
        let samples = [0, 100, -16384, 3, 32767, 0, 0, -32768];
        assert_eq!(peaks(&samples, 4), [100.0 / 32768.0, 0.5, 32767.0 / 32768.0, 1.0]);
        assert_eq!(peaks(&samples, 1), [1.0]);
        assert_eq!(peaks(&[], 3), [0.0, 0.0, 0.0]);
        assert_eq!(peaks(&[1, 2], 4).len(), 4, "more buckets than samples still gives every bucket");
    }

    #[test]
    fn forgetting_a_removed_clip_preserves_other_files_and_partial_writes() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        assert_eq!(cache.preview_bytes().unwrap(), 0);
        let clip = dir.path().join("one.mp4");
        let other = dir.path().join("two.mp4");
        std::fs::write(&clip, "clip").unwrap();
        std::fs::write(&other, "other").unwrap();
        let key = cache_key(&clip);
        let remove = [
            cache.thumbnail_path(&clip), cache.card_preview_path(&clip),
            cache.dir.join("thumbs").join(format!("{key}.jpg")),
            cache.dir.join("thumbs").join(format!("{key}-still-v1.jpg")),
            cache.dir.join("strips").join(format!("{key}-12.jpg")),
            cache.filmstrip_path(&clip, 16), cache.waveform_path(&key, 1, 8000),
        ];
        let keep = [
            cache.dir.join("thumbs").join(format!("{key}-notes.jpg")),
            cache.dir.join("waves").join(format!("{key}-0-1.json.bak")),
            cache.dir.join("strips").join(format!("{key}-v2-2.123-0.part.jpg")),
            cache.dir.join("thumbs").join("holiday.mp4"),
        ];
        let still = cache.thumbnail_path(&other);
        for path in remove.iter().chain(&keep).chain([&still]) {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "abc").unwrap();
        }
        assert_eq!(cache.preview_bytes().unwrap(), 24);
        std::fs::remove_file(clip).unwrap();
        cache.forget_previews(&[key].into()).unwrap();
        assert!(remove.iter().all(|p| !p.exists()));
        std::fs::write(&remove[0], "late frame").unwrap();
        assert!(cache.finish_preview(&dir.path().join("one.mp4"), &remove[0]).is_err());
        assert_eq!(cache.preview_bytes().unwrap(), 3);
        assert!(still.is_file());
        cache.clear_previews().unwrap();
        assert_eq!(cache.preview_bytes().unwrap(), 0);
        assert_eq!(cache.tidy(0), 0);
        assert!(keep.iter().all(|p| p.is_file()));
        assert!(other.is_file());
    }

    #[cfg(unix)]
    #[test]
    fn clearing_previews_does_not_follow_links() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        std::fs::create_dir_all(cache.dir.join("thumbs")).unwrap();
        let private = dir.path().join("0123456789abcdef-v2-12.jpg");
        std::fs::write(&private, "private").unwrap();
        let link = cache.thumbnail_path(&private);
        symlink(&private, &link).unwrap();
        cache.clear_previews().unwrap();
        assert!(link.is_symlink());
        symlink(dir.path(), cache.dir.join("strips")).unwrap();
        assert!(cache.clear_previews().is_err());
        assert_eq!(cache.tidy(0), 0);
        assert!(private.is_file());
    }

    #[test]
    fn a_tidied_cache_keeps_what_was_made_last() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        assert_eq!(cache.tidy(1000), 0, "no cache yet");
        // Ten pictures of 100 bytes, made an hour apart, the first one longest ago.
        let now = std::time::SystemTime::now();
        let hours = |n: u64| now - std::time::Duration::from_secs(n * 3600);
        let put = |name: &str, bytes: usize, made: std::time::SystemTime| {
            let path = dir.path().join("cache").join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, vec![0u8; bytes]).unwrap();
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(made).unwrap();
        };
        for n in 0..10 {
            put(&format!("thumbs/{n:016x}-v2.jpg"), 100, hours(20 - n as u64));
        }
        // Half-made files: one from a Zenith that fell over yesterday, one being written now.
        put("thumbs/0123456789abcdef-v2.1-2.part.jpg", 50, hours(24));
        put("waves/1-2-0.part.raw", 50, now);
        put("strips/holiday.part.jpg", 500, hours(48));
        let left = || {
            let mut names: Vec<String> = KINDS
                .iter()
                .flat_map(|kind| std::fs::read_dir(dir.path().join("cache").join(kind)).unwrap())
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        assert_eq!(cache.tidy(1000), 50, "within bounds: only what was left behind goes");
        assert_eq!(left().len(), 12);
        // Over: the oldest go, until it is a little under.
        assert_eq!(cache.tidy(500), 600);
        let mut expected = (6..10).map(|n| format!("{n:016x}-v2.jpg")).collect::<Vec<_>>();
        expected.extend(["1-2-0.part.raw".to_string(), "holiday.part.jpg".to_string()]);
        assert_eq!(left(), expected);
        assert_eq!(cache.tidy(500), 0, "and then there is nothing more to do");
    }

    #[test]
    fn a_second_cold_eight_track_clip_can_finish_while_the_first_is_blocked() {
        if !Command::new("ffmpeg").arg("-version").output().is_ok_and(|o| o.status.success()) { return; }
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("first.mkv");
        let b = dir.path().join("second.mkv");
        let mut make = Command::new("ffmpeg");
        make.args(["-v", "error", "-f", "lavfi", "-i", "sine=duration=0.25"]);
        for _ in 0..8 { make.args(["-map", "0:a"]); }
        assert!(make.args(["-c:a", "pcm_s16le"]).arg(&a).status().unwrap().success());
        std::fs::copy(&a, &b).unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let first = Making::of(&a);
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| cache.waveforms(&a, 8, 50).unwrap());
            let second = cache.waveforms(&b, 8, 50).unwrap();
            assert!(!waiting.is_finished());
            assert_eq!(second.len(), 8);
            assert!(second.iter().all(|w| w.len() == 50 && w.iter().all(|p| *p > 0.05)));
            drop(first);
            assert_eq!(waiting.join().unwrap(), second);
            // Every lane is cached after one batch, including the last.
            assert_eq!(cache.waveform(&b, 7, 50).unwrap(), second[7]);
            assert_eq!(cache.waveforms(&b, 8, 50).unwrap(), second);
            assert!(cache.waveforms(&b, 9, 50).is_err());
            assert_eq!(cache.waveforms(&b, 8, 50).unwrap(), second);
        });
    }

    #[test]
    fn waveforms_of_one_file_are_made_one_at_a_time_and_of_others_meanwhile() {
        let (a, b) = (PathBuf::from("/c/a.mp4"), PathBuf::from("/c/b.mp4"));
        let making_a = Making::of(&a);
        // Another file is not kept waiting.
        drop(Making::of(&b));
        // The same file is, until the first is done.
        let (tx, rx) = std::sync::mpsc::channel();
        let second = std::thread::spawn({
            let a = a.clone();
            move || {
                let _making = Making::of(&a);
                tx.send(()).unwrap();
            }
        });
        assert!(rx.recv_timeout(std::time::Duration::from_millis(200)).is_err(), "it waits");
        drop(making_a);
        assert!(rx.recv_timeout(std::time::Duration::from_secs(10)).is_ok(), "and then goes on");
        second.join().unwrap();
    }

    #[test]
    fn the_cache_key_follows_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.mp4");
        std::fs::write(&a, b"one").unwrap();
        let first = cache_key(&a);
        assert_eq!(first, cache_key(&a));
        assert_eq!(first.len(), 16);
        std::fs::write(&a, b"other").unwrap();
        assert_ne!(first, cache_key(&a), "another size is another key");
        assert_ne!(cache_key(&a), cache_key(&dir.path().join("b.mp4")));
    }
}
