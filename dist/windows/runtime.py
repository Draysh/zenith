"""Install immutable upstream notices alongside the pinned Windows binaries."""

import hashlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import re
import shutil
import sys
import time
from urllib.request import urlopen


HERE = Path(__file__).resolve().parent
MANIFEST = HERE / "runtime-notices.sha256"
SOURCES = HERE.parent.parent / "docs" / "windows-runtime.md"


def read_notice(line):
    expected, url = line.split()
    if not re.fullmatch(r"https://raw\.githubusercontent\.com/[\w.-]+/[\w.-]+/[a-f0-9]{40}/[\w./-]+", url):
        raise ValueError(f"Unpinned notice URL: {url}")
    for attempt in range(3):
        try:
            with urlopen(url, timeout=30) as response:
                data = response.read(2_000_000)
            break
        except OSError:
            if attempt == 2:
                raise
            time.sleep(2**attempt)
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f"Upstream notice changed: {url}")
    return data


def install(stage):
    notices = stage / "notices"
    # Fail on changes to pinned media builds. Qt's DLLs may be patched
    # by windeployqt, so record the actual post-deployment hashes below.
    for entry in (HERE / "runtime-media.sha256").read_text().splitlines():
        expected, name = entry.split()
        with (stage / name).open("rb") as stream:
            actual = hashlib.file_digest(stream, "sha256").hexdigest()
        if actual != expected:
            raise ValueError(f"Update the runtime source references and hashes for {name}")

    lines = MANIFEST.read_text().splitlines()
    out = notices / "runtime"
    out.mkdir(exist_ok=True)
    shutil.copyfile(SOURCES, notices / "windows-runtime.md")
    shutil.copyfile(MANIFEST, out / MANIFEST.name)
    # Number each document by its manifest line. Preserve the upstream
    # bytes, including notices stored in Qt's attribution JSON files.
    with ThreadPoolExecutor(max_workers=6) as pool:
        for index, data in enumerate(pool.map(read_notice, lines), 1):
            (out / f"{index:03d}.txt").write_bytes(data)
    binaries = sorted(p for p in stage.rglob("*") if p.suffix.lower() in {".exe", ".dll"})
    with (notices / "windows-binaries.sha256").open("w", encoding="utf-8") as inventory:
        for path in binaries:
            with path.open("rb") as stream:
                digest = hashlib.file_digest(stream, "sha256").hexdigest()
            print(digest, path.relative_to(stage).as_posix(), sep="  ", file=inventory)
    print(f"Installed {len(lines)} verified notices and inventoried {len(binaries)} binaries.")


if __name__ == "__main__":
    install(Path(sys.argv[1]))
