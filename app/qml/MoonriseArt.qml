import QtQuick

// The Moonrise cover's satin, moon, veil or scrim in the window's colours, drawn
// once and kept as an image (cpp/landscape.h). Its size follows the window
// in steps, so a window being sized stretches the picture it has and only
// now and then asks for another.
Image {
    required property string kind
    property color tint: Theme.accent
    property color ground: Theme.bg
    // Fine art is drawn at the screen's own pixels, the two shades at a part of them.
    property real detail: kind === "veil" || kind === "scrim" ? 0.5 : Screen.devicePixelRatio
    readonly property int stride: 160
    function hex(c) { return c.toString().slice(-6) }

    source: visible && width > 0 && height > 0 ? "image://moonrise/" + kind + "/" + hex(tint) + "/" + hex(ground) : ""
    sourceSize: Qt.size(Math.ceil(width * detail / stride) * stride, Math.ceil(height * detail / stride) * stride)
    fillMode: Image.Stretch
    asynchronous: true
    // The picture of before stays until the new one is drawn.
    retainWhileLoading: true
    Accessible.ignored: true
}
