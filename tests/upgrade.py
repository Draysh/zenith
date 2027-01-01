"""An update from the version people have keeps their clips, edits and settings.

    upgrade.py seed  <old zenithd> <folder>    two clips, one of them edited
    upgrade.py check <new zenithd> <folder> [old zenithd]

`check` runs the new recorder on what the old one left, compares, and has it
save another clip. Given the old program too, it then goes back to it. The
recorder records a test picture, and everything stays in <folder>. On Linux
the recorder is the tests' stand-in, and FAKE_GSR_SAMPLE a video for it.
"""
import hashlib, json, os, pathlib, sqlite3, subprocess, sys, time, tomllib

WINDOWS = os.name == "nt"
HERE = pathlib.Path(__file__).resolve().parent
CONFIG = """[capture]
buffer_secs = 45
fps = 30
codec = "hevc"
quality = "ultra"
activation = "always"
hotkey = "Ctrl+Shift+F7"

[audio]
game = true
chat = false
microphone = false

[library]
dir = {clips}

[[games.added]]
name = "Kept Game"
program = "keptgame"
"""


def places(root):
    if WINDOWS:
        return root / "config/Zenith", root / "data/Zenith"
    return root / "config/zenith-clips", root / "data/zenith-clips"


def environment(root):
    env = dict(os.environ, ZENITH_NO_TRAY="1", ZENITH_NO_HOTKEY="1")
    if WINDOWS:
        env.update(APPDATA=str(root / "config"), LOCALAPPDATA=str(root / "data"), USERPROFILE=str(root),
                   ZENITH_REC_TEST_SOURCE="1", ZENITH_REC_TEST_TONE="1")
    else:
        env.update(HOME=str(root), XDG_CONFIG_HOME=str(root / "config"), XDG_DATA_HOME=str(root / "data"),
                   XDG_CACHE_HOME=str(root / "cache"), XDG_RUNTIME_DIR=str(root / "run"), ZENITH_DISPLAYS=str(root / "none"),
                   ZENITH_SOCKET=str(root / "run/test.sock"), ZENITH_RECORDER=str(HERE / "fake-rec"), ZENITH_RECORDER_CONTROL="stdin")
    return env


class Daemon:
    """The background recorder, for as long as the `with` lasts."""

    def __init__(self, program, root):
        self.program, self.env = str(pathlib.Path(program).resolve()), environment(root)
        self.log = open(root / "zenithd.log", "ab")

    def ask(self, *words, seconds=100):
        done = subprocess.run([self.program, *words], env=self.env, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=seconds)
        return done.returncode, done.stdout + done.stderr

    def __enter__(self):
        self.process = subprocess.Popen([self.program], env=self.env, stdin=subprocess.DEVNULL, stdout=self.log, stderr=self.log)
        until = time.monotonic() + 60
        while "state: capturing" not in (said := self.ask("status")[1]):
            assert self.process.poll() is None, f"the recorder ended: {said}"
            assert time.monotonic() < until, f"never ready to save: {said}"
            time.sleep(0.5)
        time.sleep(4)
        return self

    def save(self):
        code, said = self.ask("save")
        assert code == 0, f"no clip was saved: {said}"

    def __exit__(self, *_):
        code, said = self.ask("quit")
        try:
            self.process.wait(60)
        except subprocess.TimeoutExpired:
            self.process.kill()
            raise
        finally:
            self.log.close()
        assert code == 0, f"it did not quit when asked: {said}"


def rows(root):
    db = sqlite3.connect(places(root)[1] / "library.db")
    db.row_factory = sqlite3.Row
    try:
        assert db.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
        return {row["path"]: {key: value.hex() if isinstance(value, bytes) else value for key, value in dict(row).items()} for row in db.execute("SELECT * FROM clips ORDER BY id")}
    finally:
        db.close()


def digest(path):
    return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()


def settings(root):
    return tomllib.loads((places(root)[0] / "config.toml").read_text("utf-8"))


def within(kept, now, where="settings"):
    """Everything there was is still there; what is new may have joined it."""
    if isinstance(kept, dict):
        for key, value in kept.items():
            assert key in now, f"{where}.{key} is gone"
            within(value, now[key], f"{where}.{key}")
    else:
        assert kept == now, f"{where} was {kept!r} and is {now!r}"


def seed(old, root):
    config, data = places(root)
    for folder in (config, data, root / "run", root / "clips"):
        folder.mkdir(parents=True)
    if not WINDOWS:
        (root / "run").chmod(0o700)
    (config / "config.toml").write_text(CONFIG.format(clips=json.dumps(str(root / "clips"))), "utf-8")
    (data / "welcomed").touch()
    with Daemon(old, root) as daemon:
        daemon.save()
        time.sleep(3)
        daemon.save()
    clips = rows(root)
    assert len(clips) == 2, clips
    # What a person does to a clip in the app, written as the app writes it.
    first = next(iter(clips.values()))
    edit = {"duration": first["seconds"], "segments": [{"start": 0.5, "end": 1.5}],
            "gains": [{"volume": 0.5, "muted": False}], "audio_offset_ms": 40}
    db = sqlite3.connect(data / "library.db")
    db.execute("UPDATE clips SET favorite=1, title='Kept title', edit=? WHERE id=?", (json.dumps(edit), first["id"]))
    db.commit()
    db.close()
    clips = rows(root)
    left = {"clips": clips, "files": {path: digest(path) for path in clips}, "settings": settings(root)}
    (root / "left.json").write_text(json.dumps(left), "utf-8")
    print("upgrade: the old version left 2 clips, one of them edited")


def unchanged(left, root, by):
    now = rows(root)
    for path, clip in left["clips"].items():
        assert path in now, f"{by} lost {path}"
        within(clip, now[path], "clip")
        assert digest(path) == left["files"][path], f"{by} changed {path}"
    within(left["settings"], settings(root))
    return len(now)


def check(new, root, old=None):
    left = json.loads((root / "left.json").read_text("utf-8"))
    for by, program, clips in [("the update", new, 3)] + ([("going back", old, 4)] if old else []):
        with Daemon(program, root) as daemon:
            daemon.save()
        found = unchanged(left, root, by)
        assert found == clips, f"after {by} there are {found} clips, not {clips}"
        print(f"upgrade: {by} kept clips, edits and settings, and saved another clip")


if __name__ == "__main__":
    what, program, folder, *rest = sys.argv[1:]
    folder = pathlib.Path(folder).resolve()
    seed(program, folder) if what == "seed" else check(program, folder, *rest)
