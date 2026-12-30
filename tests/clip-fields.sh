#!/bin/sh
# Exercise real QML fields with the optional native renderer unavailable.
set -eu
cd "$(dirname "$0")/.."
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cp app/qml/qmldir app/qml/ClipNameLabel.qml app/qml/KeyPicker.qml app/qml/Field.qml app/qml/FocusRing.qml app/qml/Icon.qml tests/qml/tst_clip_fields.qml "$scratch/"
mkdir -p "$scratch/Zenith"
echo "module Zenith" >"$scratch/Zenith/qmldir"
echo "singleton Settings 1.0 Settings.qml" >>"$scratch/Zenith/qmldir"
cat >"$scratch/Zenith/Settings.qml" <<'QML'
pragma Singleton
import QtQuick
QtObject { function hotkeyProblem(combination) { return "" } }
QML
cat >"$scratch/Theme.qml" <<'QML'
pragma Singleton
import QtQuick
QtObject {
    property bool moonrise: true
    readonly property bool liquid: moonrise
    readonly property string family: "Sans"
    readonly property string monoFamily: "Monospace"
    readonly property int body: 18
    readonly property int quick: 0
    readonly property int radius: 5
    readonly property color text: "white"
    readonly property color textDim: "silver"
    readonly property color textFaint: "gray"
    readonly property color surface: "#181818"
    readonly property color raised: "#282828"
    readonly property color line: "#555555"
    readonly property color action: "#ff1744"
    readonly property color actionInk: "black"
    readonly property color accent: action
}
QML
cat >"$scratch/FormaSkin.qml" <<'QML'
import QtQuick
Item {
    property bool active
    property bool painted: false
    property color dim
    property string kind
    property var model
    property bool action
    property int over
}
QML
export QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software
export XDG_CONFIG_HOME="$scratch/config" XDG_CACHE_HOME="$scratch/cache"
if [ -z "${QMLTESTRUNNER:-}" ] && [ -x /usr/lib/qt6/bin/qmltestrunner ]; then
    QMLTESTRUNNER=/usr/lib/qt6/bin/qmltestrunner
fi
QT_SCALE_FACTOR=1.25 "${QMLTESTRUNNER:-qmltestrunner}" -import "$scratch" -input "$scratch"
