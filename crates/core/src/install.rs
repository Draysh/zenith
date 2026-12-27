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
use std::fs;
use std::io::{self, Read, Write};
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
fn put_libs(dir: &Path, archive: &[u8], version: &str) -> std::io::Result<usize> {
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
fn drop_libs(dir: &Path, version: &str) {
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
    /// Both backups are durable. Until the complete pair has been
    /// switched, a restart must recover the previous pair.
    #[serde(default)]
    recovering: bool,
}

fn write_trial(dir: &Path, trial: &Trial) -> std::io::Result<()> {
    let mut next = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut next, trial).map_err(std::io::Error::other)?;
    next.as_file().sync_all()?;
    next.persist(dir.join(TRIAL))?;
    sync_dir(dir)
}

fn sync_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    fs::File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

fn trial_lock(dir: &Path) -> std::io::Result<std::fs::File> {
    #[cfg(unix)]
    let file = std::fs::File::open(dir)?;
    #[cfg(not(unix))]
    let file = std::fs::File::options().create(true).append(true).open(dir.join(".zenith-update.lock"))?;
    file.lock()?;
    Ok(file)
}

/// Install a verified archive as one trial. Staging and failure cleanup
/// must both own the lock: another window can be installing the same Qt.
pub fn install_archive(
    dir: &Path,
    archive: &[u8],
    from: &str,
    to: &str,
    runs: impl Fn(&Path) -> std::io::Result<String>,
) -> std::io::Result<()> {
    let programs = unpack(archive)?;
    let _guard = trial_lock(dir)?;
    if dir.join(TRIAL).try_exists()? {
        return Err(std::io::Error::other("An update is still on trial. Restart Zenith before updating again."));
    }
    // A window can outlive even a successful trial. Never overwrite the
    // running version's libraries or install over a newer copy.
    if from == to || !runs(&dir.join(APP))?.split_whitespace().any(|word| word == from) {
        return Err(std::io::Error::other("Zenith has already changed. Restart it before updating again."));
    }
    migrate_service(dir)?;
    let installed = put_libs(dir, archive, to)?;
    put_in_place(dir, &programs, from, to, runs).inspect_err(|_| {
        // An interrupted repair can still need the new Qt libraries.
        if installed > 0 && matches!(dir.join(TRIAL).try_exists(), Ok(false)) { drop_libs(dir, to); }
    })
}

/// Migrate only the exact old unit adjacent to this user's portable
/// installation. Leave all overrides, symlinks and other installs alone.
pub fn migrate_service(dir: &Path) -> io::Result<()> {
    let Some(home) = dir.parent().and_then(Path::parent) else { return Ok(()) };
    if home.join(".local/bin") != dir { return Ok(()); }
    let unit = home.join(".config/systemd/user/zenithd.service");
    if !unit.try_exists()? || !unit.symlink_metadata()?.is_file()
        || fs::read(&unit)? != include_bytes!("../../../dist/release/legacy-zenithd.service") {
        return Ok(());
    }
    let parent = unit.parent().unwrap();
    let mut next = tempfile::NamedTempFile::new_in(parent)?;
    next.write_all(include_bytes!("../../../dist/zenithd.service"))?;
    next.as_file().set_permissions(unit.metadata()?.permissions())?;
    next.as_file().sync_all()?;
    next.persist(&unit)?;
    sync_dir(parent)
}

fn check_programs(names: &[String]) -> io::Result<()> {
    if !names.iter().any(|name| name == APP)
        || names.iter().any(|name| !PROGRAMS.contains(&name.as_str()) || names.iter().filter(|n| *n == name).count() != 1) {
        return Err(io::Error::other("Incomplete or unexpected program list"));
    }
    Ok(())
}

