import QtQuick

// What each choice of a setting means, and what a minute of it comes to:
// `rows` of {key, label, words, tag, videoMbps, megabytes}.
Column {
    id: list
    property var rows: []
    property string value: ""
    readonly property real most: rows.reduce((a, r) => Math.max(a, r.megabytes), 1)
    spacing: 7
    Repeater {
        model: list.rows
        Item {
            id: meaning
            required property var modelData
            readonly property bool on: list.value === modelData.key
            readonly property string tag: modelData.tag || ""
            width: list.width
            height: Math.max(meant.y + meant.implicitHeight, 16)
            Text {
                width: 64
                text: meaning.modelData.label
                color: meaning.on ? Theme.accentWords : Theme.textDim
                font.family: Theme.family
                font.pixelSize: Theme.small
                font.weight: Font.DemiBold
            }
            Text {
                id: tagged
                visible: meaning.tag !== ""
                x: 72
                text: meaning.tag
                color: Theme.text
                font.family: Theme.family
                font.pixelSize: Theme.small
                font.weight: Font.DemiBold
            }
            Text {
                id: meant
                x: 72
                y: tagged.visible ? tagged.implicitHeight + 2 : 0
                width: parent.width - 72 - (rate.width + 12) - (meter.visible ? meter.width + 16 : 0)
                text: meaning.modelData.words
                wrapMode: Text.WordWrap
                color: meaning.on ? Theme.text : Theme.textFaint
                font.family: Theme.family
                font.pixelSize: Theme.small
                lineHeight: 1.25
            }
            // Relative disk use for equal recording lengths.
            Rectangle {
                id: meter
                visible: Theme.moonrise && meaning.width >= 780
                anchors.right: rate.left
                anchors.rightMargin: 16
                anchors.verticalCenter: rate.verticalCenter
                width: Math.min(140, parent.width * 0.125)
                height: 5
                radius: 3
                color: Theme.raised
                Rectangle {
                    width: parent.width * Math.min(1, meaning.modelData.megabytes / list.most)
                    height: parent.height
                    radius: 3
                    color: meaning.on ? Theme.accentWords : Theme.textFaint
                    Behavior on color { ColorAnimation { duration: Theme.quick } }
                }
            }
            Text {
                id: rate
                // Keep every bar on a common origin, even across digit changes.
                width: meter.visible ? Math.max(180, implicitWidth) : implicitWidth
                horizontalAlignment: Text.AlignRight
                anchors.right: parent.right
                readonly property string sizePerMinute: Theme.size(meaning.modelData.megabytes * 1024 * 1024)
                text: Theme.liquid
                    ? meaning.modelData.videoMbps.toFixed(1) + " Mbit/s  ·  ~" + sizePerMinute + "/min"
                    : "about " + sizePerMinute + " a minute"
                color: meaning.on ? Theme.text : Theme.textFaint
                font.family: Theme.monoFamily
                font.pixelSize: Theme.small
                font.features: { "tnum": 1 }
            }
        }
    }
}
