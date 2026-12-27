import QtQuick

// A panel over the page for one question or a few fields. Escape, or a
// click beside it, closes it without doing anything.
FocusScope {
    id: sheet
    property string title: ""
    property bool open: false
    property int panelWidth: 460
    default property alias content: body.data
    property alias actions: footer.data
    signal closed()

    function show() { scroll.contentY = 0; open = true; forceActiveFocus() }
    function close() { if (open) { open = false; closed() } }

    anchors.fill: parent
    visible: open
    z: 500
    Keys.onEscapePressed: close()
    Accessible.role: Accessible.Dialog
    Accessible.name: title

    Rectangle {
        anchors.fill: parent
        color: "#C006090B"
        // Nothing under the sheet is pressed, hovered or scrolled.
        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            onClicked: sheet.close()
            onWheel: wheel => wheel.accepted = true
        }
    }
    Rectangle {
        anchors.centerIn: parent
        width: Math.min(sheet.panelWidth, sheet.width - 48)
        height: Math.min(sheet.height - 32, column.implicitHeight + 48)
        radius: Theme.radiusLarge
        color: Theme.surface
        border.color: Theme.line
        MouseArea { anchors.fill: parent }
        Column {
            id: column
            x: 24
            y: 22
            width: parent.width - 48
            spacing: 16
            Text {
                width: parent.width
                id: heading
                text: sheet.title
                color: Theme.accentWords
                wrapMode: Text.Wrap
                font.family: Theme.titleFamily
                font.pixelSize: Theme.display
                font.capitalization: Font.AllUppercase
            }
            Flickable {
                id: scroll
                width: parent.width
                height: Math.min(contentHeight, Math.max(0, sheet.height - 96 - heading.height - footer.height - 32))
                contentHeight: body.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: body
                    width: scroll.width
                    spacing: 14
                }
                Connections {
                    target: sheet.Window.window
                    function onActiveFocusItemChanged() {
                        const item = sheet.Window.window.activeFocusItem
                        for (let p = item; p; p = p.parent) {
                            if (p !== body) { continue }
                            const top = item.mapToItem(body, 0, 0).y
                            scroll.contentY = Math.max(0, Math.min(top, Math.max(scroll.contentY, top + item.height - scroll.height)))
                            return
                        }
                    }
                }
            }
            Item {
                id: footer
                width: parent.width
                height: childrenRect.height
                visible: height > 0
            }
        }
    }
}
