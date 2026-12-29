import QtQuick

// A framing matte over the contained video. Never rescale the mpv item
// or change its playback state when changing sidebar tools.
Item {
    id: picture
    required property real aspect
    required property string shape
    required property bool grid
    required property bool timecode
    required property real position
    anchors.centerIn: parent
    width: Math.min(parent.width, parent.height * aspect)
    height: Math.min(parent.height, parent.width / aspect)
    readonly property real ratio: shape === "square" ? 1 : shape === "wide" ? 16/9 : aspect
    Item {
        id: frame
        anchors.centerIn: parent
        width: Math.min(picture.width, picture.height * picture.ratio)
        height: Math.min(picture.height, picture.width / picture.ratio)
        Repeater {
            model: picture.grid ? 4 : 0
            Rectangle {
                required property int index
                x: index < 2 ? Math.round((index+1)*frame.width/3) : 0
                y: index >= 2 ? Math.round((index-1)*frame.height/3) : 0
                width: index < 2 ? 1 : frame.width
                height: index < 2 ? frame.height : 1
                color: "#99ffffff"
            }
        }
        Rectangle {
            visible: picture.timecode
            x: 10; y: parent.height - 38; width: stamp.width + 20; height: 28
            radius: 7; color: "#b3000000"
            Text {
                id: stamp
                anchors.centerIn: parent
                text: Theme.timecode(picture.position)
                color: "white"; font.family: Theme.family; font.features: { "tnum": 1 }
            }
        }
        Rectangle {
            visible: picture.shape !== "fit"
            anchors.fill: parent; color: "transparent"; border.color: "#88ffffff"
        }
    }
    Repeater {
        model: picture.shape === "fit" ? 0 : 2
        Rectangle {
            required property int index
            x: index ? picture.width - width : 0
            y: index ? picture.height - height : 0
            width: frame.x > 0 ? frame.x : picture.width
            height: frame.x > 0 ? picture.height : frame.y
            color: "#a0000000"
        }
    }
}
