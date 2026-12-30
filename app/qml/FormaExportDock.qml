import QtQuick

// The sidebar and mixer share a single ExportPanel. Both keep the selected
// target visible and offer a settings action that never starts an export.
Item {
    id: dock
    required property ExportPanel panel
    property bool compact: false
    signal requested()

    implicitHeight: compact ? 44 : 82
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
        forma: dock.visible
        width: dock.compact ? 44 : dock.width
        height: dock.compact ? 44 : 32
        icon: "settings"
        text: dock.compact ? "" : dock.target
        tip: "Export settings (Ctrl+E) · " + dock.target
        Accessible.name: tip
        onClicked: dock.requested()
    }
    Btn {
        objectName: "exportAction"
        x: dock.compact ? settings.width + 6 : 0
        y: dock.compact ? 0 : settings.height + 6
        width: dock.width - x
        height: 44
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
}
