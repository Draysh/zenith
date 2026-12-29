import QtQuick
import Zenith

Item {
    id: header
    required property string title
    required property real fps
    required property bool favorite
    required property real listening
    required property bool edited
    required property real kept
    readonly property alias clipName: name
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
        anchors.verticalCenter: parent.verticalCenter
        spacing: 12
        Item {
            width: 100; height: 36
            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.name: "Back to library"
            Accessible.onPressAction: header.back()
            Keys.onReturnPressed: header.back()
            Keys.onSpacePressed: header.back()
            Item {
                width: 24; height: 36
                FormaSkin { kind: "brand"; active: header.visible }
            }
            Text {
                x: 32; anchors.verticalCenter: parent.verticalCenter
                text: "Zenith"; font.family: Theme.titleFamily; font.pixelSize: 22
                font.weight: Font.DemiBold; color: home.containsMouse ? Theme.accent : Theme.text
            }
            FocusRing {}
            MouseArea { id: home; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: header.back() }
            Tip { shown: home.containsMouse; text: "Back to library (Esc)" }
        }
        Text { text: "›"; color: Theme.textDim; font.pixelSize: 18; anchors.verticalCenter: parent.verticalCenter }
        TextInput {
            id: name
            anchors.verticalCenter: parent.verticalCenter
            visible: !header.mixing
            width: Math.max(40, Math.min(header.width - actions.width - 320, Math.max(50, implicitWidth + 4)))
            clip: true
            text: header.title
            readonly property bool shortened: !activeFocus && contentWidth > width
            color: shortened ? "transparent" : Theme.text
            Text {
                anchors.fill: parent
                visible: name.shortened
                text: name.text
                textFormat: Text.PlainText
                font: name.font
                elide: Text.ElideMiddle
                color: Theme.text
                Accessible.ignored: true
            }
            font.family: Theme.titleFamily
            font.weight: Font.DemiBold
            font.pixelSize: 19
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
            Keys.onReturnPressed: header.done()
            Keys.onEnterPressed: header.done()
            Keys.onEscapePressed: { text = header.title; header.done() }
            FocusRing {}
        }
        Text {
            visible: header.mixing
            anchors.verticalCenter: parent.verticalCenter
            text: "Mixer"; color: Theme.text; font.family: Theme.titleFamily; font.pixelSize: 19
        }
        Text {
            visible: !header.mixing
            text: Math.round(header.fps * 100) / 100 + " fps"
            anchors.verticalCenter: parent.verticalCenter
            color: Theme.textDim; font.family: Theme.family; font.pixelSize: 14
        }
        IconButton {
            shell: header.visible; icon: "star"; active: header.favorite
            tip: header.favorite ? "Remove from favourites" : "Add to favourites"
            onClicked: header.star()
        }
    }
    Row {
        id: actions
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: 14
        IconButton { visible: header.solo; active: true; icon: "solo"; shell: header.visible; tip: "Stop solo monitoring"; onClicked: header.clearSolo() }
        IconButton { shell: header.visible; icon: "keyboard"; tip: "Editor commands (Ctrl+K)"; onClicked: header.commands() }
        Btn {
            visible: header.edited
            forma: header.visible
            text: header.width >= 1060 ? "Preview edit · " + Theme.timecode(header.kept) : "Preview edit"
            tip: "Play the " + Theme.timecode(header.kept) + " edit from the beginning (Enter)"
            onClicked: header.review()
        }
        IconButton { shell: header.visible; icon: "cinema"; tip: "Cinema (C)"; onClicked: header.cinema() }
        Icon { name: "volume"; pixel: header.visible; size: 16; anchors.verticalCenter: parent.verticalCenter }
        Slider {
            anchors.verticalCenter: parent.verticalCenter
            width: 86; shell: header.visible; value: header.listening; wheelStep: 0.01
            Accessible.name: "Playback volume"
            onMoved: v => header.listen(v)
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
