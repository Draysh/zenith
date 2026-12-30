#!/bin/sh
# Exercise Qt input on the app's controls without loading mpv, the render
# adapter or a real settings profile. The passive paint layer stays off.
set -eu
cd "$(dirname "$0")/.."
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
for control in Slider Dropdown KeyButton Btn IconButton Toggle Icon FocusRing Tip Segmented MoonriseSelection MoonriseHeading Sheet; do
    cp "app/qml/$control.qml" "$scratch/"
done
cp app/qml/qmldir tests/qml/tst_interaction.qml "$scratch/"
cat >"$scratch/Theme.qml" <<'QML'
pragma Singleton
import QtQuick
QtObject {
    property bool moonrise: false
    readonly property bool liquid: moonrise
    readonly property bool still: true
    readonly property bool quiet: true
    readonly property color surface: "#222222"
    readonly property color bg: "black"
    readonly property color accentInk: "white"
    readonly property int quick: 0
    readonly property string editorial: "Serif"
    readonly property string titleFamily: "Sans"
    readonly property color accentWords: "white"
    readonly property int display: 20
    readonly property int radiusLarge: 10
    readonly property int radius: 4
    readonly property int body: 14
    readonly property int small: 12
    readonly property string family: "Sans"
    readonly property string monoFamily: "Monospace"
    readonly property color record: "red"
    readonly property color text: "white"
    readonly property color textDim: "silver"
    readonly property color textFaint: "gray"
    readonly property color action: "blue"
    readonly property color actionHover: "cyan"
    readonly property color actionInk: "black"
    readonly property color accent: "blue"
    readonly property color line: "gray"
    readonly property color hover: "gray"
    readonly property color raised: "gray"
}
QML
cat >"$scratch/FormaSkin.qml" <<'QML'
import QtQuick
Item {
    anchors.fill: parent
    property bool active
    property bool painted: false
    property string kind
    property var model
    property color dim
    property bool action
    property int over
    property int down
}
QML
export QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software
export XDG_CONFIG_HOME="$scratch/config" XDG_CACHE_HOME="$scratch/cache"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
if [ -z "${QMLTESTRUNNER:-}" ] && [ -x /usr/lib/qt6/bin/qmltestrunner ]; then
    QMLTESTRUNNER=/usr/lib/qt6/bin/qmltestrunner
fi
for scale in 1 1.25 2; do
    echo "Qt scale $scale"
    QT_SCALE_FACTOR=$scale "${QMLTESTRUNNER:-qmltestrunner}" -input "$scratch"
done
