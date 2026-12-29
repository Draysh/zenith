import QtQuick
import Zenith

// Only the hovered card holds a decoded sheet. Rebinding a recycled card
// cancels its pending request and clears the old picture before the next one.
Item {
    id: preview
    required property string path
    required property var clipId
    required property real seconds
    required property real fraction
    readonly property bool ready: frames.status === Image.Ready && requested !== ""
    readonly property string wanted: visible ? path : ""
    property string requested: ""
    property string file: ""

    function release() {
        if (requested && !file) Media.cardPreviewUnwanted(requested)
        requested = ""
        file = ""
    }
    function reload() {
        dwell.stop()
        release()
        if (wanted) dwell.start()
    }
    onWantedChanged: reload()
    onClipIdChanged: if (wanted) reload()
    Component.onDestruction: release()
    Timer {
        id: dwell
        interval: 90
        onTriggered: {
            if (!preview.wanted) return
            preview.requested = preview.wanted
            preview.file = Media.cardPreview(preview.requested, preview.seconds)
        }
    }
    Connections {
        target: Media
        enabled: !!preview.requested
        function onCardPreviewReady(path, file) {
            if (path === preview.requested) preview.file = file
        }
    }

    // One 4×3 texture, clipped to one frame. Scrubbing only moves it.
    Item {
        anchors.centerIn: parent
        visible: preview.ready
        readonly property real ratio: 3 * frames.sourceSize.width / Math.max(1, 4 * frames.sourceSize.height)
        width: Math.min(preview.width, preview.height * ratio)
        height: Math.min(preview.height, preview.width / Math.max(0.01, ratio))
        clip: true
        Image {
            id: frames
            readonly property int tile: Math.min(11, Math.max(0, Math.floor(preview.fraction * 12)))
            source: preview.file ? Library.fileUrl(preview.file) : ""
            asynchronous: true
            cache: false
            width: parent.width * 4
            height: parent.height * 3
            x: -(tile % 4) * parent.width
            y: -Math.floor(tile / 4) * parent.height
        }
    }
}
