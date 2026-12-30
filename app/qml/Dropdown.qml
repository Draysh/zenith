import QtQuick

// One thing chosen from a few, on one line: pressed, the others open under
// it. The list is drawn over the whole window and not inside its parent,
// as a Tip is, so no box the line sits in cuts it off.
Rectangle {
    id: drop
    // [{ key, label, note, side, bad }]: `note` goes under the label in
    // the list, `side` at the right (a size, say); `bad` writes the note
    // as something wrong.
    required property string fieldLabel
    property bool forma: false
    property int overRow: -1
    property int pressedRow: -1
    property var options: []
    property string value: ""
    property bool open: false
    // How wide the list that opens is; it opens from the line's left edge.
    property real listWidth: width
    signal chosen(string key)
    readonly property int at: Math.max(0, options.findIndex(o => o.key === value))
    readonly property var current: options[at] || { key: "", label: "", side: "" }

    function show() {
        const root = drop.Window.contentItem
        if (!root || !visible || !enabled || !options.length) { return }
        if (forma) drop.forceActiveFocus()
        sheet.parent = root
        const under = drop.mapToItem(root, 0, drop.height + 4)
        list.x = Math.max(6, Math.min(root.width - list.width - 6, Math.round(under.x)))
        // Over the line where there is no room under it.
        list.y = Math.max(6, Math.round(under.y + list.height <= root.height - 6 ?
            under.y : under.y - drop.height - 8 - list.height))
        open = true
    }
    function pick(key) {
        open = false
        if (key !== value) { drop.chosen(key) }
    }

    implicitWidth: 240
    implicitHeight: 40
    radius: Theme.radius
    color: paint.painted ? "transparent" : area.containsMouse || open ? Theme.raised : Theme.surface
    border.color: paint.painted ? "transparent" : open ? Theme.action : Theme.line
    opacity: enabled ? 1 : 0.5
    Behavior on color { ColorAnimation { duration: Theme.quick } }
    onOpenChanged: if (!open) { overRow = -1; pressedRow = -1 }
    onEnabledChanged: if (!enabled) { open = false }

    // Reachable with Tab; Space or Enter opens it, the arrows go through
    // the choices, Escape closes it.
    activeFocusOnTab: true
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            if (!event.isAutoRepeat) { open ? open = false : show() }
        }
        else if (event.key === Qt.Key_Down && at < options.length - 1) { drop.chosen(options[at + 1].key) }
        else if (event.key === Qt.Key_Up && at > 0) { drop.chosen(options[at - 1].key) }
        else if (forma && (event.key === Qt.Key_Down || event.key === Qt.Key_Up)) { event.accepted = true; return }
        else if (event.key === Qt.Key_Escape && open) { open = false }
        else { return }
        event.accepted = true
    }
    Accessible.role: Accessible.ComboBox
    Accessible.name: [fieldLabel, current.label].filter(Boolean).join(", ")
    Accessible.description: forma ? [current.side, current.note].filter(Boolean).join(", ") : ""
    onActiveFocusChanged: if (forma && !activeFocus) { open = false }
    onVisibleChanged: if (forma && !visible) { open = false }
    Accessible.onPressAction: open ? open = false : show()
    Accessible.onIncreaseAction: if (enabled && at + 1 < options.length) drop.pick(options[at + 1].key)
    Accessible.onDecreaseAction: if (enabled && at > 0) drop.pick(options[at - 1].key)

    FormaSkin {
        id: paint
        active: drop.forma
        kind: "preset"
        model: ({ label: drop.current.label, side: drop.current.side || "", open: drop.open, bad: !!drop.current.bad })
        over: area.containsMouse ? 1 : 0
        down: area.pressed ? 1 : 0
    }
    Text {
        visible: !paint.painted
        anchors.left: parent.left
        anchors.leftMargin: 10
        anchors.right: side.left
        anchors.rightMargin: 8
        anchors.verticalCenter: parent.verticalCenter
        text: drop.current.label
        elide: Text.ElideRight
        color: Theme.text
        font.family: Theme.family
        font.pixelSize: drop.height < 36 ? 13 : Theme.body
        font.weight: Font.DemiBold
    }
    Text {
        id: side
        visible: !paint.painted
        anchors.right: arrow.left
        anchors.rightMargin: 4
        anchors.verticalCenter: parent.verticalCenter
        text: drop.current.side || ""
        color: Theme.textDim
        font.family: Theme.monoFamily
        font.pixelSize: Theme.small
    }
    Icon {
        id: arrow
        visible: !paint.painted
        anchors.right: parent.right
        anchors.rightMargin: 6
        anchors.verticalCenter: parent.verticalCenter
        name: "chevron"
        size: 16
        rotation: drop.open ? 180 : 0
        color: Theme.textDim
        Behavior on rotation { NumberAnimation { duration: Theme.quick } }
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: { if (drop.forma) { drop.forceActiveFocus() }; drop.open ? drop.open = false : drop.show() }
    }
    FocusRing {}

    Item {
        id: sheet
        anchors.fill: parent
        z: 900
        visible: drop.open
        // The window was sized under it: the list is no longer under its line.
        onWidthChanged: drop.open = false
        onHeightChanged: drop.open = false
        // A press anywhere else closes it, and goes no further.
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onPressed: drop.open = false; onWheel: wheel => wheel.accepted = true }
        Rectangle {
            id: list
            width: drop.listWidth
            height: lines.implicitHeight + (drop.forma ? 12 : 2)
            radius: drop.forma ? 14 : Theme.radius
            color: drop.forma ? "transparent" : Theme.surface
            border.color: Theme.line
            clip: true
            FormaSkin {
                id: popup
                active: drop.forma && drop.open
                kind: "list"
                model: ({rows: drop.options, index: drop.at})
                over: drop.overRow + 1
                down: drop.pressedRow + 1
            }
            Column {
                id: lines
                opacity: popup.painted ? 0 : 1
                x: drop.forma ? 6 : 1
                y: x
                width: parent.width - 2 * x
                Repeater {
                    model: drop.options
                    Rectangle {
                        id: line
                        required property var modelData
                        required property int index
                        readonly property bool on: drop.value === modelData.key
                        Accessible.role: Accessible.ListItem
                        Accessible.name: [modelData.label, modelData.side, modelData.note].filter(Boolean).join(", ")
                        Accessible.selected: on
                        Accessible.onPressAction: drop.pick(modelData.key)
                        width: lines.width
                        height: drop.forma ? 50 : 48
                        color: pick.containsMouse ? Theme.hover : on ? Theme.raised : "transparent"
                        Rectangle { visible: line.index > 0; width: parent.width; height: 1; color: Theme.line; opacity: 0.6 }
                        Rectangle { visible: line.on; width: 3; height: parent.height; color: Theme.accent }
                        Column {
                            anchors.left: parent.left
                            anchors.leftMargin: 14
                            anchors.right: lineSide.left
                            anchors.rightMargin: 8
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2
                            Text {
                                text: line.modelData.label
                                color: Theme.text
                                font.family: Theme.family
                                font.pixelSize: Theme.body
                                font.weight: Font.DemiBold
                            }
                            Text {
                                visible: text !== ""
                                width: parent.width
                                text: line.modelData.note || ""
                                elide: Text.ElideRight
                                color: line.modelData.bad ? Theme.record : Theme.textFaint
                                font.family: Theme.family
                                font.pixelSize: Theme.small
                            }
                        }
                        Text {
                            id: lineSide
                            anchors.right: parent.right
                            anchors.rightMargin: 14
                            anchors.verticalCenter: parent.verticalCenter
                            text: line.modelData.side || ""
                            color: line.on ? Theme.text : Theme.textFaint
                            font.family: Theme.monoFamily
                            font.pixelSize: Theme.small
                        }
                        MouseArea {
                            id: pick
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onContainsMouseChanged: {
                                if (containsMouse) { drop.overRow = line.index }
                                else if (drop.overRow === line.index) { drop.overRow = -1 }
                            }
                            onPressedChanged: drop.pressedRow = pressed ? line.index : -1
                            onClicked: drop.pick(line.modelData.key)
                        }
                    }
                }
            }
        }
    }
}
