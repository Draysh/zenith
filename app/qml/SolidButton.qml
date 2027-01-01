import QtQuick

// The one main action of a Moonrise page: a square ivory plate.
KeyButton {
    id: button
    property string text: ""
    property string icon: ""
    property string tip: ""
    signal clicked()

    onKeyActivated: button.clicked()
    Accessible.role: Accessible.Button
    Accessible.name: text
    Accessible.description: tip
    Accessible.onPressAction: if (button.enabled) button.clicked()

    readonly property bool down: area.pressed || keyDown
    implicitWidth: words.implicitWidth + 44
    implicitHeight: 52
    radius: 0
    color: Theme.text
    opacity: enabled ? 1 : 0.4
    scale: down && !Theme.quiet ? 0.975 : 1
    Behavior on scale { NumberAnimation { duration: button.down ? 90 : 220; easing.type: Easing.OutCubic } }
    Row {
        id: words
        anchors.centerIn: parent
        spacing: 12
        Icon { visible: button.icon !== ""; name: button.icon; filled: button.icon === "play"; size: 18; color: Theme.bg; anchors.verticalCenter: parent.verticalCenter }
        Text {
            text: button.text
            color: Theme.bg
            font.family: Theme.family
            font.pixelSize: 18
            font.weight: Font.DemiBold
            anchors.verticalCenter: parent.verticalCenter
        }
    }
    // The accent comes in along the foot under the pointer.
    Rectangle {
        anchors.bottom: parent.bottom
        width: parent.width * (area.containsMouse || button.activeFocus ? 1 : 0)
        height: 3
        color: Theme.accent
        Behavior on width { NumberAnimation { duration: Theme.quiet ? 0 : 240; easing.type: Easing.OutCubic } }
    }
    MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: button.clicked() }
    FocusRing { radius: 2 }
    Tip { shown: area.containsMouse && button.tip !== ""; text: button.tip }
}
