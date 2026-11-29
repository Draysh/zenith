//! Putting a new version in place of this one, and going back when it does
//! not start.
//!
//! A release for Linux is a `.tar.gz` of the programs. Each is written
//! beside the one it replaces, the new app is started once to see that it
//! runs here, and only then are the files switched, with the old ones kept.
//! The first start of the new version is a trial: if the app is started
//! again after that start has ended without having run well, the old files
//! come back and that version is not installed by itself again. A start
//! that is still running has not failed: opening the app a second time in
//! its first seconds is not a reason to go back.
//!
//! A release also brings the Qt its app was built against, so that it runs
//! where the system's Qt is older. Those libraries are not switched: each
//! version has its own folder of them, `lib/zenith/<version>` beside the
//! programs' folder, and its app looks only there. So the new app is tried
//! with its own libraries while the old one still has its own to go back
//! to, and a version's folder goes when the version does.

use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};

/// The programs a release may replace.
pub const APP: &str = if cfg!(windows) { "zenith-clips.exe" } else { "zenith-clips" };
pub const DAEMON: &str = if cfg!(windows) { "zenithd.exe" } else { "zenithd" };
const PROGRAMS: [&str; 2] = [APP, DAEMON];

const TRIAL: &str = ".zenith-update.json";
const ROLLED_BACK: &str = ".zenith-rolled-back";

/// How this copy came to be here, which decides whether it updates itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Here {
    /// Under the user's own folders: it replaces itself.
    Portable,
    /// Put there by a package (`/usr`, `/opt`): the package manager updates it.
    Packaged,
    /// Built from the source and run from there: it is left alone.
    Development,
}

impl Here {
    pub fn word(self) -> &'static str {
        match self {
            Self::Portable => "portable",
            Self::Packaged => "packaged",
            Self::Development => "development",
        }
    }
}

/// Where the running program is, without the mark Linux adds to a file
/// that was replaced while it ran.
pub fn current_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let text = exe.to_string_lossy();
    Some(text.strip_suffix(" (deleted)").map(PathBuf::from).unwrap_or(exe))
}

/// What kind of copy the program at `exe` is.
pub fn here_at(exe: &Path, debug: bool) -> Here {
    let dir = exe.parent().unwrap_or(Path::new("/"));
    if debug || dir.components().any(|c| c.as_os_str() == "target") {
        Here::Development
    } else if dir.starts_with("/usr") || dir.starts_with("/opt") {
        Here::Packaged
    } else {
        Here::Portable
    }
}

pub fn here() -> Here {
    current_exe().map(|exe| here_at(&exe, cfg!(debug_assertions))).unwrap_or(Here::Development)
}

/// The programs in a release's `.tar.gz`, by name. Anything else in it
/// (the launcher entry, the service) is for a first install and is skipped.
pub fn unpack(archive: &[u8]) -> std::io::Result<Vec<(String, Vec<u8>)>> {
    let mut found = Vec::new();
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for entry in tar.entries()? {
        let mut entry = entry?;
        let name = entry.path()?.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if entry.header().entry_type().is_file() && PROGRAMS.contains(&name.as_str()) {
            let mut bytes = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut bytes)?;
            found.push((name, bytes));
        }
    }
    if !found.iter().any(|(name, _)| name == APP) {
        return Err(std::io::Error::other("the download does not hold the app"));
    }
    Ok(found)
}

/// Where the libraries each version brings are kept, for programs in
/// `dir`: `~/.local/lib/zenith` for programs in `~/.local/bin`.
fn libs_root(dir: &Path) -> Option<PathBuf> {
    Some(dir.parent()?.join("lib").join("zenith"))
}

/// Whether `name` is a version, and so a folder of libraries of ours.
fn is_version(name: &str) -> bool {
    semver::Version::parse(name).is_ok()
}

