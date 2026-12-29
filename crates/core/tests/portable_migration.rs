//! Run with preverified, absolute paths to two different Linux release archives:
//! ZENITH_PREVIOUS=... ZENITH_CANDIDATE=... cargo test -p zenith-core --test portable_migration -- --ignored --nocapture
//! Use a TMPDIR with room for both runtimes outside any target directory.
//! Optionally supply ZENITH_MIGRATION_CLIPS, a directory containing three short
//! three-track MP4 files. Only copies are exposed to the installed apps.
#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use zenith_core::config::Config;
use zenith_core::edit::Edit;
use zenith_core::install::{self, APP, DAEMON};
use zenith_core::library::{Filter, Library};

fn archive(key: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(key).expect(key))
        .canonicalize()
        .unwrap()
}

fn run(home: &Path, program: impl AsRef<Path>) -> Command {
    let mut cmd = Command::new(program.as_ref());
    cmd.env_clear()
        .current_dir(home)
        .env("HOME", home)
        .env("LANG", "C.UTF-8")
        .env("TMPDIR", home.join("run"))
        .env("PATH", format!("{}/bin:/usr/bin:/bin", home.display()))
        .env("XDG_RUNTIME_DIR", home.join("run"))
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .env("PULSE_SERVER", "unix:/nonexistent")
        .env("ZENITH_SOCKET", home.join("no-daemon.sock"))
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("QT_QUICK_BACKEND", "software");
    cmd
}

fn version(home: &Path, path: &Path) -> String {
    let output = run(home, path).arg("--version").output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .unwrap()
        .split_whitespace()
        .last()
        .unwrap()
        .to_owned()
}

