import QtQuick
import Zenith

// The order the clips are in: a button that opens the short list of
// orders under itself.
IconButton {
    id: button
    // [{ name, label }]
    property var options: []
    property string value: ""
    signal chosen(string name)

    readonly property var now: options.find(o => o.name === value) || { label: "" }
    property bool open: false

    shell: Theme.editorOptIn
    icon: "sort"
    // Lit when the clips are not in the order they usually are.
    active: options.length > 0 && value !== options[0].name
    tip: open ? "" : "Sorted: " + now.label.toLowerCase()
    // The list is drawn over everything else in the window, at the
    // button's right edge.
    property point corner: Qt.point(0, 0)
    onClicked: { corner = mapToItem(null, width, height); open = !open }
    onVisibleChanged: if (Theme.editorOptIn && !visible) open = false
    Connections {
        target: button.Window.window
        enabled: Theme.editorOptIn && button.open
        function onWidthChanged() { button.dismiss(true) }
        function onHeightChanged() { button.dismiss(true) }
    }
    onOpenChanged: {
        if (!Theme.editorOptIn || !open) return
        if (activeFocus) list.focusChoice(options.indexOf(now))
        else list.forceActiveFocus()
    }
    function dismiss(byKeys) {
        open = false
        if (Theme.editorOptIn && byKeys) forceActiveFocus(Qt.TabFocusReason)
    }
    Keys.onEscapePressed: event => { if (open) { open = false } else { event.accepted = false } }

    // A click anywhere else closes the list.
    MouseArea {
        parent: button.Window.contentItem
        anchors.fill: parent
        visible: button.open
        z: 900
        onClicked: button.open = false
        onWheel: wheel => { button.open = false; wheel.accepted = false }
    }
    Rectangle {
        parent: button.Window.contentItem
        visible: button.open
        z: 901
        x: button.corner.x - width
        y: button.corner.y + 6
        width: 190
        height: list.implicitHeight + 12
        radius: Theme.radius
        color: Theme.raised
        border.color: Theme.line
        Choices {
            id: list
            x: 6
            y: 6
            width: parent.width - 12
            options: button.options
            value: button.value
            function focusChoice(index) {
                const choices = children.filter(child => child.activeFocusOnTab)
                if (choices.length) choices[(index + choices.length) % choices.length].forceActiveFocus(Qt.TabFocusReason)
            }
            Keys.onPressed: event => {
                if (!Theme.editorOptIn) return
                const choices = children.filter(child => child.activeFocusOnTab)
                const focused = choices.findIndex(child => child.activeFocus)
                const index = focused >= 0 ? focused : button.options.indexOf(button.now)
                if (event.key === Qt.Key_Escape) button.dismiss(true)
                else if (event.key === Qt.Key_Up || event.key === Qt.Key_Backtab) focusChoice(index - 1)
                else if (event.key === Qt.Key_Down || event.key === Qt.Key_Tab) focusChoice(index + 1)
                else if (event.key === Qt.Key_Home) focusChoice(0)
                else if (event.key === Qt.Key_End) focusChoice(choices.length - 1)
                else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                    if (!event.isAutoRepeat) chosen(button.options[index].name)
                }
                else return
                event.accepted = true
            }
            onChosen: name => { button.dismiss(!list.activeFocus); button.chosen(name) }
        }
    }
}
