import QtQuick

// Visual only. The enclosing row owns pointer, keyboard and accessibility.
Item {
    id: check
    required property bool checked
    property bool hovered: false
    property bool pressed: false
    implicitWidth: 20
    implicitHeight: 20
    FormaSkin {
        anchors.margins: -3
        active: check.visible && Theme.liquid
        kind: "checkbox"
        model: ({selected: check.checked})
        over: check.hovered ? 1 : 0
        down: check.pressed ? 1 : 0
    }
}
