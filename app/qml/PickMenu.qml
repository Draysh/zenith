import QtQuick
import Zenith

// What a list is narrowed down to, as one button that says it: pressed, the
// choices open under it. It takes the same room for three games as for
// thirty; a long list scrolls and has a field to find one by typing.
PlainButton {
    id: menu
    // [{ key, label, count, cover, icon }], and { heading } between them.
    property var options: []
    // The keys that are chosen now.
    property var chosenKeys: []
    property string what: "Choices"
    property string find: "Find"
    property real listWidth: 300
    // The list opens from the button's right edge and not its left.
    property bool fromRight: false
    signal chosen(string key)

    property bool open: false
    property int cursor: -1
    readonly property bool searchable: options.filter(o => !o.heading).length > 9
    readonly property var shown: {
        const words = typed.text.trim().toLowerCase()
        return words === "" ? options : options.filter(o => !o.heading && o.label.toLowerCase().includes(words))
    }
    trailing: "chevron"
    onClicked: open ? close() : show()
    Accessible.role: Accessible.ComboBox
    Accessible.name: what + ", " + text
    onVisibleChanged: if (!visible) { open = false }
    onEnabledChanged: if (!enabled) { open = false }

    // Under its button, also when the page moves with the list open.
    function place() {
        const root = menu.Window.contentItem
        if (!root) { return }
        const under = menu.mapToItem(root, fromRight ? menu.width - panel.width : 0, menu.height + 6)
        panel.x = Math.max(8, Math.min(root.width - panel.width - 8, Math.round(under.x)))
        // With little room under the button, the list goes up over it.
        const room = Math.min(320, root.height - 76)
        panel.y = Math.round(Math.min(under.y, root.height - 16 - room))
        panel.most = root.height - panel.y - 16
    }
    function show() {
        const root = menu.Window.contentItem
        if (!root) { return }
        typed.text = ""
        sheet.parent = root
        place()
        open = true
        cursor = Math.max(0, shown.findIndex(o => !o.heading && chosenKeys.includes(o.key)))
        list.positionViewAtIndex(cursor, ListView.Contain)
        if (searchable) { typed.forceActiveFocus() } else { list.forceActiveFocus() }
    }
    function close() {
        if (!open) { return }
        open = false
        menu.forceActiveFocus(Qt.MouseFocusReason)
    }
    function pick(index) {
        const option = shown[index]
        if (!option || option.heading) { return }
        close()
        chosen(option.key)
    }
    function step(by) {
        let next = cursor + by
        while (shown[next]?.heading) { next += by }
        if (next < 0 || next >= shown.length) { return }
        cursor = next
        list.positionViewAtIndex(next, ListView.Contain)
    }
    function key(event) {
        if (event.key === Qt.Key_Escape) { close() }
        else if (event.key === Qt.Key_Down) { step(1) }
        else if (event.key === Qt.Key_Up) { step(-1) }
        else if (event.key === Qt.Key_PageDown) { for (let i = 0; i < 8; ++i) { step(1) } }
        else if (event.key === Qt.Key_PageUp) { for (let i = 0; i < 8; ++i) { step(-1) } }
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || (event.key === Qt.Key_Space && !typed.activeFocus)) { if (!event.isAutoRepeat) { pick(cursor) } }
        else if (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab) { close() }
        else { return }
        event.accepted = true
    }

    Item {
        id: sheet
        anchors.fill: parent
        z: 901
        visible: menu.open
        // The window was sized under it: the list is no longer under its button.
        onWidthChanged: menu.open = false
        onHeightChanged: menu.open = false
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onPressed: menu.close(); onWheel: wheel => wheel.accepted = true }
        Rectangle {
            id: panel
            property real most: 400
            width: menu.listWidth
            height: Math.min(most, 520, list.contentHeight + list.y + 8)
            radius: Theme.radiusLarge
            color: Theme.raised
            border.color: Theme.line
            MouseArea { anchors.fill: parent }
            Item {
                id: finder
                visible: menu.searchable
                x: 8; y: 8
                width: parent.width - 16
                height: 40
                Icon { x: 10; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 18; color: Theme.textFaint }
                TextInput {
                    id: typed
                    anchors.fill: parent
                    anchors.leftMargin: 38
                    anchors.rightMargin: 10
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.text
                    selectionColor: Theme.action
                    selectedTextColor: Theme.actionInk
                    font.family: Theme.family
                    font.pixelSize: 16
                    clip: true
                    Accessible.name: menu.find
                    onTextChanged: { menu.cursor = menu.shown.length ? 0 : -1 }
                    Keys.onPressed: event => menu.key(event)
                    Text { visible: typed.text === ""; anchors.verticalCenter: parent.verticalCenter; text: menu.find; color: Theme.textFaint; font: typed.font }
                }
            }
            Text {
                visible: menu.shown.length === 0
                x: 18; y: finder.height + 20
                text: "Nothing by that name"
                color: Theme.textDim
                font.family: Theme.family
                font.pixelSize: 15
            }
            ListView {
                id: list
                x: 8
                y: menu.searchable ? finder.y + finder.height + 4 : 8
                width: parent.width - 16
                height: parent.height - y - 8
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                model: menu.shown
                Accessible.role: Accessible.List
                Accessible.name: menu.what
                Keys.onPressed: event => menu.key(event)
                delegate: Item {
                    id: line
                    required property var modelData
                    required property int index
                    readonly property bool heading: !!modelData.heading
                    readonly property bool on: !heading && menu.chosenKeys.includes(modelData.key)
                    width: list.width
                    height: heading ? 34 : 42
                    Accessible.role: heading ? Accessible.StaticText : Accessible.ListItem
                    Accessible.name: heading ? modelData.heading : modelData.label + (modelData.count ? ", " + modelData.count : "")
                    Accessible.selected: on
                    Accessible.onPressAction: menu.pick(index)
                    Text {
                        visible: line.heading
                        x: 12
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 6
                        text: line.modelData.heading || ""
                        color: Theme.textFaint
                        font.family: Theme.family
                        font.pixelSize: 13
                    }
                    Rectangle {
                        visible: !line.heading
                        anchors.fill: parent
                        anchors.topMargin: 1
                        anchors.bottomMargin: 1
                        radius: Theme.radius
                        color: line.on ? Theme.text : menu.cursor === line.index ? Theme.step(0.11) : "transparent"
                        Item {
                            id: mark
                            x: 10
                            width: visible ? 22 : 0
                            height: parent.height
                            visible: !!(line.modelData.cover || line.modelData.icon)
                            Icon {
                                anchors.centerIn: parent
                                visible: !line.modelData.cover
                                name: line.modelData.icon || "gamepad"
                                size: 18
                                color: line.on ? Theme.bg : Theme.textDim
                            }
                            Image {
                                anchors.centerIn: parent
                                visible: !!line.modelData.cover
                                width: 20; height: 28
                                source: line.modelData.cover ? Library.fileUrl(line.modelData.cover) : ""
                                fillMode: Image.PreserveAspectCrop
                                asynchronous: true
                                sourceSize.height: 60
                            }
                        }
                        Text {
                            anchors.left: mark.right
                            anchors.leftMargin: mark.visible ? 12 : 2
                            anchors.right: number.left
                            anchors.rightMargin: 10
                            anchors.verticalCenter: parent.verticalCenter
                            text: line.modelData.label || ""
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: line.on ? Theme.bg : Theme.text
                            font.family: Theme.family
                            font.pixelSize: 16
                            font.weight: line.on ? Font.DemiBold : Font.Normal
                        }
                        Text {
                            id: number
                            anchors.right: parent.right
                            anchors.rightMargin: 12
                            anchors.verticalCenter: parent.verticalCenter
                            text: line.modelData.count || ""
                            color: line.on ? Theme.bg : Theme.textFaint
                            font.family: Theme.family
                            font.pixelSize: 14
                            font.features: { "tnum": 1 }
                        }
                        MouseArea {
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onPositionChanged: menu.cursor = line.index
                            onClicked: menu.pick(line.index)
                        }
                    }
                }
            }
            // How far down a long list is.
            Rectangle {
                visible: list.contentHeight > list.height + 1
                anchors.right: parent.right
                anchors.rightMargin: 3
                y: list.y + (list.height - height) * list.contentY / Math.max(1, list.contentHeight - list.height)
                width: 3
                height: Math.max(24, list.height * list.height / list.contentHeight)
                radius: 2
                color: Theme.textFaint
                opacity: 0.6
            }
        }
    }
}
