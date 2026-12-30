import QtQuick

// A few choices side by side, one of them chosen.
Rectangle {
    id: control
    property bool shell: false
    // [{ key, label, icon }]
    property var options: []
    property string value: ""
    signal chosen(string key)

    implicitWidth: shell ? options.length * 72 + 6 : row.implicitWidth + 6
    implicitHeight: 36
    radius: Theme.radius
    color: Theme.moonrise ? Theme.raised : backing.painted ? "transparent" : Theme.surface
    border.color: Theme.moonrise || backing.painted ? "transparent" : Theme.line
    FormaSkin {
        id: backing
        active: control.shell && !Theme.moonrise
        kind: "shellSegment"
        readonly property int index: control.options.findIndex(o => o.key === control.value)
        readonly property var choice: index >= 0 && index < picks.count ? picks.itemAt(index) : null
        model: ({ x: choice ? row.x + choice.x : 0, width: choice ? choice.width : 0 })
    }

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 2
        Repeater {
            id: picks
            // Settings are immutable snapshots. Keep the delegates and keyboard
            // focus when an update replaces the array with the same choices.
            model: control.options.length
            Rectangle {
                id: choice
                required property int index
                readonly property var option: control.options[index] || {key: "", label: ""}
                readonly property bool on: control.value === option.key
                activeFocusOnTab: activeFocus || !control.shell || on || backing.index < 0
                Keys.onPressed: event => {
                    if (control.shell && (event.key === Qt.Key_Left || event.key === Qt.Key_Right)) {
                        const next = (index + (event.key === Qt.Key_Right ? 1 : -1) + picks.count) % picks.count
                        picks.itemAt(next).forceActiveFocus(Qt.TabFocusReason)
                        control.chosen(control.options[next].key)
                        event.accepted = true
                    } else if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                        if (!event.isAutoRepeat) control.chosen(option.key)
                        event.accepted = true
                    }
                }
                Accessible.role: Accessible.RadioButton
                Accessible.name: option.label
                Accessible.checkable: true
                Accessible.checked: on
                Accessible.onPressAction: control.chosen(option.key)
                width: control.shell ? (control.width - 6 - (picks.count - 1) * row.spacing) / Math.max(1, picks.count) : content.implicitWidth + 24
                height: 30
                radius: control.shell ? 8 : control.radius > Theme.radius ? control.radius - 3 : 2
                color: Theme.moonrise ? "transparent" : backing.painted ? ((!on && pick.containsMouse) ? "#12ffffff" : "transparent") : on ? Theme.accent : pick.containsMouse ? Theme.hover : "transparent"
                Behavior on color { enabled: !Theme.still; ColorAnimation { duration: Theme.quick } }
                MoonriseSelection {
                    id: selection
                    anchors.fill: parent
                    visible: Theme.moonrise
                    selected: choice.on
                    hovered: pick.containsMouse
                    reducedMotion: Theme.quiet
                    ink: Theme.text
                    paper: Theme.bg
                    accent: Theme.accent
                }
                Row {
                    id: content
                    anchors.centerIn: parent
                    spacing: 7
                    Icon {
                        visible: !!option.icon
                        name: option.icon || ""
                        pixel: control.shell
                        size: control.shell ? 16 : 15
                        color: Theme.moonrise && on ? selection.labelColor : on ? (backing.painted ? Theme.text : Theme.accentInk) : Theme.textDim
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Text {
                        text: option.label
                        color: Theme.moonrise && on ? selection.labelColor : on ? (backing.painted ? Theme.text : Theme.accentInk) : pick.containsMouse ? Theme.text : Theme.textDim
                        font.family: Theme.family
                        font.pixelSize: Theme.body
                        font.weight: on ? Font.DemiBold : Font.Normal
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
                MouseArea {
                    id: pick
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: control.chosen(option.key)
                }
                FocusRing { anchors.margins: -1; radius: choice.radius + 1 }
            }
        }
    }
}
