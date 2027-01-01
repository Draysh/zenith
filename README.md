# Zenith

Clip the last minute of any game, on Linux and Windows. A small background recorder keeps
a rolling buffer while a game runs; press your shortcut and it is saved as a
clip. The app is where you browse clips, trim and cut them, and export them
at a size that fits Discord.

- **Light.** The recorder is a few megabytes and does nothing until a game
  starts. Capture and encoding happen on the GPU: on Linux through
  [gpu-screen-recorder](https://git.dec05eba.com/gpu-screen-recorder/about/),
  on Windows through Zenith's own recorder, which runs ffmpeg.
- **Separate audio.** Zenith can separate recognized chat apps and an optional
  microphone. New profiles start with the microphone off. With chat separation
  off, voices playing on the selected output can remain in game audio.
- **An editor that does not touch your files.** Trim, cut out as many parts
  as you like, undo anything. The original clip stays as it was.
- **Export to a size.** 20 MB for Discord, 50 or 500 MB for Nitro, or any
  size: resolution and frame rate are picked to fit, and the result is
  copied, ready to paste.
- **No account, and your clips stay on your computer.** The one thing Zenith
  contacts is GitHub, to see whether there is a newer version; that can be
  switched off in the settings.

## Try the Forma preview

Launch `zenith-clips --forma-editor` on Linux or start `zenith-clips.exe`
with `--forma-editor` on Windows. The [preview](docs/forma-editor.md)
shares clips and settings with the classic interface. Omit the switch to
return to classic. Add `--forma-still` to reduce motion.

## Install

On Windows, run the setup program from the
[latest release](https://github.com/Draysh/zenith-releases/releases/latest).
It installs for your user alone, brings everything it needs, and the
shortcut that saves a clip is set in the app's settings.

On Arch and its relatives, build the package from this repository. It
uses the system's Qt and is updated like any other package:

```sh
cd dist/arch && makepkg -si
systemctl --user enable --now zenithd
```

On any other Linux distribution, unpack the file ending in `-linux-x86_64.tar.gz` from the
[latest release](https://github.com/Draysh/zenith-releases/releases/latest)
and run the `install.sh` in it:

```sh
tar -xzf zenith-*-linux-x86_64.tar.gz
./zenith-*-linux-x86_64/install.sh
```

It installs for your user alone and keeps itself up to date. It brings its
own Qt, so it does not matter which one your system has (or whether it can
be changed, as on Bazzite); it needs `gpu-screen-recorder`, `ffmpeg`, `mpv`
(its library, `libmpv`) and PipeWire from your system, on a distribution
about as new as the release.

Or build it yourself anywhere, for your own user, which needs those and
Qt 6 (`qt6-declarative`), and Rust:

```sh
./dist/install.sh
```

Then bind a key to `zenithd save` in your desktop's keyboard settings,
and open Zenith from the launcher. `zenithd doctor` says whether
everything is in place.

## Using it

On first launch, review the display and audio choices, then select **Allow
recording**. **Not now** opens the library without starting capture. Return
through Settings → Show the welcome. Existing profiles that finished setup
keep their choice. The background service can run while it waits for setup.

A named microphone pauses if it is unavailable. Select **The default
microphone** if you want to follow the system default. Hover over the
recorder status for details. On Linux, disconnecting or reconnecting a
named input restarts the replay buffer. Save important moments first.

If Zenith cannot recognize a library folder after a drive change, reconnect
the original drive or choose a different destination in Settings. This
protects the original clip metadata while storage is offline.

| | |
|---|---|
| `zenithd save` | save the last seconds as a clip (your shortcut) |
| `zenithd status` | what the recorder is doing |
| `zenithd capture on\|off\|auto` | capture always, never, or while a game runs |
| `zenithd doctor` | check the setup |

Clips go to `~/Videos/Clips/<Game>/` (on Windows, `Videos\Clips` in your
user folder). Settings are in the app, and on Linux in
`~/.config/zenith-clips/config.toml`.

Games are found through Steam (and, on Windows, the other launchers); for anything else, set Capture to
"Always" in the settings.

## Source downloads

The release file ending in `-source.tar.gz` includes the matching Zenith
revision, locked Rust sources, build scripts and Linux runtime recipes.
Extract `linux-runtime-sources.tar.gz` inside it for the Arch packages,
patches, upstream references and Qt source snapshots. See the
[Windows runtime guide](docs/windows-runtime.md) for Windows source links.

## Working on it

```
crates/core     the logic, with no UI toolkit: settings, recorder state, library, edits, export
crates/daemon   zenithd, the background recorder
crates/rec      zenith-rec, what records on Windows: ffmpeg kept running, with the sound mixed in
crates/sign     makes the update key and signs releases
app             zenith-clips, the window (Rust + QML, video through libmpv)
dist            install script, systemd unit, launcher entry, Arch package
tests/fake-gsr  a stand-in for gpu-screen-recorder, for the daemon's tests
tests/fake-rec  the same for zenith-rec
```

```sh
cargo test --workspace                              # everything, including real ffmpeg exports
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p zenith -- --shot /tmp/window.png   # a picture of the window, then quit
cargo run -p zenith -- --scrolltest              # run the library top to bottom; says how fast it opened and scrolled
cargo run -p zenith -- --librarytest a.mp4      # pick, tag, rename, move, trash and undo, on a clip the test brings in itself
```

## Recording and sharing

During games controls when the buffer runs. The selected display can include
the desktop, other windows and notifications, including for 30 seconds after
a game closes. Windows can switch from a game window to monitor capture.
The buffer is kept in memory. Only the clips you save are written to your disk.

These are constant AV1 video bitrate targets in Mbps, set for fast motion.
For the same picture HEVC uses a quarter more and H.264 a third more. Audio
adds to the buffer and file size.

| AV1 recording | Low | Medium | High | Ultra |
|---|---:|---:|---:|---:|
| 720p at 30 fps | 4.5 | 7.5 | 12 | 20 |
| 720p at 60 fps | 7.5 | 12.5 | 20 | 32 |
| 1080p at 60 fps | 11.5 | 19 | 30 | 45 |
| 1440p at 60 fps | 17 | 28 | 45 | 70 |
| 1440p at 120 fps | 27.2 | 44.8 | 72 | 112 |

Other sizes and frame rates scale from these targets. Settings shows the
estimate for the selected display. Export size limits are independent.

Check both game sound and chat before exporting. Unrecognized voice programs
can remain in game sound. On Windows, if multiple detected voice apps cannot
be excluded together, the game track goes silent until separation is possible.
Imported streams without source information use numbered labels. Copy original
includes every unedited track and moment. Choose Export for the edited result.
Size presets use decimal MB (1,000,000 bytes).

Completed files that could not be filed stay in a hidden `.incoming-*`
directory under the configured clips folder. The daemon log reports the path.
Zenith retries acknowledged recordings with matching file stamps at the next
daemon start. If a clip remains, stop the recorder and check the video before
moving it into a game folder for discovery. Leave unknown files alone.

## Distribution

Zenith is licensed under the [GNU GPL version 3 or later](LICENSE).
See [distribution notices](dist/NOTICES.md) for bundled components and fonts.

See [reliability checks](docs/reliability.md) for the audit fixes and how to verify them.
