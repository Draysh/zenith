import QtQuick
import Zenith

// What can be done to the clips that are picked, all at once: one press
// each. It sits over the foot of the library while any are picked.
Rectangle {
    id: bar
    property int count: 0
    readonly property alias countText: countLabel
    // Whether every picked clip is a favourite: the star then takes it away.
    property bool allFavorite: false
    readonly property alias compactFavorite: star
    readonly property string favoriteLabel: allFavorite ? "Unfavourite" : "Favourite"
    // Room for the words beside the icons.
    property bool wide: true
    // Whether the picked clips can be played one after another from here.
    property bool recaps: false
    signal recap()
    signal favorite()
    signal tag()
    signal move()
    signal copy()
    signal trash()
    signal cleared()

    width: row.implicitWidth + 24
    height: 52
    radius: Theme.radiusLarge
    color: Theme.moonrise ? Theme.raised : Theme.editorOptIn && !Theme.customBackground ? "#f522222d" : Theme.raised
    border.color: Theme.editorOptIn ? Theme.line : Theme.accent
    enabled: !Theme.editorOptIn || count > 0
    Keys.onEscapePressed: event => { if (Theme.editorOptIn) bar.cleared(); else event.accepted = false }
    opacity: count > 0 ? 1 : 0
    visible: Theme.moonrise ? count > 0 : opacity > 0
    Behavior on opacity { enabled: !Theme.moonrise; NumberAnimation { duration: Theme.quick } }

    // Commit the count and its solid backing together. Only the small
    // accent responds, so the text and click targets never move on entry.
    readonly property bool animateMark: Theme.moonrise && !Theme.quiet && count > 0
    onCountChanged: {
        if (Theme.moonrise && !Theme.quiet && count > 0) confirmCount.restart()
    }
    onAnimateMarkChanged: if (!animateMark) {
        confirmCount.stop()
        mark.scale = 1
    }
    NumberAnimation {
        id: confirmCount
        target: mark
        property: "scale"
        from: 1.65; to: 1
        duration: 155
        easing.type: Easing.OutCubic
    }

    // Clicks on the bar are not clicks on the cards under it.
    MouseArea { anchors.fill: parent; hoverEnabled: true }

    component Act: Btn {
        property string label: ""
        Accessible.name: label
        text: bar.wide ? label : ""
        tip: bar.wide ? "" : label
        implicitHeight: 34
        anchors.verticalCenter: parent.verticalCenter
    }

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 8
        Text {
            id: countLabel
            anchors.verticalCenter: parent.verticalCenter
            leftPadding: Theme.moonrise ? 10 : 0
            rightPadding: Theme.moonrise ? 0 : 6
            Rectangle {
                id: mark
                visible: Theme.moonrise
                x: -3
                anchors.verticalCenter: parent.verticalCenter
                width: 6; height: 6
                color: Theme.accent
            }
            text: bar.count + " selected"
            color: Theme.moonrise ? Theme.tokens.wellInk : Theme.accent
            font.family: Theme.moonrise ? Theme.family : Theme.monoFamily
            font.pixelSize: Theme.editorOptIn ? 14 : Theme.small
            font.letterSpacing: Theme.editorOptIn ? 0 : 1.4
            font.capitalization: Theme.editorOptIn ? Font.MixedCase : Font.AllUppercase
        }
        Act { visible: bar.recaps; icon: "play"; label: "Recap"; onClicked: bar.recap() }
        IconButton {
            id: star
            visible: Theme.moonrise && !bar.wide
            shell: visible
            anchors.verticalCenter: parent.verticalCenter
            implicitWidth: 44
            icon: "star"
            active: bar.allFavorite
            filled: active
            tip: bar.favoriteLabel
            onClicked: bar.favorite()
        }
        Act {
            visible: !star.visible
            icon: "star"
            label: bar.favoriteLabel
            onClicked: bar.favorite()
        }
        Act { icon: "tag"; label: Theme.editorOptIn && bar.count === 1 ? "Details" : "Tag"; onClicked: bar.tag() }
        Act { icon: "move"; label: "Move"; onClicked: bar.move() }
        Act { icon: "copy"; label: Theme.editorOptIn && bar.count === 1 ? "Copy original" : "Copy originals"; onClicked: bar.copy() }
        Act { icon: "trash"; destructive: Theme.editorOptIn; label: "Trash"; onClicked: bar.trash() }
        IconButton {
            shell: Theme.editorOptIn
            anchors.verticalCenter: parent.verticalCenter
            icon: "x"
            tip: "Clear the selection (Esc)"
            onClicked: bar.cleared()
        }
    }
}
