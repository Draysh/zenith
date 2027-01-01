//! Exports run for real, through ffmpeg. Skipped where ffmpeg is not installed.

use zenith_core::edit::Edit;
use zenith_core::export::ffmpeg::{ExportError, Job, Picture, Sound, run};
use zenith_core::export::{Preset, Source, plan};
use zenith_core::library::probe;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;

fn have_ffmpeg() -> bool {
    Command::new("ffmpeg").arg("-version").output().is_ok_and(|o| o.status.success())
}

/// A 12 second 720p60 clip with moving noise (hard to compress) and three
/// audio tracks, as the recorder would write it.
fn sample(dir: &Path) -> std::path::PathBuf {
    let out = dir.join("sample.mp4");
    let status = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(["-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=60,noise=alls=40:allf=t"])
        .args(["-f", "lavfi", "-i", "sine=frequency=440", "-f", "lavfi", "-i", "sine=frequency=660", "-f", "lavfi", "-i", "sine=frequency=880"])
        .args(["-map", "0:v", "-map", "1:a", "-map", "2:a", "-map", "3:a", "-t", "12"])
        .args(["-c:v", "libx264", "-preset", "ultrafast", "-b:v", "8M", "-g", "60", "-c:a", "aac"])
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());
    out
}

#[test]
fn fractional_frame_cuts_exclude_the_next_picture_in_both_export_modes() {
    if !have_ffmpeg() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("frames.mp4");
    // Microsecond timestamps as in the recorder's MP4s. Only the kept
    // frames are white, so a correct duration alone cannot hide a bad cut.
    let status = Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "color=black:s=320x180:r=30:d=2"])
        .args(["-vf", "drawbox=color=white:t=fill:enable='lt(n,32)+between(n,37,52)'"])
        .args(["-c:v", "libx264", "-video_track_timescale", "1000000"])
        .arg(&input).status().unwrap();
    assert!(status.success());
    let mut edit = Edit::new(2.0, 0);
    // position + one nominal frame may be a few microseconds off the
    // timestamp of the following frame.
    edit.split(32.0 / 30.0 + 0.000006);
    edit.split(37.0 / 30.0 + 0.000006);
    edit.remove(1);
    edit.trim_end(53.0 / 30.0);
    let source = Source { width: 320, height: 180, fps: 30.0, seconds: edit.kept(), has_audio: false };
    let fit = plan(source, Preset::Discord).unwrap();
    for (name, picture) in [("full.mp4", Picture::Full), ("share.mp4", Picture::Fit(fit))] {
        let output = dir.path().join(name);
        let job = Job { input: input.clone(), output: output.clone(), edit: edit.clone(), picture, sound: Sound::Mixed, beside_game: false };
        run(&job, None, &AtomicBool::new(false), |_| {}).unwrap();
        let frames = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&output)
            .args(["-vf", "scale=1:1,format=gray", "-fps_mode", "passthrough", "-f", "rawvideo", "-"]).output().unwrap();
        assert!(frames.status.success());
        assert_eq!(frames.stdout.len(), 48, "{picture:?} {:?}", frames.stdout);
        assert!(frames.stdout.iter().all(|v| *v > 230), "{picture:?} {:?}", frames.stdout);
    }
}

