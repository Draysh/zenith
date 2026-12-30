import QtQuick

// A second view of the same gain model and undo groups as the waveform lanes.
Item {
    id: rack
    required property var editor
    required property ExportPanel panel
    readonly property bool dense: height < 400
    readonly property int count: editor.recording.tracks.length
    readonly property int gap: dense ? 6 : 12
    readonly property int rows: Math.max(1, Math.min(count, Math.floor((viewport.height + gap) / (42 + gap))))
    readonly property int rowHeight: Math.min(232, Math.floor((viewport.height + gap) / rows) - gap)

    Text {
        anchors.verticalCenter: back.verticalCenter
        width: Math.max(0, back.x - 12)
        text: rack.editor.title
        textFormat: Text.PlainText
        elide: Text.ElideRight
        font.family: Theme.titleFamily
        font.pixelSize: rack.dense ? 16 : 21
        font.weight: Font.DemiBold
        color: Theme.text
    }
    Btn {
        id: back
        anchors.right: parent.right
        text: "Editor"
        icon: "returnArrow"
        tip: "Return to editor (M)"
        onClicked: rack.editor.mix()
    }
    Flickable {
        id: viewport
        anchors.top: back.bottom
        anchors.bottom: dock.top
        anchors.margins: rack.gap
        width: parent.width
        contentHeight: channels.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        onMovementEnded: {
            const step = rack.rowHeight + rack.gap
            contentY = Math.max(0, Math.min(contentHeight - height, Math.round(contentY / step) * step))
        }
        function reveal(item) {
            if (!item.activeFocus) return
            const row = item.parent
            contentY = Math.max(0, Math.min(row.y, Math.max(contentY, row.y + row.height - height)))
        }
        Text {
            visible: !rack.count
            text: "This clip has no audio tracks."
            font.family: Theme.family
            font.pixelSize: Theme.body
            color: Theme.textDim
        }
        Column {
            id: channels
            width: viewport.width - (viewport.contentHeight > viewport.height ? 8 : 0)
            spacing: rack.gap
            Repeater {
                model: rack.visible ? rack.editor.recording.tracks : []
                delegate: Rectangle {
                    id: channel
                    required property int index
                    required property string modelData
                    readonly property var gain: rack.editor.edit.gains[index] || {volume: 1, muted: false}
                    readonly property bool isolated: rack.editor.solo === index
                    readonly property int pad: height < 114 ? 9 : 16
                    width: channels.width
                    height: rack.rowHeight
                    readonly property bool single: height < 78
                    radius: Theme.radiusLarge
                    color: Theme.moonrise ? (isolated ? Theme.raised : Theme.surface) : Theme.customBackground ? (isolated ? Qt.tint(Theme.raised, Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.13)) : Theme.raised) : isolated ? "#2a2846" : "#b31e1e2b"
                    border.color: isolated ? Theme.accent : Theme.moonrise ? "transparent" : Theme.customBackground ? Theme.line : "#19ffffff"
                    Behavior on color { ColorAnimation { duration: Theme.quick } }
                    Text {
                        x: channel.pad + 3
                        anchors.verticalCenter: mute.verticalCenter
                        width: (channel.single ? fader.x : percent.x) - x - 8
                        text: channel.modelData
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.family: Theme.family
                        font.pixelSize: channel.height < 114 ? 14 : 18
                        font.weight: Font.DemiBold
                        color: channel.gain.muted ? Theme.textFaint : Theme.text
                    }
                    Text {
                        id: percent
                        anchors.right: mute.left
                        anchors.rightMargin: 8
                        anchors.verticalCenter: mute.verticalCenter
                        text: channel.gain.muted ? "Muted" : Math.round(channel.gain.volume * 100) + "%"
                        color: channel.gain.muted ? Theme.record : Theme.textDim
                        font.family: Theme.family
                        font.pixelSize: 14
                        font.features: { "tnum": 1 }
                    }
                    IconButton {
                        id: mute
                        y: channel.single ? (channel.height - height)/2 : channel.pad - 3
                        anchors.right: solo.left
                        shell: true
                        active: channel.gain.muted
                        icon: active ? "mute" : "volume"
                        tip: (active ? "Unmute " : "Mute ") + channel.modelData
                        onClicked: rack.editor.toggleMute(channel.index)
                        onActiveFocusChanged: viewport.reveal(this)
                    }
                    IconButton {
                        id: solo
                        y: mute.y
                        anchors.right: parent.right
                        anchors.rightMargin: channel.pad - 3
                        shell: true
                        active: channel.isolated
                        icon: "solo"
                        tip: (active ? "Stop soloing " : "Solo ") + channel.modelData + " (monitor only)"
                        onClicked: rack.editor.audition(channel.index)
                        onActiveFocusChanged: viewport.reveal(this)
                    }
                    Slider {
                        id: fader
                        x: channel.single ? Math.min(132, parent.width * 0.30) : channel.pad + 4
                        width: channel.single ? percent.x - x - 12 : parent.width - 2*x
                        y: channel.single ? (channel.height - height)/2 - 3 : (mute.y + mute.height + (channel.height - channel.pad - meter.height) - height) / 2
                        height: 24
                        shell: true
                        from: 0
                        to: 200
                        unit: "%"
                        wheelStep: 1
                        keyStep: wheelStep
                        modelValue: channel.gain.volume * 100
                        opacity: channel.gain.muted ? 0.45 : 1
                        Accessible.name: channel.modelData + " gain"
                        onPressed: rack.editor.volumeGrab(fader)
                        onMoved: v => rack.editor.volumeMove(channel.index, !fine && Math.abs(v - 100) < 6 ? 1 : v / 100, fader)
                        onReleased: rack.editor.volumeRelease(fader)
                        onActiveFocusChanged: viewport.reveal(this)
                    }
                    FormaPeaks {
                        id: meter
                        x: fader.x
                        width: fader.width
                        compact: parent.height < 114
                        height: compact ? 5 : 36
                        y: channel.single ? fader.y + fader.height : parent.height - height - channel.pad
                        level: rack.editor.channelPeak(channel.index)
                    }
                }
            }
        }
    }
    Rectangle {
        visible: viewport.contentHeight > viewport.height
        anchors.right: parent.right
        width: 3
        radius: 1.5
        height: viewport.visibleArea.heightRatio * viewport.height
        y: viewport.y + viewport.visibleArea.yPosition * viewport.height
        color: Theme.textFaint
    }
    Text {
        visible: dock.x > 150
        width: Math.max(0, dock.x - 16)
        anchors.verticalCenter: dock.verticalCenter
        text: rack.editor.solo >= 0 ? "Solo · " + rack.editor.recording.tracks[rack.editor.solo] + " (monitor only)" :
              rack.panel.chosen.label + (rack.panel.plan.audio ? " · " + rack.panel.plan.audio : "")
        font.family: Theme.family
        font.pixelSize: 14
        color: Theme.textDim
        textFormat: Text.PlainText
        elide: Text.ElideRight
    }
    FormaExportDock {
        id: dock
        anchors.bottom: parent.bottom
        anchors.right: parent.right
        width: parent.width > 440 ? 254 : parent.width
        compact: true
        panel: rack.panel
        onRequested: rack.editor.showExport()
    }
}
