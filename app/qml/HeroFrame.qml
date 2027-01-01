import QtQuick
import Zenith

// The size of the recording, shown as sizes are: one frame inside another,
// the chosen one filled with what was last played.
Item {
    id: hero
    // [{ key, label }] as the setting offers them, and the one chosen.
    property var options: []
    property string value: ""
    property int pixelsWide: 0
    property int pixelsHigh: 0
    property int fps: 60
    property real perMinute: 0
    signal chosen(string key)
    implicitHeight: 288

    property string picture: ""
    property var clip: null
    Component.onCompleted: look()
    // The library may still be read as the settings open.
    Connections { target: Library; function onRescanFinished() { if (!hero.clip) { hero.look() } } }
    function look() {
        const sessions = JSON.parse(Library.sessions())
        if (!sessions.length) { return }
        clip = sessions[0].clips[sessions[0].clips.length - 1]
        picture = Media.still(clip.path, clip.seconds)
    }
    Connections {
        target: Media
        function onStillReady(path, file) { if (hero.clip && hero.clip.path === path) { hero.picture = file } }
    }
    readonly property real most: Math.min(width * 0.56, 480)
    function wide(key) { const n = parseInt(key); return n > 0 ? n : 2560 }
    readonly property var frames: options.filter(o => /^\d+x\d+$/.test(o.key)).map(o => o.key).sort((a, b) => wide(b) - wide(a))
    readonly property real scaleOf: most / Math.max(2560, pixelsWide, 1)

    Item {
        id: stage
        width: hero.most
        height: hero.most * 9 / 16
        Rectangle {
            id: filled
            anchors.bottom: parent.bottom
            width: Math.max(120, Math.round((hero.pixelsWide || 2560) * hero.scaleOf))
            height: Math.round(width * (hero.pixelsHigh || 1440) / (hero.pixelsWide || 2560))
            color: Theme.raised
            Behavior on width { NumberAnimation { duration: Theme.quiet ? 0 : 320; easing.type: Easing.OutCubic } }
            clip: true
            Image {
                anchors.fill: parent
                source: hero.picture ? Library.fileUrl(hero.picture) : ""
                asynchronous: true
                fillMode: Image.PreserveAspectCrop
                sourceSize.width: 960
                opacity: status === Image.Ready ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: Theme.quiet ? 0 : 320 } }
            }
        }
        Repeater {
            model: hero.frames
            Rectangle {
                id: frame
                required property string modelData
                readonly property bool on: hero.value === modelData
                anchors.bottom: parent.bottom
                width: Math.round(hero.wide(modelData) * hero.scaleOf)
                height: Math.round(width * 9 / 16)
                color: "transparent"
                border.width: on ? 2 : 1
                border.color: on || press.containsMouse ? Theme.text : Qt.alpha("#FFFFFF", 0.5)
                z: 3000 - hero.wide(modelData)
                Text {
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 7
                    text: hero.options.find(o => o.key === frame.modelData)?.label ?? ""
                    color: "#FFFFFF"
                    style: Text.Outline
                    styleColor: "#99000000"
                    font.family: Theme.family
                    font.pixelSize: 13
                    font.weight: frame.on ? Font.DemiBold : Font.Normal
                }
                MouseArea { id: press; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: hero.chosen(frame.modelData) }
            }
        }
    }
    Column {
        x: hero.most + (hero.width < 700 ? 24 : 48)
        anchors.bottom: stage.bottom
        anchors.bottomMargin: -6
        Row {
            spacing: 4
            Text {
                id: rate
                text: hero.fps
                rightPadding: 12
                color: Theme.text
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: 112
                lineHeight: 0.86
                renderType: Text.NativeRendering
            }
            Text { anchors.baseline: rate.baseline; text: "fps"; color: Theme.text; font.family: Theme.family; font.pixelSize: 24 }
        }
        Text { text: (hero.pixelsWide || "?") + " × " + (hero.pixelsHigh || "?"); color: Theme.text; font.family: Theme.family; font.pixelSize: 19; font.features: { "tnum": 1 } }
        Text { topPadding: 4; text: "About " + Theme.size(hero.perMinute * 1024 * 1024) + " a minute"; color: Theme.textDim; font.family: Theme.family; font.pixelSize: 16; font.features: { "tnum": 1 } }
    }
}
