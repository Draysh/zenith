import QtQuick

// A titled card of settings.
Column {
    id: group
    property string title: ""
    readonly property bool titleFocused: name.activeFocus
    property bool highlighted: titleFocused
    function focusTitle() { name.forceActiveFocus(Qt.ShortcutFocusReason) }
    default property alias rows: card.data
    // In Moonrise a group is a page of its own. This is what it opens with:
    // a picture of what its settings do.
    property Component opening: null
    property bool paged: false
    readonly property Item picture: face.item
    width: parent ? parent.width : 0
    spacing: paged ? 26 : Theme.liquid ? 9 : 10

    // The group's name, with a rule running on from it to the edge. A card
    // without a name is the card alone.
    Item {
        visible: group.title !== ""
        width: parent.width
        height: name.implicitHeight
        Text {
            id: name
            activeFocusOnTab: activeFocus
            text: group.title
            color: group.highlighted && !group.paged ? (Theme.moonrise ? Theme.accentWords : Theme.accent) : Theme.text
            Behavior on color { ColorAnimation { duration: Theme.quick } }
            font.family: Theme.titleFamily
            font.pixelSize: group.paged ? 30 : Theme.liquid ? 20 : 22
            font.weight: Theme.liquid ? Font.DemiBold : Font.Normal
            font.capitalization: Theme.liquid ? Font.MixedCase : Font.AllUppercase
        }
        Rectangle {
            visible: !Theme.moonrise
            anchors.top: name.bottom
            anchors.topMargin: 2
            width: name.implicitWidth
            height: 2
            radius: 1
            color: Theme.accent
            opacity: group.highlighted ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Theme.quick } }
        }
        Rectangle {
            visible: !Theme.liquid
            anchors.left: name.right
            anchors.leftMargin: 14
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            height: 1
            color: Theme.line
        }
    }
    Loader {
        id: face
        active: group.paged && group.visible && group.opening !== null
        visible: active
        width: parent.width
        sourceComponent: group.opening
    }
    Rectangle {
        width: parent.width
        height: card.implicitHeight
        radius: Theme.radiusLarge
        color: Theme.moonrise ? Theme.surface : Theme.liquid ? Theme.step(0.055) : Theme.surface
        border.color: Theme.moonrise && !Theme.ownLine ? "transparent" : Theme.liquid && !Theme.ownLine ? Theme.step(0.125) : Theme.line
        clip: true
        Column {
            id: card
            width: parent.width
        }
    }
}
