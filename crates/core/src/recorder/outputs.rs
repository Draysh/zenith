//! What the recorder can do on this machine, asked of the recorder itself:
//! the monitors (their names and sizes) and the codecs the GPU encodes.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long the recorder gets to answer a question about the machine. It
/// answers in well under a second; one that hangs (a display server that
/// does not reply, a sound server that is gone) must not hang the asker.
pub const ASK_WITHIN: Duration = Duration::from_secs(8);

/// Run `command` and give what it printed and whether it ended well, when
/// it ended within `within`. One that takes longer is ended and counts as
/// not having answered.
pub fn said_within(mut command: Command, within: Duration) -> Option<(bool, String)> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    // Read aside, so that a full pipe never stops the program from ending.
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = stdout.read_to_end(&mut text);
        let _ = tell.send(text);
    });
    let until = Instant::now() + within;
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            _ => break None,
        }
    };
    let Some(status) = ended else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    // It has ended, so what it printed is all there; a helper of its that
    // lives on and holds the pipe open is not waited for.
    let text = told.recv_timeout(Duration::from_secs(1)).ok()?;
    Some((status.success(), String::from_utf8_lossy(&text).into_owned()))
}

/// Ask the recorder a question it answers by printing a list.
fn ask(recorder: &str, question: &str) -> Option<(bool, String)> {
    let mut command = crate::paths::command(recorder);
    command.arg(question);
    said_within(command, ASK_WITHIN)
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Output {
    /// The plug it is on, which is what the recorder knows it by.
    pub name: String,
    pub size: (u32, u32),
    /// The name on the monitor itself (`M27Q`); empty when it gives none.
    pub model: String,
}

impl Output {
    /// What a person is shown: the monitor's own name, or else its plug.
    pub fn label(&self) -> &str {
        if self.model.is_empty() { &self.name } else { &self.model }
    }
}

/// What a laptop's own screen is called. The name it gives is the panel's
/// part number, which nobody knows it by.
pub const BUILT_IN: &str = "Built-in display";

/// The name in what a monitor tells about itself (its EDID).
fn edid_name(edid: &[u8]) -> Option<String> {
    if !edid.starts_with(&[0, 255, 255, 255, 255, 255, 255, 0]) {
        return None;
    }
    // Four blocks of 18 bytes, one of which may be marked as the name.
    let block = edid.get(54..126)?.chunks_exact(18).find(|b| b.starts_with(&[0, 0, 0, 0xFC, 0]))?;
    let text = block[5..].split(|&b| b == b'\n').next()?;
    let name: String = text.iter().map(|&b| b as char).filter(|c| c.is_ascii_graphic() || *c == ' ').collect();
    Some(name.trim().to_string()).filter(|n| !n.is_empty())
}

/// Give each of `outputs` the name its monitor goes by. Windows' recorder
/// has already told it; Linux keeps what each monitor says about itself in
/// `drm`. Two alike are told apart by the plug they are on.
fn name_them(outputs: &mut [Output], drm: &Path) {
    let cards: Vec<_> = std::fs::read_dir(drm).into_iter().flatten().flatten().collect();
    for output in outputs.iter_mut().filter(|o| o.model.is_empty()) {
        if ["eDP-", "LVDS-", "DSI-"].iter().any(|plug| output.name.starts_with(plug)) {
            output.model = BUILT_IN.into();
            continue;
        }
        // `card1-DP-1` is DP-1 on the second graphics card.
        let found = cards.iter().filter(|card| card.file_name().to_string_lossy().split_once('-').is_some_and(|(_, plug)| plug == output.name));
        output.model = found.filter_map(|card| edid_name(&std::fs::read(card.path().join("edid")).ok()?)).next().unwrap_or_default();
    }
    let models: Vec<String> = outputs.iter().map(|o| o.model.clone()).collect();
    for output in outputs {
        if !output.model.is_empty() && models.iter().filter(|m| **m == output.model).count() > 1 {
            output.model = format!("{} ({})", output.model, output.name);
        }
    }
}

/// The recorder's list with the monitors' own names.
pub fn named(text: &str) -> Vec<Output> {
    let mut outputs = parse(text);
    let drm = std::env::var_os("ZENITH_DISPLAYS").map_or_else(|| PathBuf::from("/sys/class/drm"), PathBuf::from);
    name_them(&mut outputs, &drm);
    outputs
}

/// Read the recorder's `--list-capture-options`: a line a monitor,
/// `DP-1|2560x1440` and on Windows its own name after that, among other things it can capture (`region`, `portal`).
pub fn parse(text: &str) -> Vec<Output> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.trim().splitn(3, '|');
            let (name, size) = (parts.next()?, parts.next()?);
            let model = parts.next().unwrap_or_default().trim().to_string();
            let (w, h) = size.split_once('x')?;
            let size = (w.parse().ok()?, h.parse().ok()?);
            (size.0 > 0 && size.1 > 0).then(|| Output { name: name.to_string(), size, model })
        })
        .collect()
}

