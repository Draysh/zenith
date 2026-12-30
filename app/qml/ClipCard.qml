import QtQuick
import Zenith

// One clip in the library: its picture, as large as the card, which
// scrubs through the clip as the pointer moves across it, and under it
// what it is. The library keeps only as many cards as fit the window and
// hands each a new clip as it scrolls, so a card can be without one.
Item {
    id: card
    readonly property bool forma: Theme.editorOptIn
    // Footage has no predictable luminance. Keep the accent and give it
    // an opaque backing, even if a custom palette uses a very dark accent.
    readonly property bool lightActions: Theme.contrast(Theme.accentWords, "#121113") < 3
    readonly property color videoSurface: lightActions ? "#fff8ef" : "#121113"
    readonly property color videoInk: lightActions ? "#121113" : "#fff8ef"
    readonly property real fraction: Math.min(1, Math.max(0, area.mouseX / Math.max(1, area.width)))
    property var entry: null
    // Picked, as one of the clips the next action is for.
    property bool selected: false
    // Some clip is picked: every card shows where to pick it.
    property bool selecting: false
    // Actions on a selected card target the entire selection.
    property int batchCount: 0
    property bool batchFavorite: false
    // The keyboard is on this card.
    property bool current: false
    // How far the card's top is above the top edge of the list it scrolls
    // in. Icons are drawn as curves, which that edge does not cut, so each
    // is put away once it is past the edge and behind the bar above it.
    property real above: 0
    property real viewportTop: 0
    // Pressed, with the keys held (`Qt.ControlModifier`, `Qt.ShiftModifier`).
    signal pressed(int modifiers)
    signal picked()
    signal favoriteToggled()
    signal copied()
    signal trashed()
    signal detailsAsked()

    readonly property var nothing: ({ id: -1, path: "", game: "", title: "", savedAt: 0, seconds: 0, bytes: 0, favorite: false, trimmed: false, tags: [], notes: "" })
    readonly property var clip: entry || nothing
    readonly property int strip: 12
    property string thumb: ""
    property string film: ""
    // The file the picture was last asked for.
    property string asked: ""
    property var askedId: null
    readonly property bool hovered: forma ? cardHover.hovered : area.containsMouse || actions.hovered || tick.hovered
    readonly property bool previewing: hovered && (!forma || (!actions.hovered && !tick.hovered && !selecting))

    Accessible.role: Accessible.Button
    readonly property string editLabel: clip.previous ? "Review edits" : clip.audioEdited ? (clip.trimmed ? "Trim + audio" : "Audio edited")
                                                         : clip.trimmed ? "Trimmed" : clip.edited ? "Edited" : ""
    Accessible.name: clip.title + ", " + clip.game + ", " + Theme.duration(clip.seconds)
                     + (editLabel ? ", " + editLabel : "") + (selected ? ", selected" : "")
    Accessible.description: Theme.day(clip.savedAt) + " " + Theme.clock(clip.savedAt) + ", " + Theme.size(clip.bytes)
    Accessible.onPressAction: card.pressed(0)

    implicitHeight: picture.height + 54

    // The card is headed by the clip's name, with its game under it. A
    // clip nobody named is called after its game and the time it was
    // saved: for a name it has that time, the way one would say it, and
    // not the game twice.
    readonly property bool named: !(clip.title.indexOf(clip.game) === 0 && /\d{4}-\d{2}-\d{2} \d{2}-\d{2}-\d{2}( \(\d+\))?$/.test(clip.title))
    readonly property string heading: named ? clip.title : Theme.day(clip.savedAt) + " " + Theme.clock(clip.savedAt)
    // The game's cover, where it has one: shown small beside its name.
    property string cover: ""

    // The picture is asked for when the card gets a clip. The clip it had
    // is not waited for any more: only cards in view keep ffmpeg busy.
    function load() {
        if (clip.path === asked && clip.id === askedId) { return }
        if (asked !== "" && thumb === "") { Media.thumbnailUnwanted(asked) }
        asked = clip.path
        askedId = clip.id
        film = ""
        thumb = asked === "" ? "" : Media.thumbnail(clip.path, clip.seconds)
    }
    // When `clip` changes, not `entry`: by then it is the new clip that
    // `load` reads, never the one the card had.
    onClipChanged: load()
    Component.onCompleted: load()
    Component.onDestruction: if (asked !== "" && thumb === "") { Media.thumbnailUnwanted(asked) }
    onPreviewingChanged: if (!forma && previewing && film === "" && asked !== "") { film = Media.filmstrip(clip.path, clip.seconds, strip) }

    Connections {
        target: Media
        function onThumbnailReady(path, file) { if (path === card.asked) { card.thumb = file } }
        function onFilmstripReady(path, count, file) { if (!card.forma && path === card.asked && count === card.strip) { card.film = file } }
    }

    component CardAction: IconButton {
        id: act
        activeFocusOnTab: false
        externalPaint: glyph.painted
        tint: Theme.moonrise ? (active ? Theme.accentWords : card.videoInk)
                             : active ? Theme.accent : Theme.textDim
        hoverInk: Theme.moonrise ? card.videoInk : Theme.text
        FormaSkin {
            id: glyph
            active: Theme.editorOptIn && act.visible
            kind: act.icon === "star" ? "favorite" : "cardIcon"
            model: ({ icon: act.icon, selected: act.active, lightActions: card.lightActions })
            over: act.formaHover ? 1 : 0
            down: act.formaPressed ? 1 : 0
        }
    }

    Rectangle {
        id: picture
        HoverHandler { id: cardHover; enabled: card.forma }
        width: parent.width
        radius: card.forma ? 13 : Theme.radius
        height: Math.round(width * 9 / 16)
        color: Theme.moonrise ? Theme.bg : card.forma ? "#090910" : Theme.surface
        clip: true

        Icon {
            anchors.centerIn: parent
            visible: still.status !== Image.Ready && card.above < picture.height / 2 + 30
            name: "film"
            pixel: card.forma
            size: 28
            color: Theme.line
        }

        Image {
            id: still
            anchors.fill: parent
            anchors.margins: 1
            source: Library.fileUrl(card.thumb)
            fillMode: card.forma ? Image.PreserveAspectFit : Image.PreserveAspectCrop
            asynchronous: true
            sourceSize.width: 640
            opacity: status === Image.Ready ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Theme.smooth } }
        }

        CardPreview {
            id: hoverPreview
            anchors.fill: parent
            anchors.margins: 1
            path: card.forma && card.previewing ? card.asked : ""
            clipId: card.clip.id
            seconds: card.clip.seconds
            fraction: card.fraction
        }

        // Classic cards keep their compact horizontal filmstrip.
        Item {
            anchors.centerIn: parent
            width: parent.width - 2
            height: parent.height - 2
            clip: true
            visible: card.previewing && frames.status === Image.Ready
            Image {
                id: frames
                source: Library.fileUrl(card.film)
                asynchronous: true
                height: parent.height
                width: parent.width * card.strip
                fillMode: Image.Stretch
                x: -Math.min(card.strip - 1, Math.max(0, Math.floor(area.mouseX / Math.max(1, area.width) * card.strip))) * parent.width
            }
            Rectangle {
                anchors.bottom: parent.bottom
                visible: !card.forma
                height: 3
                width: Math.max(0, Math.min(parent.width, area.mouseX))
                color: Theme.action
            }
        }

        // Clip the opposite edge of each ring outside the picture. Sampling the
        // backdrop per edge avoids a shader or extra video texture for every card.
        Repeater {
            model: card.forma ? 2 : 0
            Rectangle {
                required property int index
                readonly property real edge: card.viewportTop - card.above + (index ? picture.height - 4 : 4)
                x: -14
                y: index ? -42 : -14
                width: picture.width + 28
                height: picture.height + 56
                radius: picture.radius + 14
                color: "transparent"
                border.width: 14
                border.color: visible ? Theme.backdropAt(Math.max(0, Math.min(1, edge / Math.max(1, card.Window.height)))) : Theme.bg
            }
        }
        Item {
            visible: hoverPreview.ready
            anchors.bottom: parent.bottom
            anchors.horizontalCenter: parent.horizontalCenter
            width: parent.width - 16
            height: 10
            FormaSkin { kind: "cardProgress"; active: parent.visible; model: ({fraction: card.fraction}) }
        }
        Rectangle {
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: 8
            width: length.implicitWidth + 12
            height: 22
            radius: card.forma ? 6 : 2
            color: "#E6000000"
            Text {
                id: length
                anchors.centerIn: parent
                text: hoverPreview.ready ? Theme.timecode(card.fraction * card.clip.seconds) : Theme.duration(card.clip.seconds)
                color: "#EEF4F6"
                font.family: Theme.monoFamily
                font.pixelSize: Theme.small
            }
        }

        // Audio-only changes matter when sharing the original too.
        Rectangle {
            visible: card.editLabel !== ""
            z: card.clip.previous ? 1 : 0
            MouseArea {
                anchors.fill: parent
                enabled: !!card.clip.previous
                cursorShape: Qt.PointingHandCursor
                onClicked: card.detailsAsked()
            }
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            anchors.margins: 8
            width: trimmedLabel.implicitWidth + 12
            height: 22
            radius: card.forma ? 6 : 2
            color: Theme.accent
            Text {
                id: trimmedLabel
                anchors.centerIn: parent
                text: card.editLabel
                color: Theme.accentInk
                font.family: Theme.monoFamily
                font.pixelSize: card.forma ? 12 : 11
                font.letterSpacing: card.forma ? 0 : 1.2
                font.capitalization: card.forma ? Font.MixedCase : Font.AllUppercase
            }
        }

        MouseArea {
            id: area
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: mouse => card.pressed(mouse.modifiers)
        }

        // Where a clip is picked without holding a key: a box in the
        // corner, there when the pointer is on the card or clips are being
        // picked, and filled in when this one is.
        Rectangle {
            id: tick
            readonly property bool hovered: tickArea.containsMouse
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.margins: 8
            anchors.topMargin: card.forma ? 13 : 8
            width: 26
            height: 26
            radius: card.forma ? 6 : 2
            color: pickFace.painted ? "transparent" : card.selected ? Theme.accent : "#E606090B"
            FormaSkin {
                id: pickFace
                kind: "pick"
                active: card.forma && tick.visible && tick.opacity > 0
                model: ({ selected: card.selected })
                over: tickArea.containsMouse ? 1 : 0
                down: tickArea.pressed ? 1 : 0
            }
            border.width: pickFace.painted || card.selected ? 0 : 2
            border.color: tickArea.containsMouse ? Theme.action : Theme.textDim
            opacity: card.hovered || card.selected || card.selecting || card.current ? 1 : 0
            // The first click can arrive before the first hover frame.
            // Keep the hit target ready while fading the graphic.
            visible: (card.forma || opacity > 0) && card.above < 60
            Accessible.role: card.forma ? Accessible.CheckBox : Accessible.NoRole
            Accessible.checkable: card.forma
            Accessible.checked: card.selected
            Accessible.name: "Select " + card.heading
            Accessible.onToggleAction: card.picked()
            Accessible.onPressAction: card.picked()
            Behavior on opacity { enabled: !Theme.moonrise; NumberAnimation { duration: Theme.quick } }
            Icon {
                anchors.centerIn: parent
                visible: !pickFace.painted && card.selected
                name: "check"
                size: 18
                color: Theme.accentInk
            }
            MouseArea {
                id: tickArea
                anchors.fill: parent
                anchors.margins: -4
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: card.picked()
            }
            Tip { shown: tickArea.containsMouse; text: card.selected ? (card.forma ? "Deselect" : "Leave out") : "Select" }
        }

        Rectangle {
            id: actions
            readonly property bool hovered: rowHover.hovered
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 8
            width: buttons.implicitWidth + 6
            height: 36
            radius: Theme.radius
            color: Theme.moonrise ? card.videoSurface : card.forma ? "#df14141e" : "#E606090B"
            opacity: card.hovered || card.clip.favorite ? 1 : 0
            visible: opacity > 0 && card.above < 60
            enabled: !card.forma || card.hovered || card.clip.favorite
            // The first hover frame can cover bright footage. Keep this
            // backing solid, with hover and press feedback inside each glyph.
            Behavior on opacity { enabled: !Theme.moonrise; NumberAnimation { duration: Theme.quick } }
            Row {
                id: buttons
                // The star stays put as the other actions appear beside it.
                layoutDirection: card.forma ? Qt.RightToLeft : Qt.LeftToRight
                anchors.centerIn: parent
                HoverHandler { id: rowHover }
                // The keyboard reaches these through the library's keys
                // (F, E, Ctrl+C, Delete), not one card at a time with Tab.
                CardAction {
                    icon: "star"
                    filled: card.clip.favorite
                    active: card.clip.favorite
                    tip: card.batchCount > 1 ? (card.batchFavorite ? "Unfavourite " : "Favourite ") + card.batchCount + " selected clips"
                         : card.clip.favorite ? "Remove from favourites" : "Favourite"
                    implicitWidth: 30
                    implicitHeight: 30
                    onClicked: card.favoriteToggled()
                }
                CardAction {
                    visible: card.hovered
                    icon: "tag"
                    tip: card.batchCount > 1 ? "Add tags to " + card.batchCount + " selected clips"
                         : card.clip.previous ? "Review previous edits and details" : "Name, tags and notes"
                    implicitWidth: 30
                    implicitHeight: 30
                    onClicked: card.detailsAsked()
                }
                CardAction {
                    visible: card.hovered
                    icon: "copy"
                    tip: (card.batchCount > 1 ? "Copy " + card.batchCount + " selected originals" : "Copy the original")
                         + ", including removed footage and original audio"
                    implicitWidth: 30
                    implicitHeight: 30
                    onClicked: card.copied()
                }
                CardAction {
                    visible: card.hovered
                    icon: "trash"
                    tip: card.batchCount > 1 ? "Move " + card.batchCount + " selected clips to the trash" : "Move to the trash"
                    implicitWidth: 30
                    implicitHeight: 30
                    onClicked: card.trashed()
                }
            }
        }
    }

    // Picked: outlined in the colour of what is chosen. Under the pointer
    // or the keyboard: in the colour of what can be done.
    Rectangle {
        anchors.fill: picture
        anchors.margins: -3
        radius: picture.radius + 3
        color: "transparent"
        border.width: card.forma && !card.selected && !card.current ? 1 : 2
        border.color: card.forma ? (card.selected ? Theme.accent : card.current ? Theme.text : Theme.textDim)
                                : card.current || card.hovered ? Theme.action : Theme.accent
        opacity: card.current || card.selected ? 1 : card.hovered ? (card.forma ? 0.6 : 1) : 0
        Behavior on opacity { NumberAnimation { duration: Theme.quick } }
    }

    Text {
        id: title
        anchors.top: picture.bottom
        anchors.topMargin: 8
        width: parent.width - (stamp.visible ? stamp.implicitWidth + 8 : 0)
        text: stamp.visible ? Theme.day(card.clip.savedAt) : card.heading
        textFormat: Text.PlainText
        color: Theme.moonrise && card.selected ? Theme.accentWords : Theme.text
        elide: Text.ElideRight
        font.family: Theme.titleFamily
        font.pixelSize: card.forma ? (card.width >= 300 ? 17 : 16) : 20
        font.weight: card.forma ? Font.DemiBold : Font.Normal
        font.capitalization: card.forma ? Font.MixedCase : Font.AllUppercase
    }
    Text {
        id: stamp
        anchors.right: parent.right
        anchors.baseline: title.baseline
        visible: Theme.moonrise && !card.named && card.width >= 190
        text: Theme.clock(card.clip.savedAt)
        font.family: Theme.family
        font.pixelSize: 13
        font.features: { "tnum": 1 }
        color: card.hovered ? Theme.accentWords : Theme.textDim
        Behavior on color { ColorAnimation { duration: Theme.quick } }
    }
    // The game: its cover, or a gamepad for one without, then its name.
    Item {
        id: mark
        anchors.left: parent.left
        anchors.verticalCenter: facts.verticalCenter
        width: 13
        height: 17
        // Icons are curves, which the list's top edge does not cut.
        visible: card.above < picture.height + 40
        Icon {
            anchors.centerIn: parent
            visible: card.cover === ""
            name: "gamepad"
            pixel: card.forma
            size: 13
            color: Theme.textFaint
        }
        Rectangle {
            visible: card.cover !== ""
            anchors.fill: parent
            radius: card.forma ? 6 : 2
            color: Theme.surface
            clip: true
            Image {
                anchors.fill: parent
                source: Library.fileUrl(card.cover)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                sourceSize.height: 40
            }
        }
    }
    Text {
        id: facts
        anchors.top: title.bottom
        anchors.topMargin: 2
        anchors.left: mark.right
        anchors.leftMargin: 6
        width: Math.max(0, parent.width - mark.width - 6 - (tags.visible ? tags.width + 10 : 0)
                        - (sizeLabel.visible ? sizeLabel.width + 8 : 0))
        // The day and time are the heading of a clip without a name.
        textFormat: Text.PlainText
        text: card.clip.game + (card.named ? "  " + Theme.day(card.clip.savedAt) + " " + Theme.clock(card.clip.savedAt) : "") + (Theme.moonrise ? "" : "  " + Theme.size(card.clip.bytes))
        color: Theme.textFaint
        elide: Text.ElideRight
        font.family: Theme.monoFamily
        font.pixelSize: card.forma ? (card.width >= 300 ? 13 : 12) : 11
        font.letterSpacing: card.forma ? 0 : 0.6
        font.capitalization: card.forma ? Font.MixedCase : Font.AllUppercase
    }
    Text {
        id: sizeLabel
        visible: Theme.moonrise
        anchors.right: parent.right
        anchors.rightMargin: tags.visible ? tags.width + 10 : 0
        anchors.baseline: facts.baseline
        text: Theme.size(card.clip.bytes)
        font: facts.font
        color: Theme.textFaint
        Accessible.ignored: true
    }
    // Its tags, at the end of the same line.
    Text {
        id: tags
        visible: card.clip.tags.length > 0
        anchors.right: parent.right
        anchors.baseline: facts.baseline
        width: Math.max(0, Math.min(implicitWidth, parent.width * 0.5,
                        Theme.moonrise ? parent.width - sizeLabel.width - 86 : parent.width))
        text: card.clip.tags.map(t => "#" + t).join(" ")
        textFormat: Text.PlainText
        color: Theme.accentWords
        elide: Text.ElideRight
        font.family: Theme.monoFamily
        font.pixelSize: card.forma ? (card.width >= 300 ? 13 : 12) : 11
        font.letterSpacing: card.forma ? 0 : 0.6
    }
}
