import QtQuick

// The sidebar and mixer share a single ExportPanel. Both keep the selected
// target visible and offer a settings action that never starts an export.
Item {
    id: dock
    required property ExportPanel panel
    property bool compact: false
    signal requested()

    implicitHeight: compact ? 44 : Theme.moonrise ? 128 : 82
    // The size it has to fit, as the one large figure of the editor.
    readonly property bool numeral: Theme.moonrise && !compact
    readonly property string target: panel.full ? "Full quality" :
        !panel.validSize ? "Set size" :
        panel.chosen.label + " · " + panel.megabytes(panel.chosen) + " MB"
    readonly property bool inspect: panel.running || !!panel.result || !!panel.problem || !panel.exportEnabled
    readonly property string action: panel.running ? "Exporting " + Math.round(panel.progress * 100) + "%" :
        panel.result ? "View export" : panel.problem ? (panel.problemSummary || "Review export") :
        !panel.exportEnabled ? "Export settings" : panel.full ? "Save to library" : Theme.moonrise ? "Export & copy" : "Export MP4"

    Btn {
        id: settings
        objectName: "exportSettings"
        // Under the figure it is only what hears the press and the keys.
        opacity: dock.numeral ? 0 : 1
        forma: dock.visible
        width: dock.compact ? 44 : dock.width
        height: dock.compact ? 44 : dock.numeral ? 66 : 32
        icon: "settings"
        text: dock.compact ? "" : dock.target
        tip: "Export settings (Ctrl+E) · " + dock.target
        Accessible.name: tip
        onClicked: dock.requested()
    }
    Item {
        visible: dock.numeral
        width: dock.width
        height: settings.height
        readonly property bool sized: !dock.panel.full && dock.panel.validSize
        Rectangle { anchors.fill: parent; radius: Theme.radius; color: Theme.raised; opacity: touch.hovered ? 1 : 0; Behavior on opacity { NumberAnimation { duration: Theme.quick } } }
        Column {
            x: 10
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 9
            spacing: 2
            Text { text: parent.parent.sized ? "Size limit" : "Export as"; color: Theme.textDim; font.family: Theme.family; font.pixelSize: 13 }
            Row {
                spacing: 6
                Text {
                    text: dock.panel.full ? "Original" : dock.panel.validSize ? dock.panel.chosen.label : "Set a size"
                    color: Theme.text; font.family: Theme.family; font.pixelSize: 16; font.weight: Font.DemiBold
                }
                Icon { name: "chevron"; size: 16; color: Theme.textDim; anchors.verticalCenter: parent.verticalCenter }
            }
        }
        Row {
            visible: parent.sized
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 2
            Text {
                id: figure
                text: dock.panel.megabytes(dock.panel.chosen)
                rightPadding: 6
                color: Theme.text; font.family: Theme.editorial; font.italic: true; font.pixelSize: 54
                renderType: Text.NativeRendering
            }
            Text { anchors.top: parent.top; anchors.topMargin: 11; text: "MB"; rightPadding: 4; color: Theme.text; font.family: Theme.editorial; font.italic: true; font.pixelSize: 23 }
        }
        FocusRing { visible: settings.activeFocus }
        HoverHandler { id: touch }
    }
    Btn {
        objectName: "exportAction"
        x: dock.compact ? settings.width + 6 : 0
        y: dock.compact ? 0 : settings.height + (dock.numeral ? 10 : 6)
        width: dock.width - x
        height: dock.numeral ? 52 : 44
        forma: dock.visible
        primary: true
        editorial: Theme.moonrise
        confirmed: dock.panel.result !== null
        animateConfirmation: !dock.panel.visible
        text: !Theme.moonrise && dock.compact && !dock.inspect && !dock.panel.full ?
            "Export · " + dock.panel.megabytes(dock.panel.chosen) + " MB" : dock.action
        icon: dock.inspect ? "settings" : dock.panel.actionIcon
        Accessible.name: dock.inspect || dock.panel.full ? text : text + ", " + dock.target
        tip: dock.panel.problem ? "Review export details (Ctrl+E)" :
            dock.inspect ? "Review export settings and results" : dock.panel.full ?
            "Save the edit as a new clip in your library" : "Export and copy an MP4 for " + dock.target
        onClicked: {
            const start = !dock.inspect
            dock.requested()
            if (start && dock.panel.visible) dock.panel.start()
        }
    }
    // While it exports, satin comes in over the plate as far as it is done.
    Rectangle {
        visible: Theme.moonrise && dock.panel.running
        x: dock.compact ? settings.width + 6 : 0
        y: dock.compact ? 0 : settings.height + 10
        width: dock.width - x
        height: dock.compact ? 44 : 52
        color: Theme.text
        component Words: Text {
            x: 16
            height: 52
            verticalAlignment: Text.AlignVCenter
            text: dock.action
            font.family: Theme.family; font.pixelSize: 17; font.weight: Font.DemiBold; font.features: { "tnum": 1 }
        }
        Words { height: parent.height; color: Theme.bg }
        Rectangle {
            clip: true
            color: Theme.accent
            width: parent.width * Math.min(1, dock.panel.progress)
            height: parent.height
            Behavior on width { NumberAnimation { duration: Theme.quiet ? 0 : 240; easing.type: Easing.OutCubic } }
            MoonriseArt { kind: "satin"; ground: Qt.darker(Theme.accent, 2.4); width: 620; height: 260; x: -250; y: -125 }
            Words { height: parent.height; color: Theme.accentInk }
        }
    }
}
