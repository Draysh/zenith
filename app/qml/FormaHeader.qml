import QtQuick
import Zenith

Item {
    id: header
    required property string title
    required property string game
    required property real savedAt
    required property real fps
    required property bool favorite
    required property real listening
    required property bool edited
    required property real kept
    readonly property alias clipName: name
    readonly property alias cinemaAction: cinemaButton
    readonly property bool showCinemaLabel: Theme.moonrise && width >= (edited || solo ? 860 : 720)
    // How wide the clip's name and its date are side by side, where its name
    // is the one it was given: the game and the moment.
    readonly property real labelled: Theme.moonrise && savedAt > 0 && automaticTitle(title, game)
        ? Math.ceil(gameSize.advanceWidth + 5) + 18 + Math.ceil(dateSize.advanceWidth) : 0
    TextMetrics { id: gameSize; font.family: Theme.editorial; font.italic: true; font.pixelSize: 29; text: header.game }
    TextMetrics { id: dateSize; font.family: Theme.family; font.pixelSize: 13; text: new Date(header.savedAt * 1000).toLocaleString(Theme.tongue, "d MMM · HH:mm") }
    function automaticTitle(title, game) { return idleLabel.automaticTitle(title, game) }
    readonly property real dragStart: identity.width
    readonly property real dragWidth: Math.max(0, actions.x - dragStart)
    required property bool mixing
    required property bool solo
    signal commands()
    signal clearSolo()
    signal back()
    signal rename(string name)
    signal star()
    signal cinema()
    signal review()
    signal listen(real level)
    signal done()

    Row {
        id: identity
        anchors.verticalCenter: parent.verticalCenter
        spacing: 12
        Item {
            width: Theme.moonrise ? 36 : 100; height: 36
            anchors.verticalCenter: parent.verticalCenter
            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.name: "Back to library"
            Accessible.onPressAction: header.back()
            Keys.onPressed: event => {
                if (event.key !== Qt.Key_Space && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter) return
                event.accepted = true
                if (!event.isAutoRepeat) header.back()
            }
            Item {
                width: 24; height: 36
                FormaSkin { kind: "brand"; active: header.visible && !Theme.moonrise }
            }
            Icon { visible: Theme.moonrise; anchors.centerIn: parent; name: "arrowLeft"; size: 22; color: home.containsMouse ? Theme.accentWords : Theme.text }
            Text {
                visible: !Theme.moonrise
                x: 32; anchors.verticalCenter: parent.verticalCenter
                text: "Zenith"; font.family: Theme.titleFamily; font.pixelSize: Theme.moonrise ? 20 : 22
                font.letterSpacing: Theme.moonrise ? 0.4 : 0
                font.weight: Font.DemiBold; color: home.containsMouse ? Theme.accent : Theme.text
            }
            FocusRing {}
            MouseArea { id: home; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: header.back() }
            Tip { shown: home.containsMouse; text: "Back to library (Esc)" }
        }
        Text { visible: !Theme.moonrise; text: "›"; color: Theme.textDim; font.pixelSize: 18; anchors.verticalCenter: parent.verticalCenter }
        TextInput {
            id: name
            anchors.verticalCenter: parent.verticalCenter
            visible: !header.mixing
            readonly property real reserved: Theme.moonrise ? 180 + (rate.visible ? rate.implicitWidth + 12 : 0) : 320
            width: Math.max(40, Math.min(header.width - actions.width - reserved, Math.max(50, !activeFocus && header.labelled > 0 ? header.labelled : implicitWidth + 4)))
            clip: true
            text: header.title
            readonly property bool shortened: !activeFocus && (contentWidth > width || idleLabel.hasStamp)
            color: shortened ? "transparent" : Theme.text
            ClipNameLabel {
                id: idleLabel
                anchors.fill: parent
                visible: name.shortened
                title: name.text
                game: header.game
                savedAt: header.savedAt
                font: name.font
                elide: Theme.moonrise ? Text.ElideRight : Text.ElideMiddle
            }
            font.family: Theme.moonrise ? Theme.editorial : Theme.titleFamily
            font.italic: Theme.moonrise
            font.weight: Theme.moonrise ? Font.Normal : Font.DemiBold
            font.pixelSize: Theme.moonrise ? 29 : 19
            activeFocusOnTab: true
            Accessible.name: "Clip name"
            selectByMouse: true
            selectionColor: Theme.accent
            selectedTextColor: Theme.accentInk
            onEditingFinished: {
                header.rename(text)
                text = Qt.binding(() => header.title)
                cursorPosition = 0
            }
            Keys.onPressed: event => {
                if (inputMethodComposing) return
                if (event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter && event.key !== Qt.Key_Escape) return
                event.accepted = true
                if (event.isAutoRepeat) return
                if (event.key === Qt.Key_Escape) text = header.title
                header.done()
            }
            FocusRing {}
        }
        Text {
            visible: header.mixing
            anchors.verticalCenter: parent.verticalCenter
            text: "Mixer"; color: Theme.text; font.family: Theme.titleFamily; font.pixelSize: 19
        }
        Text {
            id: rate
            visible: !header.mixing && header.width >= 800
            text: Math.round(header.fps * 100) / 100 + " fps"
            anchors.verticalCenter: parent.verticalCenter
            color: Theme.textDim; font.family: Theme.family; font.pixelSize: 14
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            shell: header.visible; icon: "star"; active: header.favorite
            tip: header.favorite ? "Remove from favourites" : "Add to favourites"
            onClicked: header.star()
        }
    }
    Row {
        id: actions
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: header.width < 900 ? 8 : 14
        IconButton { visible: header.solo; active: true; icon: "solo"; shell: header.visible; tip: "Stop solo monitoring"; onClicked: header.clearSolo() }
        IconButton { shell: header.visible; icon: "keyboard"; tip: "Editor commands (Ctrl+K)"; onClicked: header.commands() }
        Btn {
            visible: header.edited
            forma: header.visible
            text: header.width >= 1060 ? "Preview edit · " + Theme.timecode(header.kept) : "Preview edit"
            tip: "Play the " + Theme.timecode(header.kept) + " edit from the beginning (Enter)"
            onClicked: header.review()
        }
        Btn {
            id: cinemaButton
            visible: header.showCinemaLabel
            width: 126
            icon: "cinema"
            command: true
            text: "Cinema"
            shortcutLabel: "C"
            tip: "Expand the player (C)"
            onClicked: header.cinema()
        }
        IconButton { visible: !header.showCinemaLabel; shell: header.visible; icon: "cinema"; tip: "Cinema (C)"; onClicked: header.cinema() }
        Icon { name: "volume"; pixel: header.visible; size: 16; anchors.verticalCenter: parent.verticalCenter }
        Slider {
            anchors.verticalCenter: parent.verticalCenter
            width: 86; shell: header.visible; modelValue: header.listening * 100
            to: 100; unit: "%"; wheelStep: 1
            Accessible.name: "Playback volume"
            onMoved: v => header.listen(v / 100)
            onReleased: Editor.setListening(header.listening)
        }
        Text {
            visible: header.width >= 1080
            anchors.verticalCenter: parent.verticalCenter
            width: 36
            horizontalAlignment: Text.AlignRight
            color: Theme.textDim
            font.family: Theme.family
            font.pixelSize: 13
            font.features: { "tnum": 1 }
            text: Math.round(header.listening * 100) + "%"
        }
    }
}