#[test]
fn an_edited_clip_is_exported_under_the_limit() {
    if !have_ffmpeg() {
        eprintln!("skipped: no ffmpeg");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let input = sample(dir.path());
    let meta = probe(&input).unwrap();
    assert_eq!((meta.width, meta.height, meta.audio_tracks), (1280, 720, 3));

    // Keep 0-3 s and 6-12 s, mute the third track, halve the second.
    let mut edit = Edit::new(meta.seconds, 3);
    edit.split(3.0);
    edit.split(6.0);
    edit.remove(1);
    edit.set_muted(2, true);
    edit.set_volume(1, 0.5);
    let kept = edit.kept();
    assert!((kept - 9.0).abs() < 0.2, "{kept}");

    let preset = Preset::Custom { megabytes: 1 };
    let source = Source { width: meta.width, height: meta.height, fps: meta.fps, seconds: kept, has_audio: edit.audible() };
    let p = plan(source, preset).unwrap();
    let output = dir.path().join("out/for discord.mp4");
    let job = Job { input: input.clone(), output: output.clone(), edit: edit.clone(), picture: Picture::Fit(p), sound: Sound::Mixed, beside_game: true };
    let mut seen = Vec::new();
    let bytes = run(&job, Some(preset.max_bytes()), &AtomicBool::new(false), |f| seen.push(f)).unwrap();

    assert!(bytes <= preset.max_bytes(), "{bytes} bytes for {p:?}");
    assert!(bytes > preset.max_bytes() / 2, "the budget is used: {bytes}");
    let result = probe(&output).unwrap();
    assert!((result.seconds - kept).abs() < 0.3, "{} for {kept}", result.seconds);
    assert_eq!(result.audio_tracks, 1);
    assert_eq!((result.width, result.height), (p.width, p.height));
    assert_eq!(result.codec, "h264");
    assert_eq!(seen.last(), Some(&1.0));
    assert!(seen.windows(2).all(|w| w[1] >= w[0]), "progress only moves forward");
    // Nothing is left behind beside the result.
    let left: Vec<_> = std::fs::read_dir(output.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["for discord.mp4"]);

    // Check what can actually be heard, independent of track names.
    let decoded = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&output)
        .args(["-t", "1", "-ac", "1", "-ar", "8000", "-f", "f32le", "-"]).output().unwrap();
    assert!(decoded.status.success());
    let tone = |hz: f64| {
        let mut sum = (0.0, 0.0);
        for (i, sample) in decoded.stdout.chunks_exact(4).enumerate() {
            let value = f32::from_le_bytes(sample.try_into().unwrap()) as f64;
            let (sin, cos) = (std::f64::consts::TAU * hz * i as f64 / 8000.0).sin_cos();
            sum.0 += value * sin;
            sum.1 += value * cos;
        }
        sum.0.hypot(sum.1)
    };
    assert!(tone(440.0) > 10.0);
    assert!((0.4..0.6).contains(&(tone(660.0) / tone(440.0))));
    assert!(tone(880.0) < tone(440.0) * 0.02);

    // The same edit at full quality keeps the tracks apart.
    let full = dir.path().join("out/full.mp4");
    let job = Job { input, output: full.clone(), edit, picture: Picture::Full, sound: Sound::Tracks, beside_game: false };
    std::fs::write(&full, b"created by another writer").unwrap();
    let output = zenith_core::export::ffmpeg::run_identified(&job, None, &AtomicBool::new(false), |_| {}).unwrap();
    assert!(output.current());
    let published = output.path.clone();
    assert_ne!(published, full);
    assert_eq!(std::fs::read(&full).unwrap(), b"created by another writer");
    let result = probe(&published).unwrap();
    assert_eq!((result.audio_tracks, result.width), (3, 1280));
    assert!((result.seconds - kept).abs() < 0.3);
    let saved = published.with_extension("saved");
    std::fs::rename(&published, &saved).unwrap();
    assert!(!output.current(), "missing output");
    std::fs::copy(&saved, &published).unwrap();
    assert!(!output.current(), "different file of the same size");
    std::fs::copy(&job.input, &published).unwrap();
    assert!(!output.current(), "unmuted source at the export path");
}

