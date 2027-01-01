import QtQuick

Item {
    id: bar
    required property real barWidth
    required property real barX
    required property real barY
    required property int tracks
    required property bool cinema
    required property bool mixing
    required property real position
    required property real duration
    // What is left of the clip, said beside the tools when parts are cut.
    property string kept: ""
    signal mixer()
    Row {
        visible: !bar.cinema
        anchors.verticalCenter: parent.verticalCenter
        spacing: 20
        Text {
            visible: !Theme.moonrise
            text: bar.mixing ? "Mixer" : "Timeline"
            anchors.verticalCenter: parent.verticalCenter
            font.family: Theme.titleFamily
            font.weight: Font.DemiBold
            font.pixelSize: 22
            color: Theme.text
        }
        Btn {
            visible: !bar.mixing
            forma: bar.visible; text: "Mixer"
            tip: "Show all audio tracks (M)"
            icon: "tracks"; width: 102; height: 34
            onClicked: bar.mixer()
        }
        Text {
            visible: Theme.moonrise && !bar.mixing && bar.kept !== "" && bar.barX > 290
            anchors.verticalCenter: parent.verticalCenter
            text: bar.kept
            color: Theme.textDim; font.family: Theme.family; font.pixelSize: 15; font.features: { "tnum": 1 }
        }
        Text {
            visible: bar.mixing
            anchors.verticalCenter: parent.verticalCenter
            text: bar.tracks + (bar.tracks === 1 ? " track" : " tracks")
            color: Theme.textDim; font.family: Theme.family; font.pixelSize: 14
        }
    }
    Item {
        x: bar.barX; y: bar.barY
        width: bar.barWidth; height: 38
        // Keep the timecodes legible through startup, resize or a rejected frame.
        Rectangle {
            anchors.fill: parent
            visible: !capsule.painted
            radius: width > 60 ? height / 2 : 8
            color: Theme.surface
        }
        FormaSkin { id: capsule; kind: "capsule"; active: bar.visible }
        // The middle group is 154, 186 or 274 px as the frame pair returns.
        readonly property real gutter: width < 360 ? 8 : 16
        readonly property real clockWidth: Math.max(0, (width - (width < 360 ? 154 : width < 450 ? 186 : 274)) / 2 - gutter - 2)
        Text {
            width: parent.clockWidth
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: 11
            x: parent.gutter; anchors.verticalCenter: parent.verticalCenter
            text: Theme.timecode(bar.position)
            color: Theme.text; font.weight: Font.DemiBold
            font.family: Theme.family; font.pixelSize: 15; font.features: { "tnum": 1 }
        }
        Text {
            width: parent.clockWidth
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: 11
            horizontalAlignment: Text.AlignRight
            anchors.right: parent.right; anchors.rightMargin: parent.gutter; anchors.verticalCenter: parent.verticalCenter
            text: Theme.timecode(bar.duration)
            color: Theme.textDim; font.family: Theme.family; font.pixelSize: 14; font.features: { "tnum": 1 }
        }
    }
}