#[test]
#[ignore = "requires two preverified Linux portable release archives"]
fn interrupted_then_confirmed_upgrade() {
    // A folder called target marks an executable as a development build.
    let scratch = tempfile::tempdir().unwrap();
    let home = scratch.path();
    let bin = home.join(".local/bin");
    let app = bin.join(APP);
    assert_eq!(
        install::here_at(&app, false),
        install::Here::Portable,
        "use a TMPDIR outside target"
    );
    let data = home.join(".local/share/zenith-clips");
    let clips = home.join("Clips/Fixture");
    for folder in [&clips, &data, &home.join("bin"), &home.join("run")] {
        fs::create_dir_all(folder).unwrap();
    }
    fs::set_permissions(home.join("run"), fs::Permissions::from_mode(0o700)).unwrap();
    let stub = home.join("bin/systemctl");
    fs::write(&stub, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        run(home, "tar")
            .arg("xzf")
            .arg(archive("ZENITH_PREVIOUS"))
            .status()
            .unwrap()
            .success()
    );
    let stage = fs::read_dir(home)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.join("install.sh").is_file())
        .unwrap();
    assert!(
        run(home, stage.join("install.sh"))
            .status()
            .unwrap()
            .success()
    );
    let from = version(home, &app);
    let next = fs::read(archive("ZENITH_CANDIDATE")).unwrap();
    let daemon_bytes = install::unpack(&next)
        .unwrap()
        .into_iter()
        .find(|(name, _)| name == DAEMON)
        .unwrap()
        .1;
    let probe = home.join("next-daemon");
    fs::write(&probe, daemon_bytes).unwrap();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o700)).unwrap();
    let to = version(home, &probe);
    assert!(semver::Version::parse(&to).unwrap() > semver::Version::parse(&from).unwrap());
    println!("Testing {from} -> {to}");

    if let Some(dir) = std::env::var_os("ZENITH_MIGRATION_CLIPS") {
        for entry in fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "mp4"))
            .take(3)
        {
            fs::copy(entry.path(), clips.join(entry.file_name())).unwrap();
        }
    } else {
        let video = clips.join("a.mp4");
        assert!(
            run(home, "ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=320x180:rate=30",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine",
                    "-map",
                    "0:v",
                    "-map",
                    "1:a",
                    "-map",
                    "1:a",
                    "-map",
                    "1:a",
                    "-t",
                    "6"
                ])
                .arg(&video)
                .status()
                .unwrap()
                .success()
        );
        for file in ["b.mp4", "c.mp4"] {
            fs::copy(&video, clips.join(file)).unwrap();
        }
    }
    let settings = home.join(".config/zenith-clips/config.toml");
    let mut cfg = Config::default();
    cfg.library.dir = home.join("Clips");
    cfg.capture.buffer_secs = 75;
    cfg.editor.chat_volume = 0.75;
    cfg.look.accent = "#FF3399".into();
    cfg.updates.check = false;
    cfg.save(&settings).unwrap();
    fs::write(data.join("welcomed"), "").unwrap();
    let shot = |name: &str, args: &[&str]| {
        let out = home.join(format!("{name}.png"));
        let output = run(home, "timeout")
            .arg("20")
            .arg(&app)
            .args(args)
            .arg("--shot")
            .arg(&out)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(fs::metadata(out).unwrap().len() > 1000);
    };
    shot("stable", &[]);
    let db = || Library::open(&data.join("library.db")).unwrap();
    let all = || db().list(&Filter::default()).unwrap();
    let before = all();
    assert_eq!(before.len(), 3);
    let clip = &before[0];
    assert_eq!(clip.tracks.len(), 3);
    let mut edit = Edit::new(clip.seconds, 3);
    edit.trim_start(1.);
    edit.trim_end(4.);
    edit.set_volume(0, 0.5);
    edit.set_muted(1, true);
    edit.set_audio_offset(95);
    db().set_edit(clip.id, Some(&edit)).unwrap();
    db().set_favorite(clip.id, true).unwrap();
    db().set_tags(clip.id, &["raid".into(), "rare".into()])
        .unwrap();
    db().set_notes(clip.id, "Keep this cut").unwrap();
    let expected = all();
    assert!(expected[0].favorite);
    assert_eq!(expected[0].tags, ["raid", "rare"]);
    assert_eq!(expected[0].notes, "Keep this cut");
    assert_eq!(expected[0].edit.as_ref(), Some(&edit));
    let check = |label: &str, want: &str| {
        assert_eq!(version(home, &app), want);
        assert_eq!(version(home, &bin.join(DAEMON)), want);
        assert_eq!(Config::load(&settings).unwrap(), cfg);
        assert_eq!(all(), expected);
        println!(
            "{label}: settings, all three clips, tracks, tags, favourite, notes and edit preserved"
        );
    };
    let path = clip.path.to_str().unwrap();
    shot("stable-edit", &["--open", path]);
    check("Stable", &from);
    let upgrade =
        || install::install_archive(&bin, &next, &from, &to, |p| Ok(version(home, p))).unwrap();
    let trial = bin.join(".zenith-update.json");
    upgrade();
    check("On trial", &to);
    let candidate = || {
        run(home, &app)
            .args(["--forma-editor", "--open", path])
            .spawn()
            .unwrap()
    };
    let mut first = candidate();
    std::thread::sleep(Duration::from_secs(3));
    assert!(first.try_wait().unwrap().is_none());
    first.kill().unwrap();
    first.wait().unwrap();
    assert!(trial.exists());
    shot("rolled-back", &["--open", path]);
    check("Rollback", &from);
    assert_eq!(install::rolled_back(&bin).as_ref(), Some(&to));
    assert!(!home.join(".local/lib/zenith").join(&to).exists());
    for name in [APP, DAEMON] {
        assert!(
            fs::read(bin.join(name)).unwrap() == fs::read(stage.join("bin").join(name)).unwrap()
        );
    }
    upgrade();
    let mut second = candidate();
    for _ in 0..150 {
        if !trial.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Confirmation removes the journal before retiring backups and the old
    // runtime. Acquire the same directory lock so we cannot interrupt cleanup.
    let guard = fs::File::open(&bin).unwrap();
    guard.lock().unwrap();
    assert!(second.try_wait().unwrap().is_none());
    second.kill().unwrap();
    second.wait().unwrap();
    drop(guard);
    assert!(!trial.exists());
    assert_eq!(install::rolled_back(&bin), None);
    shot("updated", &["--forma-editor", "--open", path]);
    check("Confirmed upgrade", &to);
    for file in [
        ".zenithd.old",
        ".zenith-clips.old",
        ".zenithd.new",
        ".zenith-clips.new",
    ] {
        assert!(!bin.join(file).exists(), "leftover {file}");
    }
    let libs = home.join(".local/lib/zenith");
    assert!(!libs.join(from).exists());
    assert!(libs.join(to).is_dir());
}
