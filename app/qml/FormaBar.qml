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
    signal mixer()
    Row {
        visible: !bar.cinema
        anchors.verticalCenter: parent.verticalCenter
        spacing: 20
        Text {
            text: bar.mixing ? "Mixer" : "Timeline"
            anchors.verticalCenter: parent.verticalCenter
            font.family: Theme.titleFamily; font.weight: Font.DemiBold; font.pixelSize: 22; color: Theme.text
        }
        Btn {
            visible: !bar.mixing
            forma: bar.visible; text: "Mixer"
            tip: "Show all audio tracks (M)"
            icon: "tracks"; width: 102; height: 34
            onClicked: bar.mixer()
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
        FormaSkin { kind: "capsule"; active: bar.visible }
        Text {
            x: 16; anchors.verticalCenter: parent.verticalCenter
            text: Theme.timecode(bar.position)
            color: Theme.text; font.weight: Font.DemiBold
            font.family: Theme.family; font.pixelSize: 15; font.features: { "tnum": 1 }
        }
        Text {
            anchors.right: parent.right; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
            text: Theme.timecode(bar.duration)
            color: Theme.textDim; font.family: Theme.family; font.pixelSize: 14; font.features: { "tnum": 1 }
        }
    }
}