/// Put the libraries a release brings for `version` where its app looks
/// for them, and say how many files that was (none, for a release that
/// brings no libraries). Only what the release holds under
/// `lib/zenith/<version>/` is taken, and it is written nowhere else.
pub fn put_libs(dir: &Path, archive: &[u8], version: &str) -> std::io::Result<usize> {
    use std::path::Component;
    let other = |why: String| std::io::Error::other(why);
    if !is_version(version) {
        return Err(other(format!("{version} is not a version")));
    }
    let root = libs_root(dir).ok_or_else(|| other("the programs' folder is in no folder".into()))?;
    let fresh = root.join(format!(".{version}.new"));
    let _ = std::fs::remove_dir_all(&fresh);
    let written = (|| -> std::io::Result<usize> {
        let mut written = 0;
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
        for entry in tar.entries()? {
            let mut entry = entry?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let path = entry.path()?.into_owned();
            let mut parts = Vec::new();
            for part in path.components() {
                match part {
                    Component::Normal(name) => parts.push(name.to_owned()),
                    Component::CurDir => {}
                    _ => return Err(other(format!("the download holds a file that is out of place: {}", path.display()))),
                }
            }
            let Some(at) = parts.windows(3).position(|w| w[0] == "lib" && w[1] == "zenith" && w[2] == version) else { continue };
            let inside: PathBuf = parts[at + 3..].iter().collect();
            if inside.as_os_str().is_empty() {
                continue;
            }
            let to = fresh.join(inside);
            if let Some(folder) = to.parent() {
                std::fs::create_dir_all(folder)?;
            }
            let mut file = std::fs::File::create(&to)?;
            std::io::copy(&mut entry, &mut file)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let runs = entry.header().mode().is_ok_and(|mode| mode & 0o111 != 0);
                file.set_permissions(std::fs::Permissions::from_mode(if runs { 0o755 } else { 0o644 }))?;
            }
            written += 1;
        }
        if written > 0 {
            let place = root.join(version);
            let _ = std::fs::remove_dir_all(&place);
            std::fs::rename(&fresh, &place)?;
        }
        Ok(written)
    })();
    if written.is_err() {
        let _ = std::fs::remove_dir_all(&fresh);
    }
    written
}

/// Take away the libraries `version` brought: it is not installed after all.
pub fn drop_libs(dir: &Path, version: &str) {
    if let Some(root) = libs_root(dir).filter(|_| is_version(version)) {
        let _ = std::fs::remove_dir_all(root.join(version));
    }
}

/// Take away the libraries of every version but `version`, the one that stays.
fn keep_only_libs_of(dir: &Path, version: &str) {
    let Some(root) = libs_root(dir) else { return };
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name != version && is_version(&name) && entry.path().is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn staged(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!(".{name}.new"))
}

fn kept(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!(".{name}.old"))
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Trial {
    from: String,
    to: String,
    /// How many times the new version has been started.
    starts: u32,
    /// The processes those starts were, to see whether one still runs.
    #[serde(default)]
    pids: Vec<u32>,
    /// The programs that were switched.
    programs: Vec<String>,
}

/// Put `programs` in `dir` in place of the ones there. `runs` starts the
/// new app (`--version`) and gives what it printed: it must name the
/// version, or nothing is changed.
pub fn put_in_place(
    dir: &Path,
    programs: &[(String, Vec<u8>)],
    from: &str,
    to: &str,
    runs: impl Fn(&Path) -> std::io::Result<String>,
) -> std::io::Result<()> {
    let clean = |dir: &Path| {
        for (name, _) in programs {
            let _ = std::fs::remove_file(staged(dir, name));
        }
    };
    for (name, bytes) in programs {
        let path = staged(dir, name);
        std::fs::write(&path, bytes)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        }
    }
    let said = runs(&staged(dir, APP)).inspect_err(|_| clean(dir))?;
    if !said.split_whitespace().any(|word| word == to) {
        clean(dir);
        return Err(std::io::Error::other(format!("the new version does not start here (it said: {})", said.trim())));
    }
    let names: Vec<&str> = programs.iter().map(|(name, _)| name.as_str()).collect();
    let switched = switch(dir, &names).and_then(|()| {
        let trial = Trial { from: from.into(), to: to.into(), starts: 0, pids: Vec::new(), programs: names.iter().map(|n| n.to_string()).collect() };
        std::fs::write(dir.join(TRIAL), serde_json::to_vec(&trial).map_err(std::io::Error::other)?)
    });
    if let Err(e) = switched {
        // The app and the recorder are one version or the other, never one
        // of each: whatever was switched is switched back.
        put_back(dir, &names);
        clean(dir);
        let _ = std::fs::remove_file(dir.join(TRIAL));
        return Err(e);
    }
    let _ = std::fs::remove_file(dir.join(ROLLED_BACK));
    Ok(())
}

