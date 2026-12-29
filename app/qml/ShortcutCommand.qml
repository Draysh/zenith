import QtQuick
import Zenith

Rectangle {
    id: field
    signal copied()
    width: parent.width
    height: Theme.liquid ? 44 : 40
    radius: Theme.radius
    color: commandFace.painted ? "transparent" : Theme.bg
    border.color: commandFace.painted ? "transparent" : Theme.line
    FormaSkin {
        id: commandFace
        active: Theme.liquid
        kind: "field"
        model: ({focus: copyCommand.activeFocus})
    }
    Text {
        anchors.left: parent.left
        anchors.leftMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        text: Settings.saveCommand()
        textFormat: Text.PlainText
        elide: Text.ElideMiddle
        width: parent.width - (Theme.liquid ? copyCommand.width + 30 : 56)
        color: Theme.text
        font.family: Theme.liquid && Theme.monoFont.status === FontLoader.Ready ? Theme.monoFont.name : Theme.monoFamily
        font.pixelSize: Theme.body
    }
    Btn {
        id: copyCommand
        visible: Theme.liquid
        anchors.right: parent.right
        anchors.rightMargin: 5
        anchors.verticalCenter: parent.verticalCenter
        height: 34
        text: "Copy"
        icon: "copy"
        tip: "Copy the shortcut command"
        onClicked: { forceActiveFocus(Qt.MouseFocusReason); Settings.copyText(Settings.saveCommand()); field.copied() }
    }
    IconButton {
        visible: !Theme.liquid
        anchors.right: parent.right
        anchors.rightMargin: 4
        anchors.verticalCenter: parent.verticalCenter
        icon: "copy"
        tip: "Copy the command"
        onClicked: { forceActiveFocus(Qt.MouseFocusReason); Settings.copyText(Settings.saveCommand()); field.copied() }
    }
}
