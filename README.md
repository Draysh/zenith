# Zenith

Clip the last minute of any game, on Linux and Windows. A small background recorder keeps
a rolling buffer while a game runs; press your shortcut and it is saved as a
clip. The app is where you browse clips, trim and cut them, and export them
at a size that fits Discord.

- **Light.** The recorder is a few megabytes and does nothing until a game
  starts. Capture and encoding happen on the GPU: on Linux through
  [gpu-screen-recorder](https://git.dec05eba.com/gpu-screen-recorder/about/),
  on Windows through Zenith's own recorder, which runs ffmpeg.
- **Three sound tracks.** Game, voice chat and microphone are recorded
  apart, so each can be turned down or muted afterwards.
- **An editor that does not touch your files.** Trim, cut out as many parts
  as you like, undo anything. The original clip stays as it was.
- **Export to a size.** 20 MB for Discord, 50 or 500 MB for Nitro, or any
  size: resolution and frame rate are picked to fit, and the result is
  copied, ready to paste.
- **No account, and your clips stay on your computer.** The one thing Zenith
  contacts is GitHub, to see whether there is a newer version; that can be
  switched off in the settings.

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

On any other Linux distribution, unpack the `.tar.gz` from the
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