#[test]
fn a_result_over_the_limit_is_made_again_smaller_or_given_up() {
    if !have_ffmpeg() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let input = sample(dir.path());
    let meta = probe(&input).unwrap();
    let mut edit = Edit::new(meta.seconds, 3);
    edit.trim_end(6.0);
    // Planned for 1 MB, then held to less: the first try comes out too big.
    let source = Source { width: meta.width, height: meta.height, fps: meta.fps, seconds: edit.kept(), has_audio: true };
    let p = plan(source, Preset::Custom { megabytes: 1 }).unwrap();
    let output = dir.path().join("out/smaller.mp4");
    let job = Job { input, output: output.clone(), edit, picture: Picture::Fit(p), sound: Sound::Mixed, beside_game: false };
    let limit = 600 * 1024;
    let mut seen = Vec::new();
    let bytes = run(&job, Some(limit), &AtomicBool::new(false), |f| seen.push(f)).unwrap();
    assert!(bytes <= limit && bytes > limit / 2, "{bytes} bytes");
    assert_eq!(std::fs::metadata(&output).unwrap().len(), bytes);
    assert_eq!(seen.last(), Some(&1.0));
    assert!(seen.windows(2).all(|w| w[1] > w[0]), "progress only moves forward, also through another try: {seen:?}");

    // A limit the sound alone is over: every try is too big, and nothing is left.
    let mut seen = Vec::new();
    let err = run(&job, Some(20 * 1024), &AtomicBool::new(false), |f| seen.push(f)).unwrap_err();
    assert!(matches!(err, ExportError::TooBig { actual, limit: 20480 } if actual > 20480), "{err}");
    assert!(seen.windows(2).all(|w| w[1] > w[0]) && seen.last().is_some_and(|f| *f < 1.0), "{seen:?}");
    let left: Vec<_> = std::fs::read_dir(output.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["smaller.mp4"], "the result from before is still there, and nothing else");
}

#[test]
fn sound_moved_against_the_picture_exports_at_the_same_length() {
    if !have_ffmpeg() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let input = sample(dir.path());
    let meta = probe(&input).unwrap();
    // Later runs into silence at the start, earlier past the end of the file.
    for (offset, sound, tracks) in [(400, Sound::Mixed, 1), (-400, Sound::Tracks, 3)] {
        let mut edit = Edit::new(meta.seconds, 3);
        edit.split(3.0);
        edit.split(6.0);
        edit.remove(1);
        edit.set_audio_offset(offset);
        let output = dir.path().join(format!("moved {offset}.mp4"));
        let job = Job { input: input.clone(), output: output.clone(), edit: edit.clone(), picture: Picture::Full, sound, beside_game: false };
        run(&job, None, &AtomicBool::new(false), |_| {}).unwrap();
        let result = probe(&output).unwrap();
        assert_eq!(result.audio_tracks, tracks, "moved by {offset}");
        let lengths = Command::new("ffprobe")
            .args(["-v", "error", "-select_streams", "a", "-show_entries", "stream=duration", "-of", "csv=p=0"])
            .arg(&output).output().unwrap();
        assert!(lengths.status.success());
        let times = String::from_utf8(lengths.stdout).unwrap();
        assert_eq!(times.lines().count(), tracks as usize);
        for duration in times.lines() {
            assert!((duration.parse::<f64>().unwrap() - edit.kept()).abs() < 0.1, "audio length {duration} moved by {offset}");
        }
        assert!((result.seconds - edit.kept()).abs() < 0.5, "{} for {} moved by {offset}", result.seconds, edit.kept());
    }
}

#[test]
fn a_cancelled_or_failed_export_leaves_nothing() {
    if !have_ffmpeg() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("out.mp4");
    let job = |input: &Path| Job { input: input.into(), output: output.clone(), edit: Edit::new(5.0, 0), picture: Picture::Full, sound: Sound::Mixed, beside_game: false };
    let err = run(&job(&dir.path().join("missing.mp4")), None, &AtomicBool::new(false), |_| {}).unwrap_err();
    assert!(matches!(err, ExportError::Failed(_)), "{err}");
    let input = sample(dir.path());
    let err = run(&job(&input), None, &AtomicBool::new(true), |_| {}).unwrap_err();
    assert!(matches!(err, ExportError::Cancelled), "{err}");
    let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["sample.mp4"]);
}

