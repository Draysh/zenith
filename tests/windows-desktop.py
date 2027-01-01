"""Zenith as a person uses it, on the real screen of a Windows computer.

    windows-desktop.py <folder Zenith is installed in> <ffmpeg's bin folder> <work folder>

A stand-in game fills the screen with a colour that changes. Zenith is to
name the monitor, wait while nothing is played, start with the game, record
what is on screen, save on a press of the real clip key, write nothing to
the disk until then, not grow, and stop after the game. Nothing here is
Zenith's own test picture or test sound.
"""
import csv, ctypes, io, json, os, pathlib, shutil, struct, subprocess, sys, time

BUFFER = 15
GAME = "Stand-in Game"
OURS = {"zenithd.exe", "zenith-rec.exe", "ffmpeg.exe"}
CONFIG = """[capture]
buffer_secs = {buffer}
fps = 30
codec = "{codec}"
quality = "low"
activation = "game"
hotkey = "Ctrl+Alt+F9"

[audio]
game = true
chat = false
microphone = false

[library]
dir = {clips}

[[games.added]]
name = "{game}"
program = "StandInGame.exe"
"""


def say(text):
    print(f"desktop: {text}", flush=True)


def run(*words, env=None, seconds=100):
    done = subprocess.run([str(w) for w in words], env=env, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=seconds)
    return done.returncode, done.stdout, done.stderr


def until(what, seconds, ready):
    """Wait for `ready` to give something, and say how long it took."""
    began = time.monotonic()
    while not (found := ready()):
        assert time.monotonic() - began < seconds, f"waited {seconds} s for {what}"
        time.sleep(0.5)
    say(f"{what} after {time.monotonic() - began:.0f} s")
    return found


def screen_size():
    """The main monitor's mode as Windows has it, unscaled."""
    mode = ctypes.create_string_buffer(220)
    struct.pack_into("<H", mode, 68, 220)
    assert ctypes.windll.user32.EnumDisplaySettingsW(None, -1, mode), "Windows names no display mode"
    return struct.unpack_from("<II", mode, 172)


def press(*keys):
    for key in keys:
        ctypes.windll.user32.keybd_event(key, 0, 0, 0)
        time.sleep(0.05)
    for key in reversed(keys):
        ctypes.windll.user32.keybd_event(key, 0, 2, 0)


def size_of(pid):
    """A process's own memory in megabytes, and how many handles it holds."""
    kernel = ctypes.windll.kernel32
    kernel.OpenProcess.restype = ctypes.c_void_p
    process = kernel.OpenProcess(0x1000, False, pid)
    if not process:
        return None
    process = ctypes.c_void_p(process)
    try:
        counters = ctypes.create_string_buffer(80)
        struct.pack_into("<I", counters, 0, 80)
        handles = ctypes.c_uint32()
        if not kernel.K32GetProcessMemoryInfo(process, counters, 80) or not kernel.GetProcessHandleCount(process, ctypes.byref(handles)):
            return None
        return struct.unpack_from("<Q", counters, 72)[0] / 1e6, handles.value
    finally:
        kernel.CloseHandle(process)


def sizes():
    listed = run("tasklist", "/FO", "CSV", "/NH")[1]
    found = {}
    for row in csv.reader(io.StringIO(listed)):
        if len(row) > 1 and row[0].lower() in OURS and (size := size_of(int(row[1]))):
            found[row[0].lower(), int(row[1])] = size
    return found


def on_disk(folder):
    total = 0
    for path in folder.rglob("*"):
        try:
            total += path.stat().st_size if path.is_file() else 0
        except OSError:
            pass  # gone in the meantime
    return total


def look_at(clip, tools):
    """The clip's streams, length, and the colour in the middle of its
    picture twice a second. Every frame is decoded on the way."""
    code, out, err = run(tools / "ffprobe", "-v", "error", "-show_entries", "stream=codec_type,codec_name,width,height:format=duration", "-of", "json", clip)
    assert code == 0, f"the clip cannot be read: {err}"
    about = json.loads(out)
    done = subprocess.run([str(tools / "ffmpeg"), "-v", "error", "-xerror", "-i", str(clip), "-vf", "crop=iw/4:ih/4,fps=2,scale=1:1:flags=area,format=rgb24", "-an", "-f", "rawvideo", "-"],
                          capture_output=True, timeout=180)
    assert done.returncode == 0, f"the clip cannot be played: {done.stderr.decode(errors='replace')}"
    raw = done.stdout
    return about["streams"], float(about["format"]["duration"]), [tuple(raw[i:i + 3]) for i in range(0, len(raw) - 2, 3)]


def check(clip, tools, screen):
    streams, seconds, colours = look_at(clip, tools)
    kinds = [s["codec_type"] for s in streams]
    video = streams[0]
    say(f"{clip.name}: {video['codec_name']} {video['width']}x{video['height']}, {seconds:.1f} s, {kinds}")
    assert kinds == ["video", "audio"], kinds
    assert (video["width"], video["height"]) == screen, f"the screen is {screen}"
    assert BUFFER - 2 <= seconds <= BUFFER + 2, f"{seconds} s, not {BUFFER}"
    strong = [c for c in colours if max(c) - min(c) > 60]
    assert len(strong) >= 0.9 * len(colours) and colours, f"this is not the game's picture: {colours}"
    # Which of the three colours leads: all of them do in turn.
    leading = {c.index(max(c)) for c in strong}
    assert len(leading) == 3, f"the picture stood still: {colours}"


