import QtQuick
import Zenith

// What can be done to the clips that are picked, all at once: one press
// each. It sits over the foot of the library while any are picked.
Rectangle {
    id: bar
    property int count: 0
    // Whether every picked clip is a favourite: the star then takes it away.
    property bool allFavorite: false
    // Room for the words beside the icons.
    property bool wide: true
    signal favorite()
    signal tag()
    signal move()
    signal copy()
    signal trash()
    signal cleared()

    width: row.implicitWidth + 24
    height: 52
    radius: Theme.radiusLarge
    color: Theme.editorOptIn && !Theme.customBackground ? "#f522222d" : Theme.raised
    border.color: Theme.editorOptIn ? Theme.line : Theme.accent
    enabled: !Theme.editorOptIn || count > 0
    Keys.onEscapePressed: event => { if (Theme.editorOptIn) bar.cleared(); else event.accepted = false }
    opacity: count > 0 ? 1 : 0
    visible: opacity > 0
    Behavior on opacity { NumberAnimation { duration: Theme.quick } }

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
            anchors.verticalCenter: parent.verticalCenter
            rightPadding: 6
            text: bar.count + " selected"
            color: Theme.accent
            font.family: Theme.monoFamily
            font.pixelSize: Theme.editorOptIn ? 14 : Theme.small
            font.letterSpacing: Theme.editorOptIn ? 0 : 1.4
            font.capitalization: Theme.editorOptIn ? Font.MixedCase : Font.AllUppercase
        }
        Act { icon: "star"; label: bar.allFavorite ? "Unfavourite" : "Favourite"; onClicked: bar.favorite() }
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