#[test]
fn library_thumbnail_skips_a_fade_but_frame_extraction_stays_exact() {
    if !have_ffmpeg() { return; }
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("fade.mp4");
    let made = Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "color=black:s=160x90:r=10:d=3"])
        .args(["-vf", "drawbox=color=white:t=fill:enable='gte(t,1.5)'", "-c:v", "libx264"])
        .arg(&input)
        .status()
        .unwrap();
    assert!(made.success());
    let cache = zenith_core::media::Cache::new(dir.path().join("cache"));
    let card = cache.thumbnail(&input, 3.0).unwrap();
    let exact = dir.path().join("exact.jpg");
    zenith_core::media::thumbnail(&input, 1.0, 640, &exact).unwrap();
    let brightness = |path: &Path| {
        let frame = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(path)
            .args(["-vf", "scale=1:1", "-pix_fmt", "gray", "-f", "rawvideo", "-"])
            .output().unwrap();
        assert!(frame.status.success());
        frame.stdout[0]
    };
    assert!(brightness(&card) > 200);
    assert!(brightness(&exact) < 30);
}

#[test]
fn a_clip_gets_its_pictures_and_waveforms() {
    use zenith_core::media::Cache;
    if !have_ffmpeg() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let input = sample(dir.path());
    let cache = Cache::new(dir.path().join("cache"));

    let thumb = cache.thumbnail(&input, 12.0).unwrap();
    let meta = probe_image(&thumb);
    assert_eq!(meta, (640, 360));
    assert_eq!(cache.thumbnail(&input, 12.0).unwrap(), thumb, "the second time it is the cached file");

    let strip = cache.filmstrip(&input, 12.0, 8).unwrap();
    assert_eq!(probe_image(&strip), (160 * 8, 90));

    // The sample has one keyframe per second. Inspect the final half-second
    // after the last keyframe at a closer zoom.
    let zoomed = cache.filmstrip(&input, 12.0, 24).unwrap();
    let last = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(zoomed)
        .args(["-vf", "crop=160:90:iw-160:0", "-pix_fmt", "gray", "-f", "rawvideo", "-"])
        .output()
        .unwrap();
    assert!(last.status.success() && last.stdout.iter().any(|&pixel| pixel > 100), "empty filmstrip tail");

    let wave = cache.waveform(&input, 1, 50).unwrap();
    assert_eq!(wave.len(), 50);
    assert!(wave.iter().all(|p| (0.05..=1.0).contains(p)), "a steady tone: {wave:?}");
    assert_eq!(cache.waveform(&input, 1, 50).unwrap(), wave);
    assert!(cache.waveform(&input, 9, 50).is_err(), "there is no tenth track");
    assert!(cache.thumbnail(&dir.path().join("missing.mp4"), 1.0).is_err());
}

#[test]
fn card_previews_keep_still_detail_and_do_not_replace_timeline_strips() {
    use zenith_core::media::Cache;
    if !have_ffmpeg() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path().join("cache"));
    let input = dir.path().join("clip.mp4");
    let mut previous = None;
    for (size, expected) in [("1280x720", (4 * 640, 3 * 360)), ("720x1280", (4 * 360, 3 * 640))] {
        let made = Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "lavfi", "-i", &format!("testsrc2=size={size}:rate=10")])
            .args(["-t", "2", "-c:v", "libx264", "-preset", "ultrafast", "-g", "4"])
            .arg(&input)
            .status()
            .unwrap();
        assert!(made.success());
        let timeline = cache.filmstrip(&input, 2.0, 12).unwrap();
        let preview = cache.card_preview(&input, 2.0).unwrap();
        assert_ne!(preview, timeline);
        assert_eq!(probe_image(&timeline).0, 12 * 160);
        assert_eq!(probe_image(&preview), expected);
        assert_eq!(cache.card_preview(&input, 2.0).unwrap(), preview);
        assert_ne!(previous.as_ref(), Some(&preview), "replacing a clip must invalidate its cached sheet");
        previous = Some(preview);
    }
}

fn probe_image(file: &Path) -> (u32, u32) {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "stream=width,height", "-of", "csv=p=0"])
        .arg(file)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let (w, h) = text.trim().split_once(',').unwrap();
    (w.parse().unwrap(), h.parse().unwrap())
}
