// SPDX-License-Identifier: MIT
pragma ComponentBehavior: Bound
import QtQuick

// A background for an existing interactive host. Bind both label and icon
// to labelColor without a second animation. The host retains input and focus.
Rectangle {
    id: face
    required property bool selected
    property bool reducedMotion: false
    property bool hovered: false
    property color ink: "#fffaf3"
    property color paper: "#050506"
    property color accent: "#ff1744"

    // Exchange both colors on the same frame. Only the reflected light lingers.
    readonly property color labelColor: selected ? paper : ink
    radius: Math.min(9, height / 2)
    color: selected ? Qt.tint(ink, Qt.rgba(accent.r, accent.g, accent.b, settle.light))
                    : hovered ? Qt.rgba(ink.r, ink.g, ink.b, 0.09) : "transparent"

    NumberAnimation {
        id: settle
        property real light: 0
        property bool ready: false
        target: settle
        property: "light"
        from: 0.18
        to: 0
        duration: 210
        easing.type: Easing.OutCubic
    }
    Component.onCompleted: settle.ready = true
    onSelectedChanged: {
        settle.stop()
        settle.light = 0
        if (selected && settle.ready && visible && !reducedMotion)
            settle.start()
    }
    onReducedMotionChanged: if (reducedMotion) {
        settle.stop()
        settle.light = 0
    }
}
