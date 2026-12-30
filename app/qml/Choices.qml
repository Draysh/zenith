import QtQuick

// A short list to pick one thing from, all of it in view: the lines one
// under the other, the chosen one marked.
Column {
    id: list
    // [{ name, label }]
    property var options: []
    property string value: ""
    signal chosen(string name)

    spacing: 2
    Repeater {
        // Settings are immutable snapshots. Keep the delegates and keyboard
        // focus when an update replaces the array with the same choices.
        model: list.options.length
        Rectangle {
            id: line
            required property int index
            readonly property var option: list.options[index] || {name: "", label: ""}
            readonly property bool on: list.value === option.name
            width: list.width
            height: 34
            radius: Theme.radius
            color: Theme.moonrise ? "transparent" : pick.containsMouse ? Theme.hover : Theme.liquid && on ? Theme.surface : "transparent"
            Behavior on color { ColorAnimation { duration: Theme.quick } }

            MoonriseSelection {
                id: face
                anchors.fill: parent
                visible: Theme.moonrise
                selected: line.on
                hovered: pick.containsMouse
                ink: Theme.text
                paper: Theme.bg
                accent: Theme.accent
                reducedMotion: Theme.quiet
            }

            // Reachable with Tab; Space or Enter picks it.
            activeFocusOnTab: true
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                    if (!event.isAutoRepeat) list.chosen(option.name)
                    event.accepted = true
                }
            }
            Accessible.role: Accessible.RadioButton
            Accessible.name: option.label
            Accessible.checkable: true
            Accessible.checked: on
            Accessible.onPressAction: list.chosen(option.name)

            Rectangle {
                id: mark
                visible: !Theme.liquid
                x: 10
                anchors.verticalCenter: parent.verticalCenter
                width: 14
                height: 14
                radius: 2
                color: "transparent"
                border.width: 2
                border.color: line.on ? Theme.accent : Theme.textFaint
                Rectangle { anchors.centerIn: parent; width: 6; height: 6; radius: 1; color: Theme.accent; visible: line.on }
            }
            Icon {
                id: indicator
                visible: Theme.liquid && line.on
                x: 10
                anchors.verticalCenter: parent.verticalCenter
                pixel: !Theme.moonrise
                name: "check"
                color: Theme.moonrise ? face.labelColor : Theme.accent
                size: 18
            }
            Text {
                anchors.left: Theme.liquid ? indicator.right : mark.right
                anchors.leftMargin: 10
                anchors.right: parent.right
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                text: line.option.label
                elide: Text.ElideRight
                color: Theme.moonrise && line.on ? face.labelColor : line.on ? Theme.text : Theme.textDim
                font.family: Theme.family
                font.pixelSize: Theme.body
                font.weight: line.on ? Font.DemiBold : Font.Normal
            }
            MouseArea {
                id: pick
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: list.chosen(line.option.name)
            }
            FocusRing { anchors.margins: -1; radius: line.radius + 1 }
        }
    }
}
