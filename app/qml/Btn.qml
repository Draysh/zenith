import QtQuick

// A button with words. `primary` is the one main action of a screen.
KeyButton {
    id: button
    property bool forma: Theme.liquid
    property bool destructive: false
    property string text: ""
    property string icon: ""
    property bool primary: false
    property bool editorial: false
    property bool confirmed: false
    property bool animateConfirmation: true
    property bool command: false
    property string shortcutLabel: ""
    readonly property bool commandFace: Theme.moonrise && command
    // Said after the pointer rests on it; needed when there are no words.
    property string tip: ""
    signal clicked()

    onKeyActivated: button.clicked()
    Accessible.role: Accessible.Button
    Accessible.name: commandFace && shortcutLabel ? text + ", " + shortcutLabel : text !== "" ? text : tip
    Accessible.onPressAction: if (button.enabled) button.clicked()

    implicitWidth: (forma ? Math.ceil(row.implicitWidth) : row.implicitWidth) + 28
    implicitHeight: 36
    radius: editorial ? 0 : Theme.radius
    opacity: enabled ? 1 : 0.4
    color: commandFace ? (area.pressed || keyDown ? Theme.bg : area.containsMouse || activeFocus ? Theme.raised : "transparent") : editorial ? "transparent" : paint.painted ? "transparent" : primary ? (area.containsMouse || keyDown ? Theme.actionHover : Theme.action)
                   : (area.pressed || keyDown ? Theme.hover : area.containsMouse ? Theme.raised : "transparent")
    border.color: commandFace || paint.painted || primary ? "transparent" : area.containsMouse ? Theme.action : Theme.textFaint
    Behavior on color { ColorAnimation { duration: Theme.quick } }

    FormaSkin {
        id: paint
        active: button.forma && !button.editorial && !button.commandFace
        kind: "button"
        action: button.primary
        model: ({ text: button.text, icon: faceIcon.resolvedName, primary: button.primary, danger: button.destructive })
        over: button.enabled && (area.containsMouse || button.activeFocus) ? 1 : 0
        down: area.pressed || button.keyDown ? 1 : 0
    }

    // A real export result commits the sweep. The click alone never signals success.
    Loader {
        anchors.fill: parent
        active: button.editorial
        sourceComponent: Rectangle {
            id: face
            color: Theme.text
            readonly property bool down: button.keyDown || area.pressed
            scale: down && !Theme.quiet ? 0.978 : 1
            Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }
            property real phase: 1
            Connections {
                target: button
                function onConfirmedChanged() {
                    if (button.confirmed && button.animateConfirmation && button.visible && !Theme.quiet) sweep.restart()
                    else { sweep.stop(); face.phase = 1 }
                }
            }
            NumberAnimation {
                id: sweep
                target: face; property: "phase"
                from: 0; to: 1; duration: 600; easing.type: Easing.OutQuad
            }
            Rectangle {
                x: parent.width * Math.max(0, face.phase * 1.9 - 0.9)
                width: Math.max(0, parent.width * Math.min(1, face.phase * 1.9) - x)
                height: parent.height
                color: Theme.onWindow(Theme.action)
            }
            Text {
                anchors.left: parent.left; anchors.leftMargin: 13
                anchors.right: arrow.left; anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                text: button.text
                font.family: Theme.family; font.pixelSize: 18; font.weight: Font.DemiBold
                minimumPixelSize: 14; fontSizeMode: Text.HorizontalFit; elide: Text.ElideRight
                color: Theme.bg
            }
            Text {
                id: arrow
                anchors.right: parent.right
                anchors.rightMargin: area.containsMouse && !Theme.quiet ? 12 : 16
                Behavior on anchors.rightMargin { NumberAnimation { duration: Theme.quick } }
                anchors.verticalCenter: parent.verticalCenter
                font.family: Theme.interFont.name; font.pixelSize: 20
                color: Theme.bg; text: button.confirmed ? "✓" : "→"
            }
        }
    }

    Loader {
        anchors.fill: parent
        active: button.commandFace
        sourceComponent: Item {
            Icon {
                id: symbol
                x: 8
                anchors.verticalCenter: parent.verticalCenter
                size: 19
                name: button.icon
                color: area.containsMouse || button.activeFocus ? Theme.accentWords : Theme.textDim
            }
            Text {
                anchors.left: symbol.right
                anchors.leftMargin: 8
                anchors.right: cap.left
                anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                text: button.text
                elide: Text.ElideRight
                font.family: Theme.family
                font.pixelSize: 15
                color: Theme.text
            }
            Rectangle {
                id: cap
                anchors.right: parent.right
                anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter
                visible: button.shortcutLabel !== ""
                width: Math.max(24, key.implicitWidth + 12)
                height: 23
                radius: 6
                color: area.containsMouse || button.activeFocus ? Theme.text : Theme.bg
                Text {
                    id: key
                    anchors.centerIn: parent
                    text: button.shortcutLabel
                    font.family: Theme.interFont.name
                    font.pixelSize: 12
                    color: area.containsMouse || button.activeFocus ? Theme.bg : Theme.textDim
                }
            }
        }
    }
    Row {
        opacity: button.commandFace || button.editorial || paint.painted ? 0 : 1
        id: row
        anchors.centerIn: parent
        spacing: 8
        Icon {
            id: faceIcon
            visible: button.icon !== ""
            name: button.icon
            size: 16
            color: button.primary ? Theme.actionInk : Theme.text
            anchors.verticalCenter: parent.verticalCenter
        }
        Text {
            visible: button.text !== ""
            text: button.text
            color: button.primary ? Theme.actionInk : Theme.text
            font.family: Theme.family
            font.pixelSize: Theme.body
            font.weight: Font.DemiBold
            anchors.verticalCenter: parent.verticalCenter
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: button.clicked()
    }

    FocusRing {}
    Tip { shown: area.containsMouse && button.tip !== ""; text: button.tip }
}
