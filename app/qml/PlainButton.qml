import QtQuick

// A quiet action beside the main one: words, and an icon before or after.
KeyButton {
    id: button
    property string text: ""
    property string icon: ""
    property string trailing: ""
    property bool filled: false
    property bool active: false
    property string tip: ""
    property int size: 16
    signal clicked()

    onKeyActivated: button.clicked()
    Accessible.role: Accessible.Button
    Accessible.name: text !== "" ? text : tip
    Accessible.description: text !== "" ? tip : ""
    Accessible.onPressAction: if (button.enabled) button.clicked()

    // It stands on a video: light, whatever colour the window is.
    property bool onPicture: false
    readonly property color ink: onPicture ? (active ? Theme.accent : "#FFFAF3") : active ? Theme.accentWords : Theme.text
    implicitWidth: words.implicitWidth + (text === "" ? 20 : 28)
    implicitHeight: 42
    radius: Theme.radius
    color: onPicture ? (area.pressed || keyDown ? "#40FFFFFF" : area.containsMouse ? "#24FFFFFF" : "#00FFFFFF")
         : area.pressed || keyDown ? Theme.hover : area.containsMouse ? Theme.raised : "transparent"
    opacity: enabled ? 1 : 0.35
    Behavior on color { ColorAnimation { duration: Theme.quick } }
    Row {
        id: words
        anchors.centerIn: parent
        spacing: 9
        Icon { visible: button.icon !== ""; name: button.icon; filled: button.filled; size: 20; color: button.ink; anchors.verticalCenter: parent.verticalCenter }
        Text {
            visible: button.text !== ""
            text: button.text
            textFormat: Text.PlainText
            color: button.ink
            font.family: Theme.family
            font.pixelSize: button.size
            font.features: { "tnum": 1 }
            anchors.verticalCenter: parent.verticalCenter
        }
        Icon { visible: button.trailing !== ""; name: button.trailing; size: 20; color: button.ink; anchors.verticalCenter: parent.verticalCenter }
    }
    MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: button.clicked() }
    FocusRing {}
    Tip { shown: (area.containsMouse || button.activeFocus) && button.tip !== "" && (button.text === "" || area.containsMouse); text: button.tip }
}