def main(app, tools, root):
    app, tools, root = (pathlib.Path(p).resolve() for p in (app, tools, root))
    config, data, clips = root / "config/Zenith", root / "data/Zenith", root / "clips"
    for folder in (config, data, clips):
        folder.mkdir(parents=True)
    (data / "welcomed").touch()
    env = {k: v for k, v in os.environ.items() if not k.startswith("ZENITH_")}
    env.update(APPDATA=str(root / "config"), LOCALAPPDATA=str(root / "data"), USERPROFILE=str(root))

    screen = screen_size()
    monitors = [line.split("|") for line in run(app / "zenith-rec.exe", "--list-capture-options", env=env)[1].splitlines() if "|" in line]
    say(f"the screen is {screen[0]}x{screen[1]}; monitors: {monitors}")
    assert any(m[1] == f"{screen[0]}x{screen[1]}" for m in monitors), "the monitor is not listed at its size"
    formats = run(app / "zenith-rec.exe", "--info", env=env)[1].split()
    # The newest format, whether this computer can record it or not: where
    # it cannot, Zenith has to manage.
    say(f"formats offered: {formats}")
    (config / "config.toml").write_text(CONFIG.format(buffer=BUFFER, codec="av1", clips=json.dumps(str(clips)), game=GAME), "utf-8")

    # A program of its own, with what it needs beside it.
    stand_in = root / "game"
    shutil.copytree(tools, stand_in)
    (stand_in / "ffplay.exe").rename(stand_in / "StandInGame.exe")

    log = open(root / "zenithd.log", "wb")
    daemon = subprocess.Popen([str(app / "zenithd.exe")], env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=log)
    game = None
    status = lambda: run(app / "zenithd.exe", "status", env=env)[1]
    try:
        until("the recorder answers", 60, lambda: "state: idle" in status())
        time.sleep(8)
        assert "state: idle" in (said := status()), f"it recorded with no game running: {said}"
        say("it waits while no game runs")

        game = subprocess.Popen([str(stand_in / "StandInGame.exe"), "-v", "error", "-fs", "-alwaysontop", "-an", "-f", "lavfi",
                                 "-i", f"color=c=red:s={screen[0]}x{screen[1]}:r=30,format=yuv444p,hue=h=60*t"], env=env, stdin=subprocess.DEVNULL)
        until("recording", 180, lambda: "state: capturing" in status())
        said = status()
        say(" / ".join(said.split("\n")))
        assert f"game: {GAME}" in said and "hotkey: Ctrl+Alt+F9" in said, said

        # The buffer fills and turns over, and the disk hears nothing of it.
        time.sleep(BUFFER + 15)
        before, disk = sizes(), on_disk(root)
        names = {name for name, _ in before}
        assert names == OURS, f"running: {names}"
        time.sleep(90)
        after, grown = sizes(), on_disk(root) - disk
        assert set(after) == set(before), f"something was started again: {before} then {after}"
        for (name, pid), (memory, handles) in after.items():
            was = before[name, pid]
            say(f"{name}: {was[0]:.0f} then {memory:.0f} MB, {was[1]} then {handles} handles")
            assert memory - was[0] < 40 and handles - was[1] < 60, f"{name} grows"
        say(f"{grown} bytes written in 90 s of recording")
        assert grown < 1_000_000, "the buffer is written to the disk"
        ring = data / "ring"
        assert not ring.exists() or not any(p.is_file() for p in ring.rglob("*")), "pieces of the buffer are on the disk"

        # The real key, twice: a second clip right after the first.
        for count in (1, 2):
            press(0x11, 0x12, 0x78)
            until(f"clip {count} by the clip key", 60, lambda: f"clips saved: {count}" in status())
            time.sleep(3)
        saved = sorted((clips / GAME).glob("*.mp4"))
        assert len(saved) == 2, f"in the library: {[str(p) for p in clips.rglob('*')]}"
        for clip in saved:
            check(clip, tools, screen)
        assert not ring.exists() or not any(p.is_file() for p in ring.rglob("*")), "the pieces of a clip were left on the disk"

        game.kill()
        game.wait(30)
        # It goes on for half a minute, for a clip of the last moment.
        until("it stops when the game is over", 90, lambda: "state: idle" in status())
        left = {name for name, _ in sizes()}
        assert left == {"zenithd.exe"}, f"still running: {left}"
        code, out, err = run(app / "zenithd.exe", "quit", env=env)
        assert code == 0, f"it did not quit: {out}{err}"
        daemon.wait(60)
    except BaseException:
        say("FAILED. What Zenith wrote:")
        print(status(), flush=True)
        for path in [root / "zenithd.log", *sorted((data / "logs").glob("*.log"))]:
            print(f"--- {path.name}\n" + "\n".join(path.read_text("utf-8", "replace").splitlines()[-120:]), flush=True)
        raise
    finally:
        for process in (game, daemon):
            if process and process.poll() is None:
                process.kill()
        log.close()
    say("passed")


if __name__ == "__main__":
    main(*sys.argv[1:])