fn forget(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Keep the source name available for retry, including while rolling back.
fn keep(source: &Path, dest: &Path) -> io::Result<()> {
    let meta = source.symlink_metadata()?;
    if !meta.is_file() || meta.len() == 0 {
        return Err(io::Error::other(format!("Missing or incomplete program: {}", source.display())));
    }
    forget(dest)?;
    if fs::hard_link(source, dest).is_err() {
        fs::copy(source, dest)?;
        fs::File::open(dest)?.sync_all()?;
    }
    Ok(())
}

/// Switch the programs while the installer holds the trial lock.
fn put_in_place(
    dir: &Path,
    programs: &[(String, Vec<u8>)],
    from: &str,
    to: &str,
    runs: impl Fn(&Path) -> io::Result<String>,
) -> io::Result<()> {
    let mut trial = Trial {
        from: from.into(), to: to.into(), starts: 0, pids: Vec::new(),
        programs: programs.iter().map(|(name, _)| name.clone()).collect(), recovering: true,
    };
    check_programs(&trial.programs)?;
    // Publish the app first. If interrupted halfway, the next launch
    // uses this updater's recovery code even over an older installation.
    trial.programs.sort_by_key(|name| name != APP);
    let result = (|| {
        for (name, bytes) in programs {
            let path = staged(dir, name);
            forget(&path)?;
            let mut file = fs::File::create_new(&path)?;
            file.write_all(bytes)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o755))?;
            }
            file.sync_all()?;
        }
        let said = runs(&staged(dir, APP))?;
        if !said.split_whitespace().any(|word| word == to) {
            return Err(io::Error::other(format!("the new version does not start here (it said: {})", said.trim())));
        }
        for name in &trial.programs {
            keep(&dir.join(name), &kept(dir, name))?;
        }
        sync_dir(dir)?;
        #[cfg(test)]
        fault("before journal")?;
        write_trial(dir, &trial)?;
        #[cfg(test)]
        fault("after journal")?;
        for name in &trial.programs {
            fs::rename(staged(dir, name), dir.join(name))?;
            #[cfg(test)]
            fault(name)?;
        }
        sync_dir(dir)?;
        #[cfg(test)]
        fault("before trial")?;
        trial.recovering = false;
        write_trial(dir, &trial)?;
        #[cfg(test)]
        fault("after trial")?;
        let _ = forget(&dir.join(ROLLED_BACK));
        Ok(())
    })();
    if let Err(e) = result {
        if dir.join(TRIAL).try_exists()? {
            go_back(dir, &mut trial).map_err(|why| io::Error::other(format!("{e}. Restoration pending: {why}")))?;
        } else {
            clean(dir, &trial);
        }
        return Err(e);
    }
    Ok(())
}

fn clean(dir: &Path, trial: &Trial) {
    for name in &trial.programs {
        let _ = forget(&staged(dir, name));
        let _ = forget(&kept(dir, name));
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
    /// Keep both runtimes and all backups for another recovery attempt.
    RecoveryFailed { message: String },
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
    let failed = |e| Start::RecoveryFailed { message: format!("Could not check the pending update. Reinstall Zenith to repair it. {e}") };
    if matches!(path.try_exists(), Ok(false)) { return Start::Usual; }
    let _guard = match trial_lock(dir) { Ok(guard) => guard, Err(e) => return failed(e) };
    let mut trial = match fs::read(&path).and_then(|bytes| serde_json::from_slice::<Trial>(&bytes).map_err(io::Error::other)) {
        Ok(trial) => trial,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Start::Usual,
        Err(e) => return failed(e),
    };
    if trial.to != current && !(trial.recovering && trial.from == current) {
        // An older executable has no authority over this trial.
        return Start::Usual;
    }
    if let Err(e) = check_programs(&trial.programs) { return failed(e); }
    // (A number of this very process is one from before a restart of the
    // computer, given out again.)
    if !trial.recovering && (trial.starts == 0 || trial.pids.iter().any(|pid| *pid != me && runs(*pid))) {
        trial.starts = trial.starts.saturating_add(1);
        trial.pids.retain(|pid| *pid != me);
        trial.pids.push(me);
        return write_trial(dir, &trial).map_or_else(failed, |_| Start::Trying);
    }
    match go_back(dir, &mut trial) {
        Ok(()) => Start::WentBack { to: trial.from },
        Err(e) => Start::RecoveryFailed { message: format!("Could not restore Zenith {}. Reinstall Zenith to repair it. {e}", trial.from) },
    }
}

fn go_back(dir: &Path, trial: &mut Trial) -> io::Result<()> {
    check_programs(&trial.programs)?;
    trial.recovering = true;
    write_trial(dir, trial)?;
    // Stage every restore before replacing anything. Keep the original
    // backup names intact until every replacement has been verified.
    for name in &trial.programs {
        keep(&kept(dir, name), &staged(dir, name))?;
        if !dir.join(name).symlink_metadata()?.is_file() {
            return Err(io::Error::other(format!("Cannot restore {name}")));
        }
    }
    for name in [DAEMON, APP].into_iter().filter(|name| trial.programs.iter().any(|n| n == name)) {
        #[cfg(test)]
        fault(&format!("restore {name}"))?;
        fs::rename(staged(dir, name), dir.join(name))?;
        if fs::read(dir.join(name))? != fs::read(kept(dir, name))? {
            return Err(io::Error::other(format!("Could not verify {name} after restoration")));
        }
    }
    sync_dir(dir)?;
    fs::remove_file(dir.join(TRIAL))?;
    sync_dir(dir)?;
    clean(dir, trial);
    drop_libs(dir, &trial.to);
    let _ = fs::write(dir.join(ROLLED_BACK), &trial.to);
    Ok(())
}

/// The new version has run well (for a while, or to a clean end): the
/// trial is over and the old files go.
pub fn started_well(dir: &Path, current: &str) {
    confirm_start(dir, current, std::process::id());
}

fn confirm_start(dir: &Path, current: &str, pid: u32) {
    if !dir.join(TRIAL).exists() { return; }
    let Ok(_guard) = trial_lock(dir) else { return };
    let path = dir.join(TRIAL);
    if let Some(trial) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Trial>(&b).ok()) {
        if trial.recovering || trial.to != current || !trial.pids.contains(&pid) || check_programs(&trial.programs).is_err() { return; }
        // Either the trial remains recoverable or confirmation is durable.
        if fs::remove_file(&path).and_then(|_| sync_dir(dir)).is_err() { return; }
        clean(dir, &trial);
        keep_only_libs_of(dir, &trial.to);
    }
}

