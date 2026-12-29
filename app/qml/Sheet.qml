import QtQuick

// A panel over the page for one question or a few fields. Escape, or a
// click beside it, closes it without doing anything.
FocusScope {
    id: sheet
    property string title: ""
    property bool open: false
    property string cue: "question"
    readonly property bool styled: Theme.liquid || Qt.application.arguments.includes("--forma-feedback")
    onOpenChanged: {
        enter.stop()
        panel.opacity = 1
        panel.scale = 1
        if (open && styled && !Theme.quiet) enter.start()
    }
    ParallelAnimation {
        id: enter
        NumberAnimation { target: panel; property: "opacity"; from: 0.3; to: 1; duration: 125; easing.type: Easing.OutCubic }
        NumberAnimation { target: panel; property: "scale"; from: 0.967; to: 1; duration: 225; easing.type: Easing.OutCubic }
    }
    property int panelWidth: 460
    default property alias content: body.data
    property alias actions: footer.data
    signal closed()

    function show() { scroll.contentY = 0; open = true; forceActiveFocus() }
    function close() {
        if (!open) return
        // Hiding a FocusScope leaves its focus chain intact. Release it
        // before onClosed hands keys back to the page underneath.
        open = false
        focus = false
        closed()
    }

    anchors.fill: parent
    visible: open
    z: 500
    Keys.onEscapePressed: event => { if (open) close(); else event.accepted = false }
    // The export panel is reparented into this sheet. Keep keyboard navigation
    // inside it even while progress or a result replaces the active button.
    Shortcut { enabled: Theme.liquid && sheet.open; sequence: "Tab"; onActivated: sheet.advance(true) }
    Shortcut { enabled: Theme.liquid && sheet.open; sequence: "Shift+Tab"; onActivated: sheet.advance(false) }
    function advance(forward) {
        let item = sheet.Window.activeFocusItem || sheet
        const seen = new Set()
        while (item && !seen.has(item)) {
            seen.add(item)
            item = item.nextItemInFocusChain(forward)
            for (let p = item; p; p = p.parent) {
                if (p !== sheet) continue
                item.forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason)
                return
            }
        }
    }
    Accessible.role: Accessible.Dialog
    Accessible.name: title

    Rectangle {
        anchors.fill: parent
        color: sheet.styled ? "#9903070A" : "#C006090B"
        // Nothing under the sheet is pressed, hovered or scrolled.
        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            onClicked: sheet.close()
            onWheel: wheel => wheel.accepted = true
        }
    }
    Rectangle {
        id: panel
        anchors.centerIn: parent
        width: Math.min(sheet.panelWidth, sheet.width - 48)
        height: Math.min(sheet.height - 32, column.implicitHeight + 48)
        radius: sheet.styled ? 21 : Theme.radiusLarge
        color: sheet.styled ? Theme.step(0.063) : Theme.surface
        border.color: sheet.styled ? Theme.step(0.16) : Theme.line
        MouseArea { anchors.fill: parent }
        Column {
            id: column
            x: 24
            y: 22
            width: parent.width - 48
            spacing: 16
            Text {
                id: heading
                x: sheet.styled && sheet.cue ? 39 : 0
                width: parent.width - x
                FormaSkin {
                    anchors.fill: undefined
                    x: -42
                    width: 32
                    height: 32
                    anchors.verticalCenter: parent.verticalCenter
                    active: sheet.open && sheet.styled && sheet.cue !== ""
                    kind: "feedback"
                    model: ({ cue: sheet.cue })
                }
                text: sheet.title
                color: sheet.styled ? Theme.text : Theme.accentWords
                wrapMode: Text.Wrap
                font.family: sheet.styled ? Theme.family : Theme.titleFamily
                font.pixelSize: sheet.styled ? 21 : Theme.display
                font.weight: sheet.styled ? Font.DemiBold : Font.Normal
                font.capitalization: sheet.styled ? Font.MixedCase : Font.AllUppercase
            }
            Flickable {
                id: scroll
                width: parent.width
                height: Math.min(contentHeight, Math.max(0, sheet.height - 32 - 48 - heading.height - footer.height - 2 * column.spacing))
                contentHeight: body.implicitHeight
                clip: true
                onContentHeightChanged: returnToBounds()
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
