import QtQuick
import Zenith

// The games Zenith knows on this computer, as their boxes on a shelf.
Item {
    id: hero
    property var added: []
    signal add()
    property bool every: false
    readonly property var found: JSON.parse(Settings.gamesFound())
    readonly property var names: {
        const all = added.map(g => g.name).concat(found.all || [])
        const list = all.filter((n, i) => all.findIndex(m => m.toLowerCase() === n.toLowerCase()) === i)
            .map(n => ({ name: n, cover: Library.coverOf(n) }))
        // The ones with a picture first; the rest keep their order.
        return list.filter(g => g.cover).concat(list.filter(g => !g.cover))
    }
    readonly property var boxed: names.filter(g => g.cover)
    readonly property var plain: names.filter(g => !g.cover)
    readonly property int across: Math.max(3, Math.floor((width + 12) / 122))
    readonly property real box: (width - 12 * (across - 1)) / across
    readonly property int room: across * (boxed.length >= across ? 2 : 1) - 1
    readonly property int shown: every ? boxed.length : Math.min(boxed.length, boxed.length > room ? room - 1 : room)
    implicitHeight: words.height + 20 + shelf.implicitHeight + (rest.visible ? rest.implicitHeight + 16 : 0)

    Row {
        id: words
        spacing: 14
        Text {
            id: figure
            visible: hero.names.length > 0
            text: hero.names.length
            leftPadding: 2
            rightPadding: 10
            color: Theme.text
            font.family: Theme.editorial
            font.italic: true
            font.pixelSize: 92
            lineHeight: 0.9
            renderType: Text.NativeRendering
        }
        Text {
            y: figure.visible ? figure.baselineOffset - baselineOffset : 0
            text: hero.names.length === 0 ? "No games found yet" : hero.names.length === 1 ? "game found" : "games found"
            color: Theme.text
            font.family: Theme.family
            font.pixelSize: 24
        }
    }
    Flow {
        id: shelf
        anchors.top: words.bottom
        anchors.topMargin: 20
        width: parent.width
        spacing: 12
        Repeater {
            model: hero.boxed.slice(0, hero.shown)
            Rectangle {
                id: card
                required property var modelData
                readonly property string cover: modelData.cover
                width: hero.box
                height: hero.box * 1.5
                color: Theme.surface
                clip: true
                Accessible.role: Accessible.StaticText
                Accessible.name: modelData.name
                Text {
                    visible: !card.cover
                    anchors.fill: parent
                    anchors.margins: 12
                    verticalAlignment: Text.AlignBottom
                    text: card.modelData.name
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    elide: Text.ElideRight
                    maximumLineCount: 5
                    color: Theme.text
                    font.family: Theme.family
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                }
                Image { anchors.fill: parent; source: card.cover ? Library.fileUrl(card.cover) : ""; fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize.height: 400 }
            }
        }
        Item {
            visible: hero.shown < hero.boxed.length
            width: hero.box
            height: hero.box * 1.5
            PlainButton { anchors.centerIn: parent; text: "Show all"; tip: "All " + hero.names.length + " games"; onClicked: hero.every = true }
        }
        KeyButton {
            id: plus
            width: hero.boxed.length ? hero.box : 150
            height: hero.boxed.length ? hero.box * 1.5 : 64
            radius: 0
            color: press.containsMouse ? Theme.raised : "transparent"
            border.color: Theme.step(0.24)
            Behavior on color { ColorAnimation { duration: Theme.quick } }
            onKeyActivated: hero.add()
            Accessible.role: Accessible.Button
            Accessible.name: "Add a game"
            Accessible.onPressAction: hero.add()
            Flow {
                flow: hero.boxed.length ? Flow.TopToBottom : Flow.LeftToRight
                anchors.centerIn: parent
                spacing: 8
                Icon { name: "plus"; size: 24; color: Theme.text }
                Text { text: "Add a game"; color: Theme.text; font.family: Theme.family; font.pixelSize: 15 }
            }
            MouseArea { id: press; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: hero.add() }
            FocusRing {}
        }
    }
    // The ones without a box of their own: by name.
    Flow {
        id: rest
        visible: hero.plain.length > 0
        anchors.top: shelf.bottom
        anchors.topMargin: 16
        width: parent.width
        spacing: 8
        Repeater {
            model: hero.every ? hero.plain : hero.plain.slice(0, 24)
            Rectangle {
                id: chip
                required property var modelData
                width: Math.min(rest.width, name.implicitWidth + 32)
                height: 42
                color: Theme.surface
                Text { id: name; anchors.centerIn: parent; width: Math.min(implicitWidth, rest.width - 32); elide: Text.ElideRight; text: chip.modelData.name; textFormat: Text.PlainText; color: Theme.text; font.family: Theme.family; font.pixelSize: 15 }
            }
        }
        PlainButton { visible: !hero.every && hero.plain.length > 24; text: "Show all"; onClicked: hero.every = true }
    }
}
