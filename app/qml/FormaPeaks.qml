import QtQuick

// Largest cached channel peak near the playhead, after per-track gains.
// Peaks have no phase information, so this cannot measure the summed mix.
Item {
    id: meter
    required property real level
    property string label: "Track peak"
    property bool compact: false
    readonly property real db: level > 0 ? 20 * Math.log10(level) : -Infinity
    readonly property real fraction: Math.min(1, Math.max(0, 1 + db / 60))
    Accessible.role: Accessible.StaticText
    Accessible.name: label + " estimate " + reading.text
    Text {
        visible: !meter.compact
        text: meter.label
        color: Theme.textDim
        font.family: Theme.family
        font.pixelSize: 13
    }
    Text {
        visible: !meter.compact
        id: reading
        anchors.right: parent.right
        text: meter.level < 0 ? "—" : (meter.level > 0 ? meter.db.toFixed(1) : "−∞") + " dBFS"
        color: meter.level > 1 ? Theme.record : Theme.textDim
        font.family: Theme.family
        font.pixelSize: 13
        font.features: { "tnum": 1 }
    }
    Row {
        anchors.bottom: parent.bottom
        spacing: 3
        Repeater {
            model: Math.min(64, Math.max(1, Math.floor(meter.width / 8)))
            Rectangle {
                required property int index
                width: (meter.width + 3) / cells.count - 3
                height: meter.compact ? 5 : 13
                radius: 1.5
                color: index >= meter.fraction * cells.count ? Theme.line :
                       meter.level > 1 && index === cells.count-1 ? Theme.record :
                       Theme.moonrise && index < cells.count * 0.90 ? Theme.text : Theme.accent
            }
            id: cells
        }
    }
    HoverHandler { id: hover }
    Tip { shown: hover.hovered; text: "Estimated from track waveforms after gain, before mixing and playback volume" }
}
