import QtQuick

// A square button that is only an icon. `tip` says what it does.
Rectangle {
    id: button
    property string icon: ""
    property string tip: ""
    property bool active: false
    property bool filled: false
    property color tint: active ? Theme.accent : Theme.textDim
    property real iconSize: 18
    signal clicked()

    // Reachable with Tab; Space or Enter presses it.
    activeFocusOnTab: true
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            button.clicked()
            event.accepted = true
        }
    }
    Accessible.role: Accessible.Button
    Accessible.name: tip !== "" ? tip : icon
    Accessible.onPressAction: if (button.enabled) button.clicked()

    implicitWidth: 34
    implicitHeight: 34
    radius: Theme.radius
    color: externalPaint ? "transparent" : area.pressed ? Theme.hover : area.containsMouse ? Theme.raised : "transparent"
    opacity: enabled ? 1 : 0.35
    Behavior on color { ColorAnimation { duration: Theme.quick } }

    Icon {
        visible: !button.externalPaint
        anchors.centerIn: parent
        name: button.icon
        size: button.iconSize
        filled: button.filled
        color: area.containsMouse && !button.active ? Theme.text : button.tint
    }

    property bool shell: false
    property bool externalPaint: shellFace.painted
    FormaSkin {
        id: shellFace
        active: button.shell
        kind: "shellAction"
        model: ({ icon: button.icon, selected: button.active })
        over: button.formaHover ? 1 : 0
        down: button.formaPressed ? 1 : 0
    }
    readonly property bool formaHover: button.enabled && (area.containsMouse || button.activeFocus)
    readonly property bool formaPressed: area.pressed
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
