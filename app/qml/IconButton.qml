import QtQuick

// A square button that is only an icon. `tip` says what it does.
KeyButton {
    id: button
    property string icon: ""
    property string tip: ""
    property bool active: false
    property bool filled: false
    property color tint: active ? Theme.accent : Theme.textDim
    property color hoverInk: Theme.text
    property real iconSize: 18
    signal clicked()

    onKeyActivated: button.clicked()
    Accessible.role: Accessible.Button
    Accessible.name: tip !== "" ? tip : icon
    Accessible.onPressAction: if (button.enabled) button.clicked()

    implicitWidth: 34
    implicitHeight: 34
    radius: Theme.radius
    color: externalPaint ? "transparent" : formaPressed ? Theme.hover : area.containsMouse ? Theme.raised : "transparent"
    opacity: enabled ? 1 : 0.35
    Behavior on color { ColorAnimation { duration: Theme.quick } }

    Icon {
        id: faceIcon
        visible: !button.externalPaint
        anchors.centerIn: parent
        name: button.icon
        size: button.iconSize
        filled: button.filled
        color: area.containsMouse && !button.active ? button.hoverInk : button.tint
    }

    property bool shell: false
    property bool externalPaint: shellFace.painted
    FormaSkin {
        id: shellFace
        active: button.shell
        kind: "shellAction"
        model: ({ icon: faceIcon.resolvedName, selected: button.active })
        over: button.formaHover ? 1 : 0
        down: button.formaPressed ? 1 : 0
    }
    readonly property bool formaHover: button.enabled && (area.containsMouse || button.activeFocus)
    readonly property bool formaPressed: area.pressed || keyDown
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: button.clicked()
    }

    FocusRing {}
    Tip { shown: (area.containsMouse || button.activeFocus) && button.tip !== ""; text: button.tip }
}
