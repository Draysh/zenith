#!/usr/bin/env python3
"""Fast source contracts for Zenith's Moonrise adapter. Run from any directory.

This checks the shared profile boundary before compilation. Native paint,
custom colors, interaction, and fallback focus are exercised separately by
the Rust renderer tests, tests/ui.sh <binary> --moonrise and tests/clip-fields.sh.
"""
import json
from pathlib import Path
import re
import sys


def luminance(color):
    if not re.fullmatch(r"#[a-fA-F0-9]{6}", color):
        raise ValueError(f"expected opaque sRGB, got {color!r}")
    channels = [v / 255 for v in bytes.fromhex(color[1:])]
    linear = [v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4 for v in channels]
    return sum(v * w for v, w in zip(linear, (.2126, .7152, .0722)))


def check_tokens(source):
    # Check the shipped catalog, including the two high contrast modes.
    encoded = source.split("catalog:", 1)[1].split("(", 1)[1].lstrip()
    catalog, _ = json.JSONDecoder().raw_decode(encoded)
    profile = catalog["profiles"]["couture"]
    if profile["material"] != "solid" or profile["motion"]["reducedDurationMs"] != 0:
        yield "MoonriseTokens.qml: Couture must be solid with zero reduced duration"
    required = {"surfaceInk", "wellInk", "backgroundInk", "boundary", "focus"}
    if not required.issubset(profile["pairs"]):
        yield "MoonriseTokens.qml: required contrast pairs are missing"
    for mode in ("dark", "light", "darkHighContrast", "lightHighContrast"):
        colors = profile["themes"][mode]
        for ink, (surface, purpose) in profile["pairs"].items():
            minimum = max({"text": 4.5, "control": 3}[purpose], profile["contrast"][purpose])
            low, high = sorted(luminance(colors[c]) for c in (ink, surface))
            ratio = (high + .05) / (low + .05)
            if ratio < minimum:
                yield f"MoonriseTokens.qml: {mode} {ink} on {surface} {ratio:.2f}:1 < {minimum}:1"


def code(source):
    # Ignore comments and wrapping. Preserve quoted URLs and string literals.
    return re.sub(r'"(?:[^"\\]|\\.)*"|//[^\n]*|/\*.*?\*/|\s+',
                  lambda m: m[0] if m[0].startswith('"') else '', source, flags=re.S)


def check(qml, renderer):
    try:
        yield from check_tokens(qml["MoonriseTokens.qml"])
    except (ValueError, KeyError, IndexError, TypeError) as err:
        yield f"MoonriseTokens.qml: invalid palette or catalog ({err})"

    files = {name: code(source) for name, source in qml.items()}
    for name, source in files.items():
        if name != "Theme.qml" and '"--forma-still"' in source:
            yield f"{name}: use Theme.quiet to include the saved motion preference"
        # Picker gradients encode the color space. Only the legacy editor
        # can use a gradient as a background.
        if name != "FormaColorPicker.qml" and "Gradient{" in source:
            if name != "EditorPage.qml" or source.count("Gradient{") != 1 or not re.search(
                    r"gradient:[^{};]*Theme\.moonrise[^{};]*\?null:editorBackdrop", source):
                yield f"{name}: review the gradient, Moonrise control surfaces must be matte"
        if "FormaTrack{" in source and name not in ("FormaSkin.qml", "Timeline.qml"):
            # This one instance has no state. It only measures timeline geometry.
            if "FormaTrack{" in source.replace("FormaTrack{id:geometry;visible:false}", ""):
                yield f"{name}: use FormaSkin for painted controls"

    for name in ("Timeline.qml", "FormaSkin.qml"):
        for key in ("reduced:Theme.quiet", "moonrise:Theme.moonrise",
                    "reduceTransparency:Theme.reduceTransparency"):
            if key not in files.get(name, ""):
                yield f"{name}: missing renderer binding {key}"

    contracts = {
        "Theme.qml": ("quiet:reduceMotion||", "reduceTransparency:moonrise||"),
        "SelectionBar.qml": ("color:Theme.moonrise?Theme.raised:",
                             "color:Theme.moonrise?Theme.tokens.wellInk:"),
        "ToolPanel.qml": ("MoonriseSelection{", "Accessible.role:Accessible.PageTab"),
        "KeyPicker.qml": ('color:paint.painted?"transparent":',
                          'border.width:paint.painted?0:listening?2:1'),
        "FormaHeader.qml": ("ClipNameLabel{",),
        "Field.qml": ("ClipNameLabel{",),
        "BodyText.qml": ("font.family:Theme.family", "font.pixelSize:Theme.body", "wrapMode:Text.Wrap"),
        "SettingsPage.qml": ("BodyText{", "Theme.warningSurface", "Theme.warningInk"),
        "ClipDetails.qml": ("BodyText{",),
        "SettingsDraft.qml": ("BodyText{",),
        "EditorPage.qml": ("BodyText{",),
    }
    for name, bindings in contracts.items():
        for key in bindings:
            if key not in files.get(name, ""):
                yield f"{name}: missing shared design binding {key}"

    rust = code(renderer).split("#[cfg(test)]", 1)[0]
    profile = rust.find("apply_profile(&mutui.theme,")
    if profile < 0 or profile > rust.find("ui.gain_row("):
        yield "forma_track.rs: apply the shared profile before gain, feedback and inspector dispatch"
    if "reduce_transparency=moonrise||opaque" not in rust:
        yield "forma_track.rs: Moonrise must force opaque rendering even with a legacy payload"
    star = rust.find('"favorite"ifmoonrise=>moonrise_favorite(')
    legacy = rust.find('"favorite"=>ui.clip_favorite(')
    if star < 0 or 0 <= legacy < star or rust.count("moonrise_favorite(ui,") < 2:
        yield "forma_track.rs: route Moonrise favourites through the shared accent treatment"


def main():
    app = Path(__file__).resolve().parents[1] / "app"
    qml = {p.name: p.read_text(encoding="utf-8") for p in (app / "qml").glob("*.qml")}
    problems = list(check(qml, (app / "src/forma_track.rs").read_text(encoding="utf-8")))
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    print(f"Moonrise design contracts passed ({len(qml)} QML files, 4 palettes, Rust adapter)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