/// The version that did not start here and was taken out again, if any.
pub fn rolled_back(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(ROLLED_BACK)).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

// Fault injection exists only in the unit-test binary. A child process
// exits without unwinding, as it would on power loss or a forced stop.
#[cfg(test)]
fn fault(point: &str) -> io::Result<()> {
    if std::env::var("ZENITH_TEST_CRASH_POINT").as_deref() == Ok(point) {
        std::process::exit(76);
    }
    if std::env::var("ZENITH_TEST_RENAME_FAILURE").as_deref() == Ok(point) {
        return Err(io::Error::other("Injected rename failure"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    fn test_programs(dir: &Path) -> Vec<(String, Vec<u8>)> {
        for name in PROGRAMS { fs::write(dir.join(name), "0.1.0").unwrap(); }
        vec![(DAEMON.into(), b"0.2.0".to_vec()), (APP.into(), b"0.2.0".to_vec())]
    }

    #[cfg(unix)]
    #[test]
    fn recovery_at_each_switch_boundary() {
        if let Some(dir) = std::env::var_os("ZENITH_TEST_INSTALL_DIR") {
            let dir = Path::new(&dir);
            let programs = test_programs(dir);
            put_in_place(dir, &programs, "0.1.0", "0.2.0", |p| fs::read_to_string(p)).unwrap();
            if std::env::var_os("ZENITH_TEST_RENAME_FAILURE").is_some() {
                assert_eq!(on_start(dir, "0.2.0"), Start::Trying);
                assert!(matches!(on_start(dir, "0.2.0"), Start::RecoveryFailed { .. }));
                return;
            }
            panic!("The simulated crash did not occur");
        }
        let failed_rename = "restore zenith-clips";
        for point in ["before journal", "after journal", APP, DAEMON, "before trial", "after trial", failed_rename] {
            let home = tempfile::tempdir().unwrap();
            let dir = home.path().join("bin");
            fs::create_dir(&dir).unwrap();
            let runtime = home.path().join("lib/zenith/0.2.0");
            fs::create_dir_all(&runtime).unwrap();
            let var = if point == failed_rename { "ZENITH_TEST_RENAME_FAILURE" } else { "ZENITH_TEST_CRASH_POINT" };
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "install::tests::recovery_at_each_switch_boundary"])
                .env("ZENITH_TEST_INSTALL_DIR", &dir).env(var, point).output().unwrap();
            assert_eq!(child.status.code(), Some(if point == failed_rename { 0 } else { 76 }), "{point}: {child:?}");
            if point == failed_rename {
                assert!(runtime.exists() && dir.join(TRIAL).exists());
                for name in PROGRAMS { assert!(kept(&dir, name).exists()); }
            }
            let start = on_start(&dir, &read(&dir, APP));
            let expected = match point {
                "before journal" => Start::Usual,
                "after trial" => Start::Trying,
                _ => Start::WentBack { to: "0.1.0".into() },
            };
            assert_eq!(start, expected, "{point}");
            for name in PROGRAMS {
                assert_eq!(read(&dir, name), if point == "after trial" { "0.2.0" } else { "0.1.0" }, "{point}");
            }
            assert_eq!(dir.join(TRIAL).exists(), point == "after trial");
        }
    }

    #[cfg(unix)]
    #[test]
    fn either_missing_backup_blocks_the_whole_restore() {
        for missing in PROGRAMS {
            let home = tempfile::tempdir().unwrap();
            let dir = home.path().join("bin");
            fs::create_dir(&dir).unwrap();
            let rt = home.path().join("lib/zenith/0.2.0");
            fs::create_dir_all(&rt).unwrap();
            put_in_place(&dir, &test_programs(&dir), "0.1.0", "0.2.0", |p| fs::read_to_string(p)).unwrap();
            assert_eq!(on_start(&dir, "0.2.0"), Start::Trying);
            fs::remove_file(kept(&dir, missing)).unwrap();
            assert!(matches!(on_start(&dir, "0.2.0"), Start::RecoveryFailed { .. }));
            assert!(rt.exists() && dir.join(TRIAL).exists());
            assert!(rolled_back(&dir).is_none());
            for name in PROGRAMS { assert_eq!(read(&dir, name), "0.2.0"); }
            fs::write(kept(&dir, missing), "0.1.0").unwrap();
            assert_eq!(on_start(&dir, "0.2.0"), Start::WentBack { to: "0.1.0".into() });
            assert!(!rt.exists() && !dir.join(TRIAL).exists());
            for name in PROGRAMS { assert_eq!(read(&dir, name), "0.1.0"); }
        }
    }

    #[cfg(unix)]
    #[test]
    fn malformed_trial_requires_repair() {
        let home = tempfile::tempdir().unwrap();
        let trial = home.path().join(TRIAL);
        fs::write(&trial, "{").unwrap();
        assert!(matches!(on_start(home.path(), "0.1.0"), Start::RecoveryFailed { .. }));
        assert!(trial.exists());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn manual_reinstall_supersedes_trial_and_next_update_succeeds() {
        use std::os::unix::fs::symlink;
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".local/bin");
        fs::create_dir_all(&dir).unwrap();
        put_in_place(&dir, &test_programs(&dir), "0.1.0", "0.2.0", |p| fs::read_to_string(p)).unwrap();
        assert_eq!(on_start(&dir, "0.2.0"), Start::Trying);
        let stage = home.path().join("release");
        let bin = stage.join("bin");
        fs::create_dir_all(&bin).unwrap();
        symlink("/bin/false", bin.join("systemctl")).unwrap();
        for name in PROGRAMS { fs::write(bin.join(name), "0.3.0").unwrap(); }
        let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist");
        for file in ["release/install.sh", "release/restart-service.sh", "release/legacy-zenithd.service",
            "zenith-clips.desktop", "icons/zenith-clips.svg", "zenithd.service"] {
            fs::copy(dist.join(file), stage.join(Path::new(file).file_name().unwrap())).unwrap();
        }
        let result = std::process::Command::new("/bin/sh").arg("install.sh").current_dir(&stage)
            .env_clear().env("PATH", format!("{}:/usr/bin:/bin", bin.display())).env("HOME", home.path()).output().unwrap();
        assert!(result.status.success(), "{result:?}");
        assert_eq!(on_start(&dir, "0.3.0"), Start::Usual);
        let bytes = archive(&[(DAEMON, b"0.4.0"), (APP, b"0.4.0")]);
        let update = |from| install_archive(&dir, &bytes, from, "0.4.0", |p| fs::read_to_string(p));
        assert!(update("0.2.0").is_err());
        update("0.3.0").unwrap();
        assert_eq!(on_start(&dir, "0.4.0"), Start::Trying);
        started_well(&dir, "0.2.0");
        assert!(dir.join(TRIAL).exists());
        started_well(&dir, "0.4.0");
        assert!(!dir.join(TRIAL).exists());
        for name in PROGRAMS { assert_eq!(read(&dir, name), "0.4.0"); }
    }

    #[cfg(unix)]
    #[test]
    fn upgrade_migrates_stock_units_without_replacing_custom_units() {
        for stock in [false, true] {
            let home = tempfile::tempdir().unwrap();
            let dir = home.path().join(".local/bin");
            fs::create_dir_all(&dir).unwrap();
            test_programs(&dir);
            let unit = home.path().join(".config/systemd/user/zenithd.service");
            fs::create_dir_all(unit.parent().unwrap()).unwrap();
            let custom = b"[Service]\nExecStart=/custom";
            let legacy = include_bytes!("../../../dist/release/legacy-zenithd.service");
            fs::write(&unit, if stock { &legacy[..] } else { custom }).unwrap();
            let bytes = archive(&[(DAEMON, b"0.2.0"), (APP, b"0.2.0")]);
            install_archive(&dir, &bytes, "0.1.0", "0.2.0", |p| fs::read_to_string(p)).unwrap();
            let current = include_bytes!("../../../dist/zenithd.service");
            assert_eq!(fs::read(unit).unwrap(), if stock { &current[..] } else { custom });
        }
    }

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
    fn concurrent_retries_cannot_remove_the_trial_or_confirmed_runtime() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("bin");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join(APP), "0.1.0").unwrap();
        let lib = home.path().join("lib/zenith/0.2.0/lib/Qt");
        let archive = archive(&[(APP, b"0.2.0"), ("lib/zenith/0.2.0/lib/Qt", b"runtime")]);
        let install = || install_archive(&dir, &archive, "0.1.0", "0.2.0", |file| std::fs::read_to_string(file));
        std::thread::scope(|scope| {
            let one = scope.spawn(install);
            let two = scope.spawn(install);
            assert_ne!(one.join().unwrap().is_ok(), two.join().unwrap().is_ok());
        });
        assert!(install().is_err());
        assert_eq!(std::fs::read(&lib).unwrap(), b"runtime");
        assert_eq!(read(&dir, APP), "0.2.0");
        assert_eq!(on_start(&dir, "0.2.0"), Start::Trying);
        started_well(&dir, "0.2.0");
        assert!(install().is_err());
        assert!(!dir.join(TRIAL).exists());
        assert_eq!(std::fs::read(&lib).unwrap(), b"runtime");
    }

    #[cfg(unix)]
    #[test]
    fn failed_archive_probe_cleans_only_its_own_libraries() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("bin");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join(APP), "0.1.0").unwrap();
        let libs = home.path().join("lib/zenith");
        std::fs::create_dir_all(libs.join("0.1.0")).unwrap();
        let broken = archive(&[(APP, b"wrong version"), ("lib/zenith/0.2.0/lib/Qt", b"runtime")]);
        assert!(install_archive(&dir, &broken, "0.1.0", "0.2.0", |file| std::fs::read_to_string(file)).is_err());
        assert!(libs.join("0.1.0").exists());
        assert!(!libs.join("0.2.0").exists());
        assert_eq!(read(&dir, APP), "0.1.0");
        assert!(!dir.join(TRIAL).exists());
    }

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
        started_well(&d, "0.3.0");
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

        started_well(d, "0.1.0");
        started_well(d, "0.2.0"); // No registered start yet.
        assert_eq!(on_start(d, "0.1.0"), Start::Usual);
        assert!(d.join(TRIAL).exists() && d.join(".zenith-clips.old").exists());
        // Its first start is a trial; running well ends it and drops the old files.
        assert_eq!(on_start(d, "0.2.0"), Start::Trying);
        started_well(d, "0.2.0");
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
        confirm_start(d, "0.2.1", 100);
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
