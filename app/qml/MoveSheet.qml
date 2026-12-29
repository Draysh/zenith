import QtQuick
import Zenith

// Where clips go when they are moved: one of the games there are, or a
// new one by name.
Sheet {
    id: sheet
    property var clips: []
    readonly property int count: clips.length
    property string root: ""
    property string common: ""
    // [{ game, clips }]
    property var games: []
    signal chosen(string game)

    cue: Theme.editorOptIn ? "" : "question"
    title: count === 1 ? "Move the clip to" : "Move " + count + " clips to"

    function parentFolder(clip) {
        return clip.path.replace(/\\/g, "/").replace(/\/[^/]*$/, "")
    }
    function destination(game) { return root + "/" + Library.gameFolderName(game) }
    function current(game) { return Theme.editorOptIn && !!common && common === destination(game) }
    function movingTo(game) {
        if (!Theme.editorOptIn) return clips
        const folder = destination(game)
        return clips.filter(clip => parentFolder(clip) !== folder)
    }
    function ask(selected, shelves) {
        clips = selected
        if (Theme.editorOptIn) {
            root = Library.folder().replace(/\\/g, "/").replace(/\/+$/, "")
            const first = parentFolder(clips[0])
            common = clips.every(clip => parentFolder(clip) === first) ? first : ""
        }
        games = shelves
        if (Theme.editorOptIn) gameList.contentY = 0
        fresh.value = ""
        fresh.text = ""
        show()
    }
    function pick(game) {
        if (game.trim() === "" || current(game.trim())) { return }
        open = false
        chosen(game.trim())
    }

    Flickable {
        width: parent.width
        height: Math.min(list.implicitHeight, 264)
        contentHeight: list.implicitHeight
        id: gameList
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Rectangle {
            parent: gameList
            visible: Theme.editorOptIn && gameList.visibleArea.heightRatio < 1
            width: 3
            height: gameList.visibleArea.heightRatio * gameList.height
            y: gameList.visibleArea.yPosition * gameList.height
            anchors.right: parent.right
            radius: 2
            color: Theme.textFaint
        }
        Column {
            id: list
            width: parent.width - (Theme.editorOptIn ? 8 : 0)
            spacing: 2
            Repeater {
                model: sheet.games
                SideItem {
                    required property var modelData
                    enabled: !sheet.current(modelData.game)
                    opacity: enabled ? 1 : 0.7
                    label: modelData.game
                    // An icon is drawn as curves, which the list's edge
                    // does not cut: it shows only while all of it is inside.
                    icon: y >= gameList.contentY - 11 && y + height <= gameList.contentY + gameList.height + 11 ? "gamepad" : ""
                    cover: modelData.cover || ""
                    count: enabled ? modelData.clips : "Current"
                    onClicked: sheet.pick(modelData.game)
                }
            }
        }
    }
    Row {
        width: parent.width
        spacing: 10
        Field {
            id: fresh
            width: parent.width - move.width - 10 - (cancel.visible ? cancel.width + 10 : 0)
            elideWhenIdle: Theme.editorOptIn
            placeholder: "Or a new game's name"
            onCommitted: words => value = words
            onEntered: sheet.pick(text)
        }
        Btn { id: cancel; visible: Theme.editorOptIn; text: "Cancel"; onClicked: sheet.close() }
        Btn { id: move; primary: true; text: "Move"; enabled: fresh.text.trim() !== "" && !sheet.current(fresh.text.trim()); onClicked: sheet.pick(fresh.text) }
    }
}
