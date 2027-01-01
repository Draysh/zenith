import QtQuick

// The tracks of a clip as ribbons of sound: what is recorded is satin, what
// is not is a thread. An illustration of the settings, not a level meter.
Item {
    id: hero
    // [{ label, note, on, gain }]
    property var lanes: []
    // Each lane's volume as the large figure, for the page that sets them.
    property bool figures: false
    implicitHeight: lanes.length * rowHeight
    readonly property int rowHeight: figures ? 96 : 82
    readonly property real gutter: figures ? 190 : Math.min(230, width * 0.32)

    // A shape of speech or play for each lane: the same one every time.
    function shape(seed) {
        const out = []
        let s = seed * 7919 + 13
        const rand = () => (s = (s * 1103515245 + 12345) % 2147483648) / 2147483648
        for (let i = 0; i < 420; ++i) {
            const t = i / 420
            // Play goes on; people speak, and stop.
            const spoken = seed === 1 ? [[0.04, 0.2], [0.27, 0.34], [0.5, 0.72], [0.9, 0.99]] : [[0.18, 0.29], [0.38, 0.47], [0.76, 0.9]]
            const said = spoken.find(([a, b]) => t >= a && t <= b)
            const swell = seed === 0 ? 0.42 + 0.34 * Math.sin(t * 9 + 1) * Math.sin(t * 23)
                : said ? Math.sin(Math.PI * (t - said[0]) / (said[1] - said[0])) ** 0.5 * (0.5 + 0.28 * Math.sin(t * 90 + seed)) : 0
            out.push(Math.max(0.0004, Math.pow(Math.max(0, swell), 2) * (0.5 + 0.5 * rand())))
        }
        return out
    }
    Repeater {
        model: hero.lanes.length
        Item {
            id: lane
            required property int index
            readonly property var it: hero.lanes[index] || {}
            y: index * hero.rowHeight
            width: hero.width
            height: hero.rowHeight
            Column {
                visible: !hero.figures
                anchors.verticalCenter: parent.verticalCenter
                width: hero.gutter - 20
                Text { width: parent.width; text: lane.it.label || ""; color: lane.it.on ? Theme.text : Theme.textFaint; font.family: Theme.family; font.pixelSize: 21; font.weight: Font.DemiBold; elide: Text.ElideRight }
                Text { width: parent.width; text: lane.it.on ? lane.it.note || "" : "Not recorded"; color: Theme.textDim; font.family: Theme.family; font.pixelSize: 14; elide: Text.ElideRight }
            }
            Text {
                visible: hero.figures
                x: 2
                text: lane.it.label || ""
                color: Theme.textDim
                font.family: Theme.family
                font.pixelSize: 14
            }
            Row {
                visible: hero.figures
                y: 18
                spacing: 2
                Text {
                    id: figure
                    text: Math.round((lane.it.gain ?? 1) * 100)
                    color: Theme.text
                    font.family: Theme.family
                    font.pixelSize: 46
                    font.features: { "tnum": 1 }
                }
                Text { anchors.baseline: figure.baseline; text: "%"; color: Theme.textDim; font.family: Theme.family; font.pixelSize: 18 }
            }
            Waveform {
                x: hero.gutter
                width: parent.width - x
                height: parent.height - 14
                anchors.verticalCenter: parent.verticalCenter
                peaks: hero.shape(lane.index)
                tint: Theme.accent
                gain: lane.it.on === false ? 0 : Math.min(1.4, (lane.it.gain ?? 1)) * 1.05
                spans: lane.it.on === false ? [] : [[0, width]]
            }
        }
    }
}