/// The monitors the recorder can capture, as it sees them (a turned monitor
/// has its sides swapped). Empty when it cannot be asked.
pub fn list(recorder: &str) -> Vec<Output> {
    ask(recorder, "--list-capture-options").map(|(_, text)| named(&text)).unwrap_or_default()
}

/// Read the codecs out of the recorder's `--info`: the lines of its
/// `video_codecs` section.
pub fn parse_codecs(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .skip_while(|l| *l != "section=video_codecs")
        .skip(1)
        .take_while(|l| !l.starts_with("section="))
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

/// The codecs this machine's GPU can record with (`h264`, `hevc`, `av1`
/// among others). Empty when the recorder cannot be asked.
pub fn codecs(recorder: &str) -> Vec<String> {
    ask(recorder, "--info").map(|(_, text)| parse_codecs(&text)).unwrap_or_default()
}

/// What to record for a `source` setting: the recorder's `-w` value and the
/// size of the picture. `screen` is the largest monitor, the first of them
/// when several are as large; a monitor's name is that monitor. When the recorder cannot be asked, the setting is passed
/// on as it is and 1080p is assumed.
pub fn resolve(source: &str, outputs: &[Output]) -> (String, (u32, u32)) {
    let area = |o: &&Output| o.size.0 as u64 * o.size.1 as u64;
    // `max_by_key` keeps the last of equals; looked through backwards, that is the first.
    let largest = outputs.iter().rev().max_by_key(area);
    let picked = match source {
        "screen" => largest.filter(|o| !o.name.is_empty()),
        "portal" => None,
        name => outputs.iter().find(|o| o.name == name),
    };
    match picked {
        Some(o) => (o.name.clone(), o.size),
        None => (source.to_string(), largest.map_or((1920, 1080), |o| o.size)),
    }
}

/// Something sound can be recorded from: what plays on a set of speakers
/// or headphones, or a microphone.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioDevice {
    /// The name the recorder knows it by.
    pub name: String,
    /// The name a person knows it by.
    pub label: String,
}

/// What stands for "whichever is the default" among outputs and inputs.
pub const DEFAULT_OUTPUT: &str = "default_output";
pub const DEFAULT_INPUT: &str = "default_input";

impl AudioDevice {
    /// A microphone, as opposed to what is playing on an output. The
    /// recorder lists an output as the "monitor" of it.
    pub fn is_input(&self) -> bool {
        self.name != DEFAULT_OUTPUT && !self.name.ends_with(".monitor")
    }

    /// The label without the recorder's "Monitor of " in front.
    pub fn plain_label(&self) -> &str {
        self.label.strip_prefix("Monitor of ").unwrap_or(&self.label)
    }
}

