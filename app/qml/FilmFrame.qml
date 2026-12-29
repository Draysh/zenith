import QtQuick
import Zenith

// Share the decoded strip, clipping a single sample to each visible slot.
Item {
    id: tile
    required property string file
    required property int count
    required property int cell
    required property real aspect
    property bool fit: false
    readonly property bool ready: sample.status === Image.Ready
    Item {
        anchors.centerIn: parent
        width: tile.fit ? Math.min(tile.width, tile.height * tile.aspect) : tile.width
        height: tile.fit ? Math.min(tile.height, tile.width / tile.aspect) : tile.height
        clip: true
        Image {
            id: sample
            readonly property real step: Math.max(parent.width, parent.height * tile.aspect)
            width: step * Math.max(1, tile.count)
            height: step / tile.aspect
            x: (parent.width - step) / 2 - step * tile.cell
            y: (parent.height - height) / 2
            source: tile.file ? Library.fileUrl(tile.file) : ""
            sourceSize.width: 16384
            asynchronous: true
        }
    }
}
