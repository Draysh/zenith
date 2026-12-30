import QtQuick

// Visual only. The enclosing row owns pointer, keyboard and accessibility.
Item {
    id: check
    required property bool checked
    property bool hovered: false
    property bool pressed: false
    implicitWidth: 20
    implicitHeight: 20
    Rectangle {
        anchors.fill: parent
        visible: !face.painted
        color: check.checked ? Theme.action : Theme.surface
        radius: 5
        border.color: check.checked ? Theme.action : Theme.textDim
        Icon {
            anchors.centerIn: parent
            visible: check.checked
            name: "check"
            color: Theme.actionInk
            size: 16
        }
    }
    FormaSkin {
        id: face
        anchors.margins: -3
        active: check.visible && Theme.liquid
        kind: "checkbox"
        model: ({selected: check.checked})
        over: check.hovered ? 1 : 0
        down: check.pressed ? 1 : 0
    }
}