/// The recorder's `--list-audio-devices`: a `name|description` on each line.
pub fn parse_audio_devices(text: &str) -> Vec<AudioDevice> {
    text.lines()
        .filter_map(|line| {
            let (name, label) = line.trim().split_once('|')?;
            (!name.is_empty() && !name.contains(' ')).then(|| AudioDevice { name: name.into(), label: label.trim().into() })
        })
        .collect()
}

/// The devices sound can be recorded from here; none when the recorder
/// cannot be asked.
pub fn audio_devices(recorder: &str) -> Vec<AudioDevice> {
    ask(recorder, "--list-audio-devices").filter(|(well, _)| *well).map(|(_, text)| parse_audio_devices(&text)).unwrap_or_default()
}

/// Speaker fallback is independent of permission to record a microphone.
pub fn output_device(chosen: &str, devices: &[AudioDevice]) -> String {
    if chosen.ends_with(".monitor") && (devices.is_empty() || devices.iter().any(|d| d.name == chosen)) {
        chosen.to_string()
    } else {
        DEFAULT_OUTPUT.to_string()
    }
}

/// A named microphone is permission to use only that input. An empty
/// enumeration cannot confirm it. Following system changes is opt-in.
pub fn microphone_available(chosen: &str, devices: &[AudioDevice]) -> bool {
    chosen == DEFAULT_INPUT || devices.iter().any(|d| d.is_input() && d.name == chosen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_devices_are_read_and_told_apart() {
        let devices = parse_audio_devices(
            "default_output|Default output\ndefault_input|Default input\nalsa_output.usb-FiiO.analog-stereo.monitor|Monitor of FiiO K7 Analog Stereo\nalsa_input.usb-Wave_3.mono-fallback|Elgato Wave 3 Mono\nWARNING: no line like the others\n",
        );
        assert_eq!(devices.len(), 4);
        let inputs: Vec<&str> = devices.iter().filter(|d| d.is_input()).map(|d| d.name.as_str()).collect();
        assert_eq!(inputs, ["default_input", "alsa_input.usb-Wave_3.mono-fallback"]);
        assert_eq!(devices[2].plain_label(), "FiiO K7 Analog Stereo");
        assert_eq!(devices[3].plain_label(), "Elgato Wave 3 Mono");
    }

    #[test]
    fn only_a_missing_speaker_can_fall_back_automatically() {
        let devices = parse_audio_devices("default_input|Default input\nmic.usb|USB microphone\nheadset.monitor|Speaker\n");
        assert!(microphone_available("mic.usb", &devices));
        assert!(!microphone_available("mic.gone", &devices));
        assert!(!microphone_available("mic.usb", &[]));
        assert!(!microphone_available("headset.monitor", &devices));
        assert!(microphone_available(DEFAULT_INPUT, &[]));
        assert_eq!(output_device("headset.monitor", &devices), "headset.monitor");
        assert_eq!(output_device("gone.monitor", &devices), DEFAULT_OUTPUT);
        assert_eq!(output_device("mic.usb", &[]), DEFAULT_OUTPUT);
        assert_eq!(output_device(DEFAULT_INPUT, &devices), DEFAULT_OUTPUT);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_does_not_answer_in_time_is_ended() {
        let sh = |script: &str| {
            let mut command = Command::new("sh");
            command.args(["-c", script]);
            command
        };
        assert_eq!(said_within(sh("echo 'DP-1|1x1'"), Duration::from_secs(5)), Some((true, "DP-1|1x1\n".to_string())));
        assert_eq!(said_within(sh("echo no; exit 3"), Duration::from_secs(5)), Some((false, "no\n".to_string())));
        let began = Instant::now();
        assert_eq!(said_within(sh("echo early; exec sleep 30"), Duration::from_millis(200)), None);
        assert!(began.elapsed() < Duration::from_secs(5), "it was not waited for");
        assert_eq!(said_within(Command::new("/nonexistent/recorder"), Duration::from_secs(1)), None);
    }

    fn out(name: &str, w: u32, h: u32) -> Output {
        Output { name: name.into(), size: (w, h), model: String::new() }
    }

    fn edid(name: &str) -> Vec<u8> {
        let mut edid = vec![0u8; 128];
        edid[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]);
        edid[90..95].copy_from_slice(&[0, 0, 0, 0xFC, 0]);
        edid[95..108].copy_from_slice(&format!("{name}\n            ").as_bytes()[..13]);
        edid
    }

    #[test]
    fn a_monitor_tells_its_name() {
        assert_eq!(edid_name(&edid("M27Q")).as_deref(), Some("M27Q"));
        assert_eq!(edid_name(&edid("DELL U2720QM!")).as_deref(), Some("DELL U2720QM!"), "the longest there can be");
        assert_eq!(edid_name(&edid("")), None);
        assert_eq!(edid_name(&edid("M27Q")[..100]), None, "cut short");
        assert_eq!(edid_name(&[0; 128]), None);
    }

    #[test]
    fn monitors_go_by_their_own_names() {
        let drm = tempfile::tempdir().unwrap();
        for (plug, name) in [("card1-DP-1", "M27Q"), ("card1-DP-2", "Twin"), ("card1-HDMI-A-1", "Twin"), ("card1-eDP-1", "B156HAN02")] {
            std::fs::create_dir(drm.path().join(plug)).unwrap();
            std::fs::write(drm.path().join(plug).join("edid"), edid(name)).unwrap();
        }
        let mut outs = parse("DP-1|2560x1440\nDP-2|1920x1080\nHDMI-A-1|1920x1080\neDP-1|1920x1080\nDP-3|1920x1080\nDISPLAY1|1920x1080|Odyssey G7\n");
        name_them(&mut outs, drm.path());
        let labels: Vec<_> = outs.iter().map(Output::label).collect();
        assert_eq!(labels, ["M27Q", "Twin (DP-2)", "Twin (HDMI-A-1)", BUILT_IN, "DP-3", "Odyssey G7"]);
        assert_eq!(resolve("DP-2", &outs).0, "DP-2", "the setting stays the plug");
    }

    #[test]
    fn the_recorder_list_is_read() {
        let outs = parse("DP-1|2560x1440\nHDMI-A-1|1080x1920\nregion\nportal\n");
        assert_eq!(outs, [out("DP-1", 2560, 1440), out("HDMI-A-1", 1080, 1920)]);
        assert!(parse("WARNING: something\n").is_empty());
    }

    #[test]
    fn the_codec_list_is_read() {
        let info = "section=system_info\ndisplay_server|wayland\nsection=video_codecs\nh264\nhevc\nav1\nsection=image_formats\njpeg\n";
        assert_eq!(parse_codecs(info), ["h264", "hevc", "av1"]);
        assert!(parse_codecs("nothing").is_empty());
    }

    #[test]
    fn the_source_setting_picks_a_monitor() {
        let outs = [out("HDMI-A-1", 1920, 1080), out("DP-1", 2560, 1440)];
        assert_eq!(resolve("screen", &outs), ("DP-1".into(), (2560, 1440)));
        assert_eq!(resolve("HDMI-A-1", &outs), ("HDMI-A-1".into(), (1920, 1080)));
        assert_eq!(resolve("DP-9", &outs), ("DP-9".into(), (2560, 1440)), "an unknown name is passed on");
        assert_eq!(resolve("portal", &outs), ("portal".into(), (2560, 1440)));
        assert_eq!(resolve("screen", &[]), ("screen".into(), (1920, 1080)));
    }

    #[test]
    fn of_monitors_as_large_the_first_is_recorded() {
        let outs = [out("DP-1", 1920, 1080), out("HDMI-A-1", 1920, 1080), out("DP-2", 1080, 1920)];
        assert_eq!(resolve("screen", &outs), ("DP-1".into(), (1920, 1080)));
    }
}
