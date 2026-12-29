"""Include the licence texts for the target-specific cargo tree in a release.

Run from the workspace root after writing notices/rust-dependencies.txt.
Cargo locates the actual packages, including when using vendored sources.
Keep the build host's paths out of the generated file.
"""

import argparse
import hashlib
import json
import re
import subprocess
from pathlib import Path


LOCAL = {"zenith", "zenith-core", "zenith-rec", "zenith-daemon", "forma-engine"}
LEGAL = re.compile(r"(?:^|[_-])(?:unlicense|licen[cs]e|copying|notice|copyright|authors|patents)(?:[._-]|$)", re.I)
HEADER = re.compile(
    r"^[ \t]*(?://[/!]*|#|[/*]+|<!--|!)[ \t]*"
    r"((?:SPDX-(?:FileCopyrightText|FileContributor|License-Identifier):"
    r"|copyright[ \t]+(?:(?:\(c\)|©)[ \t]*)?\d{4})[^\r\n]+)",
    re.I | re.M,
)

# These four registry crates omit the full texts. At their upstream commit,
# https://github.com/KDAB/cxx-qt/tree/61562797ba25558a7c7dba8017deca038f3ee9e4/LICENSES
# both texts are byte-identical to those in the locked clang-format package.
# Verify each one and carry the actual copyright headers with the MIT template.
CXX_QT = {"cxx-qt", "cxx-qt-gen", "cxx-qt-lib", "cxx-qt-macro"}
REVISION = "61562797ba25558a7c7dba8017deca038f3ee9e4"
LICENSES = {
    "MIT.txt": "b85dcd3e453d05982552c52b5fc9e0bdd6d23c6f8e844b984a88af32570b0cc0",
    "Apache-2.0.txt": "074e6e32c86a4c0ef8b3ed25b721ca23aca83df277cd88106ef7177c354615ff",
}


def cargo_packages(target):
    if not target:
        version = subprocess.check_output(["rustc", "-vV"], encoding="utf-8")
        target = next(line.split()[1] for line in version.splitlines() if line.startswith("host:"))
    command = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target]
    packages = {}
    for package in json.loads(subprocess.check_output(command))["packages"]:
        key = (package["name"], package["version"])
        if key in packages:
            raise ValueError(f"Ambiguous source for {key}")
        packages[key] = package
    return packages


def collect(package, packages):
    name = package["name"]
    root = Path(package["manifest_path"]).parent
    if not package["source"]:
        if name not in LOCAL:
            raise ValueError(f"Review licence files for new local dependency {name}")
        return "See Forma-MIT.txt and Forma-third-party.txt." if name == "forma-engine" else "See LICENSE."

    documents, attribution = {}, set()
    for path in sorted(root.rglob("*")):
        if path.is_symlink() or not path.is_file():
            continue
        rel = path.relative_to(root)
        if LEGAL.search(path.name) or "LICENSES" in rel.parts:
            documents[rel.as_posix()] = path.read_text(encoding="utf-8")
        if path.suffix in {".rs", ".h", ".hpp", ".cpp", ".cc", ".c", ".md", ".toml"}:
            attribution.update(HEADER.findall(path.read_text(encoding="utf-8", errors="ignore")))

    if name in CXX_QT:
        revision = json.loads((root / ".cargo_vcs_info.json").read_bytes())["git"]["sha1"]
        if revision != REVISION:
            raise ValueError(f"Review upstream CXX-Qt licence texts at {revision}")
        clang = packages["clang-format", "0.3.0"]
        for filename, digest in LICENSES.items():
            data = (Path(clang["manifest_path"]).parent / "LICENSES" / filename).read_bytes()
            if hashlib.sha256(data).hexdigest() != digest:
                raise ValueError(f"Changed upstream text for {filename}")
            documents[f"Upstream LICENSES/{filename} at {revision}"] = data.decode("utf-8")

    if not any(text.strip() and not label.endswith(".spdx") and re.search("licen[cs]e|copying", label, re.I)
               for label, text in documents.items()):
        raise ValueError(f"No licence documents found for {name}")
    if name in CXX_QT or name == "clang-format":
        if not any(line.startswith("SPDX-FileCopyrightText:") for line in attribution):
            raise ValueError(f"No copyright attribution for {name}")
    if attribution:
        documents["Source headers"] = "\n".join(sorted(attribution))
    return "\n\n".join(f"--- {label} ---\n{text}" for label, text in documents.items())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--target", help="Cargo target triple for cross builds")
    args = parser.parse_args()
    packages = cargo_packages(args.target)
    inventory = args.directory / "rust-dependencies.txt"
    sections = []
    for line in inventory.read_text(encoding="utf-8-sig").splitlines():
        if not line.strip():
            continue
        name, version, expression = line.split(maxsplit=2)
        package = packages[name, version.removeprefix("v")]
        if expression.removeprefix("(proc-macro) ") != package["license"]:
            raise ValueError(f"Check Cargo licence metadata for {name} {version}")
        sections.append(f"=== {name} {version} | {package['license']} ===\n\n{collect(package, packages)}")
    if not sections:
        raise ValueError("Empty Rust dependency inventory")
    (args.directory / "rust-notices.txt").write_bytes(("\n\n".join(sections) + "\n").encode("utf-8"))
    print(f"Collected Rust notices for {len(sections)} packages")


if __name__ == "__main__":
    main()
