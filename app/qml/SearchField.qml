import QtQuick

Rectangle {
    id: field
    property alias text: input.text
    readonly property bool editing: input.activeFocus
    property string placeholder: "Search"
    property Item escapeTarget: null
    function focusSearch() {
        input.forceActiveFocus(Qt.ShortcutFocusReason)
        input.selectAll()
    }

    implicitWidth: 260
    implicitHeight: 36
    radius: Theme.radius
    color: well.painted ? "transparent" : Theme.surface
    border.color: well.painted ? "transparent" : input.activeFocus ? Theme.action : Theme.line
    Behavior on border.color { ColorAnimation { duration: Theme.quick } }

    FormaSkin {
        id: well
        kind: "search"
        active: Theme.editorOptIn
        model: ({ focus: input.activeFocus })
    }
    Icon {
        opacity: well.painted ? 0 : 1
        id: glass
        anchors.left: parent.left
        anchors.leftMargin: 11
        anchors.verticalCenter: parent.verticalCenter
        name: "search"
        size: 15
        color: Theme.textFaint
    }
    TextInput {
        id: input
        activeFocusOnTab: true
        Accessible.name: field.placeholder
        selectByMouse: true
        anchors.left: glass.right
        anchors.leftMargin: 8
        anchors.right: clear.left
        anchors.verticalCenter: parent.verticalCenter
        color: Theme.text
        selectionColor: Theme.action
        selectedTextColor: Theme.actionInk
        clip: true
        font.family: Theme.family
        font.pixelSize: Theme.body
        Keys.onEscapePressed: event => {
            // Clear first so a replacement query can be typed straight away.
            if (field.escapeTarget) {
                if (event.isAutoRepeat) return
                if (text !== "") text = ""
                else if (field.escapeTarget.enabled) field.escapeTarget.forceActiveFocus(Qt.ShortcutFocusReason)
                else focus = false
            } else if (text === "" && Theme.editorOptIn) event.accepted = false
            else { text = ""; focus = false }
        }
        Text {
            visible: input.text === "" && !input.activeFocus
            text: field.placeholder
            color: Theme.textFaint
            font: input.font
        }
    }
    IconButton {
        id: clear
        shell: Theme.editorOptIn
        tip: "Clear search"
        visible: input.text !== ""
        anchors.right: parent.right
        anchors.rightMargin: 3
        anchors.verticalCenter: parent.verticalCenter
        implicitWidth: 28
        implicitHeight: 28
        icon: "x"
        iconSize: 14
        onClicked: { input.text = ""; input.forceActiveFocus() }
    }
}
