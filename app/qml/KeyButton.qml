import QtQuick

// Space, Return and keypad Enter each press a button once. Keep the face
// down through synthetic releases while a key repeats.
Rectangle {
    property int heldKey: 0
    readonly property bool keyDown: heldKey !== 0
    signal keyActivated()

    activeFocusOnTab: true
    function pressKey(event) {
        if (event.key !== Qt.Key_Space && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter) return
        event.accepted = true
        if (event.isAutoRepeat || heldKey === event.key) return
        heldKey = event.key
        keyActivated()
    }
    function releaseKey(event) {
        if (heldKey !== event.key) return
        event.accepted = true
        if (!event.isAutoRepeat) heldKey = 0
    }
    Keys.onPressed: event => pressKey(event)
    Keys.onReleased: event => releaseKey(event)
    onActiveFocusChanged: if (!activeFocus) heldKey = 0
    onVisibleChanged: if (!visible) heldKey = 0
    onEnabledChanged: if (!enabled) heldKey = 0
}
