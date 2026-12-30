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
    // A multi-step form can hold the sheet still while its contents change.
    // The flickable continues to measure the actual content, even on short screens.
    property int viewportHeight: 0
    default property alias content: body.data
    property alias actions: footer.data
    signal closed()

    function show(initialFocus) {
        scroll.contentY = 0
        open = true
        if (!visible || !enabled) return
        if (initialFocus) initialFocus()
        else focusEdge(true)
    }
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
    // A window Shortcut for Tab can lose to a control's shortcut override.
    // Instead wrap the actual Qt focus chain at both ends of this panel.
    // Query the live chain each time as progress and receipt replace actions.
    function focusEdge(first) {
        if (!open || !visible || !enabled) return
        const item = (first ? before : after).nextItemInFocusChain(first)
        if (!item || item === before || item === after) {
            forceActiveFocus()
            return
        }
        item.forceActiveFocus(first ? Qt.TabFocusReason : Qt.BacktabFocusReason)
    }
    Item {
        id: before
        activeFocusOnTab: sheet.open
        onActiveFocusChanged: if (activeFocus) sheet.focusEdge(false)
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
        radius: Theme.moonrise ? 15 : sheet.styled ? 21 : Theme.radiusLarge
        color: Theme.moonrise ? Theme.surface : sheet.styled ? Theme.step(0.063) : Theme.surface
        border.color: Theme.moonrise ? Theme.line : sheet.styled ? Theme.step(0.16) : Theme.line
        MouseArea { anchors.fill: parent }
        Column {
            id: column
            x: 24
            y: 22
            width: parent.width - 48
            spacing: 16
            MoonriseHeading {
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
                moonrise: Theme.moonrise
                displayFamily: Theme.editorial
                bodyFamily: Theme.family
                classicFamily: sheet.styled ? Theme.family : Theme.titleFamily
                classicSize: sheet.styled ? 21 : Theme.display
                displaySize: 32
                classicWeight: sheet.styled ? Font.DemiBold : Font.Normal
                classicCaps: sheet.styled ? Font.MixedCase : Font.AllUppercase
                maximumLineCount: 2147483647
                elide: Text.ElideNone
            }
            Flickable {
                id: scroll
                width: parent.width
                height: Math.min(sheet.viewportHeight || contentHeight, Math.max(0, sheet.height - 32 - 48 - heading.height - footer.height - 2 * column.spacing))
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
                            const limit = Math.max(0, scroll.contentHeight - scroll.height)
                            scroll.contentY = Math.max(0, Math.min(limit, top, Math.max(scroll.contentY, top + item.height - scroll.height)))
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
    Item {
        id: after
        activeFocusOnTab: sheet.open
        onActiveFocusChanged: if (activeFocus) sheet.focusEdge(true)
    }
}