/// Put each staged program in the place of the one there, which is kept.
/// It stops at the first that cannot be switched; `put_back` undoes it.
fn switch(dir: &Path, names: &[&str]) -> std::io::Result<()> {
    for name in names {
        let _ = std::fs::remove_file(kept(dir, name));
    }
    for name in names {
        let now = dir.join(name);
        let old = kept(dir, name);
        if now.exists() {
            // A second name for the old file, so it is still there after
            // the new one takes its place.
            std::fs::hard_link(&now, &old).or_else(|_| std::fs::copy(&now, &old).map(|_| ()))?;
        }
        std::fs::rename(staged(dir, name), &now)?;
    }
    Ok(())
}

/// The kept programs back in their places.
fn put_back(dir: &Path, names: &[&str]) {
    for name in names {
        let old = kept(dir, name);
        if old.exists() && std::fs::rename(&old, dir.join(name)).is_ok() {
            // One that was kept but not switched yet is the same file under
            // both names, and a rename of a file onto itself leaves both.
            let _ = std::fs::remove_file(&old);
        }
    }
}

/// What the start of the app found.
#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    /// Nothing is being tried.
    Usual,
    /// The first start of a new version.
    Trying,
    /// The new version did not run well: the old one is back in place, and
    /// is the one to start.
    WentBack { to: String },
}

/// Called as the app starts, running version `current` from `dir`.
pub fn on_start(dir: &Path, current: &str) -> Start {
    on_start_as(dir, current, std::process::id(), still_runs)
}

/// Whether the app's process `pid` is still there. Only Linux switches the
/// programs in place and has a trial at all.
fn still_runs(pid: u32) -> bool {
    // A number that has since gone to some other program is not the app.
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok();
    exe.as_deref().and_then(Path::file_name).is_some_and(|name| name.to_string_lossy().starts_with(APP))
}

/// `on_start` for the process `me`, with `runs` to say whether an earlier
/// start's process is still there.
///
/// The new version goes back only when it was started before, none of
/// those starts is still running, and none of them said it ran well
/// (`started_well` ends the trial). A start that is still running is in
/// its first seconds, or stuck: neither is known to have failed, so this
/// start joins the trial instead.
fn on_start_as(dir: &Path, current: &str, me: u32, runs: impl Fn(u32) -> bool) -> Start {
    let path = dir.join(TRIAL);
    let Some(mut trial) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Trial>(&b).ok()) else {
        return Start::Usual;
    };
    if trial.to != current {
        // Not the version that was being tried: the trial is over.
        let _ = std::fs::remove_file(&path);
        return Start::Usual;
    }
    // (A number of this very process is one from before a restart of the
    // computer, given out again.)
    if trial.starts == 0 || trial.pids.iter().any(|pid| *pid != me && runs(*pid)) {
        trial.starts += 1;
        trial.pids.retain(|pid| *pid != me);
        trial.pids.push(me);
        if let Ok(bytes) = serde_json::to_vec(&trial) {
            let _ = std::fs::write(&path, bytes);
        }
        return Start::Trying;
    }
    go_back(dir, &trial);
    Start::WentBack { to: trial.from }
}

fn go_back(dir: &Path, trial: &Trial) {
    let names: Vec<&str> = trial.programs.iter().map(String::as_str).collect();
    put_back(dir, &names);
    drop_libs(dir, &trial.to);
    let _ = std::fs::remove_file(dir.join(TRIAL));
    let _ = std::fs::write(dir.join(ROLLED_BACK), &trial.to);
}

/// The new version has run well (for a while, or to a clean end): the
/// trial is over and the old files go.
pub fn started_well(dir: &Path) {
    let path = dir.join(TRIAL);
    if let Some(trial) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Trial>(&b).ok()) {
        for name in &trial.programs {
            let _ = std::fs::remove_file(kept(dir, name));
        }
        keep_only_libs_of(dir, &trial.to);
        let _ = std::fs::remove_file(&path);
    }
}

