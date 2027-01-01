import QtQuick

// How far back a clip reaches, as a length of satin that ends where the
// key is pressed.
Item {
    id: hero
    property int seconds: 60
    property string key: ""
    readonly property bool minutes: seconds >= 60
    readonly property real share: Math.sqrt(seconds / 600)
    implicitHeight: 258
    Row {
        spacing: 16
        Text {
            id: figure
            text: !hero.minutes ? hero.seconds : hero.seconds % 60 ? Math.floor(hero.seconds / 60) + ":" + String(hero.seconds % 60).padStart(2, "0") : hero.seconds / 60
            leftPadding: 4
            rightPadding: 16
            color: Theme.text
            font.family: Theme.editorial
            font.italic: true
            font.pixelSize: 132
            lineHeight: 0.9
            renderType: Text.NativeRendering
        }
        Text {
            anchors.baseline: figure.baseline
            text: !hero.minutes ? "seconds" : hero.seconds === 60 ? "minute" : "minutes"
            color: Theme.text
            font.family: Theme.family
            font.pixelSize: 26
        }
    }
    Item {
        id: line
        y: 158
        width: parent.width
        height: 54
        readonly property real kept: Math.round((width - 2) * hero.share)
        Rectangle { y: 26; width: parent.width; height: 2; color: Theme.step(0.18) }
        Item {
            anchors.right: parent.right
            width: line.kept
            height: parent.height
            clip: true
            Behavior on width { NumberAnimation { duration: Theme.quiet ? 0 : 240; easing.type: Easing.OutCubic } }
            Rectangle { anchors.fill: parent; color: Qt.darker(Theme.accent, 2.6) }
            MoonriseArt { kind: "satin"; ground: Qt.darker(Theme.accent, 2.6); width: line.width * 1.35; height: 190; x: parent.width - width; y: -98 }
            Rectangle { width: 3; height: parent.height; color: Theme.text }
        }
        Rectangle { anchors.right: parent.right; y: -7; width: 3; height: parent.height + 14; color: Theme.text }
    }
    Text {
        id: now
        anchors.right: parent.right
        y: 226
        text: hero.key ? "You press " + hero.key : "You press the key"
        color: Theme.text
        font.family: Theme.family
        font.pixelSize: 15
    }
    Text {
        x: Math.max(0, Math.min(now.x - width - 20, parent.width - line.kept))
        y: 226
        text: "The clip starts here"
        color: Theme.textDim
        font.family: Theme.family
        font.pixelSize: 15
    }
}