/// The version that did not start here and was taken out again, if any.
pub fn rolled_back(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(ROLLED_BACK)).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        for (name, bytes) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header, name, *bytes).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    /// An archive with a file whose name `tar` itself would not write.
    #[cfg(unix)]
    fn archive_with_raw_name(name: &str, bytes: &[u8]) -> Vec<u8> {
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        let mut header = tar::Header::new_gnu();
        header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append(&header, bytes).unwrap();
        tar.into_inner().unwrap().finish().unwrap()
    }

    #[cfg(unix)]
    fn read(dir: &Path, name: &str) -> String {
        std::fs::read_to_string(dir.join(name)).unwrap()
    }

    #[test]
    fn a_copy_updates_itself_only_from_the_users_own_folders() {
        assert_eq!(here_at(Path::new("/home/a/.local/bin/zenith-clips"), false), Here::Portable);
        assert_eq!(here_at(Path::new("/usr/bin/zenith-clips"), false), Here::Packaged);
        assert_eq!(here_at(Path::new("/opt/zenith/zenith-clips"), false), Here::Packaged);
        assert_eq!(here_at(Path::new("/home/a/src/zenith/target/release/zenith-clips"), false), Here::Development);
        assert_eq!(here_at(Path::new("/home/a/.local/bin/zenith-clips"), true), Here::Development);
    }

    // Switching the programs in place is how Linux updates; Windows runs a setup program.
    #[cfg(unix)]
    #[test]
    fn only_the_programs_are_taken_from_a_release() {
        let tar = archive(&[("zenith-clips", b"app"), ("zenithd", b"daemon"), ("zenithd.service", b"unit"), ("evil", b"x")]);
        let found = unpack(&tar).unwrap();
        assert_eq!(found, [("zenith-clips".to_string(), b"app".to_vec()), ("zenithd".to_string(), b"daemon".to_vec())]);
        assert!(unpack(&archive(&[("zenithd", b"daemon")])).is_err(), "a release without the app is no release");
        assert!(unpack(b"not an archive").is_err());
    }

    // Only a release for Linux brings libraries this way.
    #[cfg(unix)]
    #[test]
    fn a_releases_libraries_go_in_its_versions_own_folder_and_nowhere_else() {
        let home = tempfile::tempdir().unwrap();
        let d = home.path().join("bin");
        std::fs::create_dir(&d).unwrap();
        let tar = archive(&[
            ("zenith-0.2.0/bin/zenith-clips", b"app"),
            ("zenith-0.2.0/lib/zenith/0.2.0/lib/libQt6Core.so.6", b"core"),
            ("zenith-0.2.0/lib/zenith/0.2.0/lib/qt6/plugins/platforms/libqxcb.so", b"xcb"),
            ("zenith-0.2.0/lib/zenith/0.1.0/lib/libQt6Core.so.6", b"another version's"),
            ("zenith-0.2.0/lib/other/0.2.0/x", b"not ours"),
            ("zenith-0.2.0/install.sh", b"for a first install"),
        ]);
        let libs = home.path().join("lib/zenith");
        // What a try that failed left of this version is replaced, not added to.
        std::fs::create_dir_all(libs.join("0.2.0/lib")).unwrap();
        std::fs::write(libs.join("0.2.0/lib/stale"), "").unwrap();
        assert_eq!(put_libs(&d, &tar, "0.2.0").unwrap(), 2);
        assert_eq!(std::fs::read_to_string(libs.join("0.2.0/lib/libQt6Core.so.6")).unwrap(), "core");
        assert_eq!(std::fs::read_to_string(libs.join("0.2.0/lib/qt6/plugins/platforms/libqxcb.so")).unwrap(), "xcb");
        assert!(!libs.join("0.2.0/lib/stale").exists());
        assert_eq!(std::fs::read_dir(&libs).unwrap().count(), 1, "only this version's folder is there");
        assert_eq!(std::fs::read_dir(home.path().join("lib")).unwrap().count(), 1);

        // A release that brings none is still a release.
        assert_eq!(put_libs(&d, &archive(&[("zenith-clips", b"app")]), "0.3.0").unwrap(), 0);
        assert!(!libs.join("0.3.0").exists());
        // Nothing is written for a name that would lead out of the folder.
        assert!(put_libs(&d, &tar, "..").is_err());
        assert!(put_libs(&d, &archive_with_raw_name("lib/zenith/0.4.0/../../../out", b"x"), "0.4.0").is_err());
        assert!(!home.path().join("out").exists() && !libs.join("0.4.0").exists());
        assert_eq!(std::fs::read_dir(&libs).unwrap().count(), 1, "nothing is left lying about");
    }

    // Only a release for Linux brings libraries this way.
    #[cfg(unix)]
    #[test]
    fn a_versions_libraries_go_when_the_version_does() {
        let home = tempfile::tempdir().unwrap();
        let d = home.path().join("bin");
        std::fs::create_dir(&d).unwrap();
        let libs = home.path().join("lib/zenith");
        let release = |version: &str| archive(&[(&format!("lib/zenith/{version}/lib/libQt6Core.so.6"), version.as_bytes())]);
        std::fs::write(d.join(APP), "old app").unwrap();
        let new = [(APP.to_string(), b"new app".to_vec())];
        put_libs(&d, &release("0.1.0"), "0.1.0").unwrap();
        std::fs::create_dir(libs.join("not-a-version")).unwrap();

        // On trial, both versions have theirs; going back takes the new one's.
        put_libs(&d, &release("0.2.0"), "0.2.0").unwrap();
        put_in_place(&d, &new, "0.1.0", "0.2.0", |_| Ok("zenith-clips 0.2.0".into())).unwrap();
        assert_eq!(on_start(&d, "0.2.0"), Start::Trying);
        assert!(libs.join("0.1.0").exists() && libs.join("0.2.0").exists());
        assert_eq!(on_start(&d, "0.2.0"), Start::WentBack { to: "0.1.0".into() });
        assert!(libs.join("0.1.0").exists() && !libs.join("0.2.0").exists());

        // Running well takes the old one's, and leaves what is not ours.
        put_libs(&d, &release("0.3.0"), "0.3.0").unwrap();
        put_in_place(&d, &new, "0.1.0", "0.3.0", |_| Ok("zenith-clips 0.3.0".into())).unwrap();
        assert_eq!(on_start(&d, "0.3.0"), Start::Trying);
        started_well(&d);
        assert!(!libs.join("0.1.0").exists() && libs.join("0.3.0").exists() && libs.join("not-a-version").exists());

        drop_libs(&d, "0.3.0");
        assert!(!libs.join("0.3.0").exists());
    }

    // Switching the programs in place is how Linux updates; Windows runs a setup program.
    #[cfg(unix)]
    #[test]
    fn a_new_version_takes_the_old_ones_place_and_the_old_one_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join(APP), "old app").unwrap();
        std::fs::write(d.join(DAEMON), "old daemon").unwrap();
        let new = [(APP.to_string(), b"new app".to_vec()), (DAEMON.to_string(), b"new daemon".to_vec())];
        put_in_place(d, &new, "0.1.0", "0.2.0", |_| Ok("zenith-clips 0.2.0".into())).unwrap();
        assert_eq!((read(d, APP), read(d, DAEMON)), ("new app".into(), "new daemon".into()));
        assert_eq!(read(d, ".zenith-clips.old"), "old app");

        // Its first start is a trial; running well ends it and drops the old files.
        assert_eq!(on_start(d, "0.2.0"), Start::Trying);
        started_well(d);
        assert_eq!(on_start(d, "0.2.0"), Start::Usual);
        assert!(!d.join(".zenith-clips.old").exists() && !d.join(".zenithd.old").exists());
        assert_eq!(rolled_back(d), None);
    }

    // Switching the programs in place is how Linux updates; Windows runs a setup program.
    #[cfg(unix)]
    #[test]
    fn a_version_that_does_not_start_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join(APP), "old app").unwrap();
        let new = [(APP.to_string(), b"new app".to_vec())];
        let err = put_in_place(d, &new, "0.1.0", "0.2.0", |_| Ok("zenith-clips 0.1.5".into())).unwrap_err();
        assert!(err.to_string().contains("does not start here"), "{err}");
        assert!(put_in_place(d, &new, "0.1.0", "0.2.0", |_| Err(std::io::Error::other("no such library"))).is_err());
        assert_eq!(read(d, APP), "old app");
        assert_eq!(std::fs::read_dir(d).unwrap().count(), 1, "nothing is left lying about");
        assert_eq!(on_start(d, "0.1.0"), Start::Usual);
    }

    // Switching the programs in place is how Linux updates; Windows runs a setup program.
    #[cfg(unix)]
    #[test]
    fn a_second_start_without_a_good_first_one_goes_back() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join(APP), "old app").unwrap();
        std::fs::write(d.join(DAEMON), "old daemon").unwrap();
        let new = [(APP.to_string(), b"new app".to_vec()), (DAEMON.to_string(), b"new daemon".to_vec())];
        put_in_place(d, &new, "0.1.0", "0.2.0", |_| Ok("zenith-clips 0.2.0".into())).unwrap();
        assert_eq!(on_start(d, "0.2.0"), Start::Trying);
        // It fell over before it ran well, and is started again.
        assert_eq!(on_start(d, "0.2.0"), Start::WentBack { to: "0.1.0".into() });
        assert!(!d.join(".zenith-clips.old").exists() && !d.join(TRIAL).exists());
        assert_eq!((read(d, APP), read(d, DAEMON)), ("old app".into(), "old daemon".into()));
        assert_eq!(rolled_back(d), Some("0.2.0".into()));
        assert_eq!(on_start(d, "0.1.0"), Start::Usual);
        // Installing a later version forgets the one that failed.
        put_in_place(d, &new, "0.1.0", "0.2.1", |_| Ok("zenith-clips 0.2.1".into())).unwrap();
        assert_eq!(rolled_back(d), None);
    }

    // Switching the programs in place is how Linux updates; Windows runs a setup program.
    #[cfg(unix)]
    #[test]
    fn a_second_start_while_the_first_still_runs_is_no_reason_to_go_back() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join(APP), "old app").unwrap();
        let new = [(APP.to_string(), b"new app".to_vec())];
        put_in_place(d, &new, "0.1.0", "0.2.0", |_| Ok("zenith-clips 0.2.0".into())).unwrap();
        let running = std::cell::RefCell::new(vec![100]);
        let runs = |pid: u32| running.borrow().contains(&pid);
        assert_eq!(on_start_as(d, "0.2.0", 100, runs), Start::Trying);
        // Opened twice more in its first seconds, the first still there.
        running.borrow_mut().push(200);
        assert_eq!(on_start_as(d, "0.2.0", 200, runs), Start::Trying);
        assert_eq!(on_start_as(d, "0.2.0", 300, runs), Start::Trying);
        assert_eq!(read(d, APP), "new app");
        // The first one closed; the second is still on trial for all of them.
        running.borrow_mut().retain(|pid| *pid != 100);
        assert_eq!(on_start_as(d, "0.2.0", 400, runs), Start::Trying);
        // All of them ended, and none had run well.
        running.borrow_mut().clear();
        assert_eq!(on_start_as(d, "0.2.0", 500, runs), Start::WentBack { to: "0.1.0".into() });
        assert_eq!(read(d, APP), "old app");

        // One that ran well ends the trial for every start after it.
        put_in_place(d, &new, "0.1.0", "0.2.1", |_| Ok("zenith-clips 0.2.1".into())).unwrap();
        assert_eq!(on_start_as(d, "0.2.1", 100, |_| false), Start::Trying);
        started_well(d);
        assert_eq!(on_start_as(d, "0.2.1", 200, |_| false), Start::Usual);
        assert_eq!(read(d, APP), "new app");

        // A number given out again after a restart is not a start still running.
        put_in_place(d, &new, "0.2.1", "0.2.2", |_| Ok("zenith-clips 0.2.2".into())).unwrap();
        assert_eq!(on_start_as(d, "0.2.2", 100, |_| true), Start::Trying);
        assert_eq!(on_start_as(d, "0.2.2", 100, |pid| pid != 100), Start::WentBack { to: "0.2.1".into() });
    }

    // Switching the programs in place is how Linux updates; Windows runs a setup program.
    #[cfg(unix)]
    #[test]
    fn a_trial_begun_by_the_version_before_this_one_still_reads() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join(APP), "new app").unwrap();
        std::fs::write(d.join(".zenith-clips.old"), "old app").unwrap();
        std::fs::write(d.join(TRIAL), r#"{"from":"0.1.0","to":"0.2.0","starts":0,"programs":["zenith-clips"]}"#).unwrap();
        assert_eq!(on_start_as(d, "0.2.0", 100, |_| false), Start::Trying);
        assert_eq!(on_start_as(d, "0.2.0", 200, |_| false), Start::WentBack { to: "0.1.0".into() });
        assert_eq!(read(d, APP), "old app");
    }

    // Switching the programs in place is how Linux updates; Windows runs a setup program.
    #[cfg(unix)]
    #[test]
    fn a_switch_that_fails_halfway_leaves_both_programs_as_they_were() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join(APP), "old app").unwrap();
        // The recorder's name is taken by something a file cannot replace.
        std::fs::create_dir(d.join(DAEMON)).unwrap();
        std::fs::write(d.join(DAEMON).join("in the way"), "").unwrap();
        let new = [(APP.to_string(), b"new app".to_vec()), (DAEMON.to_string(), b"new daemon".to_vec())];
        assert!(put_in_place(d, &new, "0.1.0", "0.2.0", |_| Ok("zenith-clips 0.2.0".into())).is_err());
        assert_eq!(read(d, APP), "old app", "the app is not left a version ahead of the recorder");
        let mut left: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, [APP, DAEMON], "nothing is left lying about");
        assert_eq!(on_start(d, "0.1.0"), Start::Usual);
        assert_eq!(on_start(d, "0.2.0"), Start::Usual, "and nothing is on trial");
    }
}
