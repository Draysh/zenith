import QtQuick
import Zenith

// The clip library: where to look on the left, the clips on the right,
// grouped by game or by the day they were saved. Clips are picked one or
// many (the box on a card, Ctrl or Shift and a click, or the keyboard) and
// what is done next is done to all of them.
Item {
    id: page
    readonly property bool forma: Theme.editorOptIn
    signal openClip(var clip)
    signal settingsWanted()
    signal gameSettingsWanted()
    signal say(string message)
    // Clips went to the trash and can still be brought back: `undoTrash`
    // does that, `finishTrash` lets them go.
    signal offerUndo(string message)
    // Ctrl+Z was pressed.
    signal undoAsked()

    // "", "★" for favourites, or a game's name.
    property string place: ""
    // Only clips with this tag, in every game.
    property string tag: ""
    // In Moonrise the whole library is one page: the last session on top of
    // it, and one row of filters that can be used together.
    readonly property bool whole: Theme.moonrise
    property bool onlyFavorites: false
    property var sessions: []
    readonly property bool pictured: !!lastSession && lastSession.pictured
    signal recapWanted(var session)
    // The window's bar lies over the top of the page.
    property real topInset: 0
    readonly property bool narrowed: place !== "" || tag !== "" || onlyFavorites || search.text !== ""
    readonly property bool coverShown: whole && !readProblem && sessions.length > 0 && !narrowed
    readonly property real coverFull: Math.round(Math.max(330, Math.min(980, height * 0.54)))
    property real coverOpen: coverShown ? 1 : 0
    // The folder has been looked through once (or is taking its time about
    // it): only now is an empty library said to be empty. What the window
    // opens with is in its place at once; later changes are seen to move.
    property bool looked: false
    property bool settled: false
    Connections { target: Library; function onRescanFinished() { page.looked = true; calm.restart() } }
    Timer { interval: 4000; running: page.whole && !page.looked; onTriggered: { page.looked = true; calm.restart() } }
    Timer { id: calm; interval: 700; onTriggered: page.settled = true }
    property bool hold: false
    Behavior on coverOpen { enabled: page.settled && !page.hold && !bar.away && page.visible && !Theme.quiet; NumberAnimation { duration: 320; easing.type: Easing.OutCubic } }
    readonly property real coverHeight: whole ? topInset + Math.max(0, coverFull - topInset) * coverOpen : 0
    onCoverHeightChanged: { for (const m of [gamePick, tagPick, order]) { if (m.open) { Qt.callLater(m.place) } } }
    readonly property real edge: !whole ? 28 : width < 1080 ? 28 : 40
    function showEverything() { tag = ""; place = ""; onlyFavorites = false; search.text = "" }
    // A flat listing keeps sparse libraries usable when only one clip was saved per day.
    property string grouping: forma ? "recent" : "day"
    property string sort: "newest"
    property var shelves: []
    // Each game's cover, by the game's name, for the cards.
    readonly property var covers: { const found = {}; for (const s of shelves) { if (s.cover) { found[s.game] = s.cover } } return found }
    property var tags: []
    // The clips listed, in the order they are shown.
    property var clips: []
    // What the recorder says, for an empty library to tell what is next:
    // the key, how far back a clip reaches, whether it runs at all.
    property var recorder: ({ running: true, state: "polling" })
    Connections {
        target: Recorder
        function onStatusReady(status) { page.recorder = JSON.parse(status) }
    }
    // The games Zenith finds by itself, asked once, when there are no clips.
    property var games: ({count: 0})
    // The first clip is shown where to go next, once.
    property bool firstClipHint: !Settings.hintSeen("first-clip")
    // The rows of the grid: up to `columns` clips each, the first of a
    // group under its heading.
    property var rows: []
    property int total: 0
    // The shelves as they were last read, to tell when the library changed.
    property string shelvesText: ""
    property var version: -1

    // The picked clips, by id.
    property var picked: ({})
    property int pickedCount: 0
    // The card the keyboard is on, and the one a Shift range starts from.
    property int current: -1
    property int anchor: -1
    // The keyboard is being used on the cards, so its place is shown.
    property bool byKeys: false
    // More clips than this are not sent to the trash without asking.
    readonly property int manyClips: 20
    // The room the selection bar takes at the foot, for the window's toast.
    readonly property int lift: pickedCount > 0 ? 64 : 0

    // For `--scrolltest`: how long the last listing took, and how many
    // cards have been made since the window opened.
    property alias scroller: grid
    property alias detailsDialog: detailsSheet
    property alias copyDialog: originalCopy
    property alias moveDialog: moveSheet
    property alias selectionBar: selection
    // For `--librarytest`: what is typed in the search, and a way out of
    // whichever sheet is open.
    property alias searchText: search.text
    function closeSheets() { detailsSheet.close(); moveSheet.close(); sure.close(); originalCopy.close() }
    property int cardsMade: 0
    property real listMs: 0
    property real drawMs: 0

    readonly property var sorts: [
        { name: "newest", label: "Newest first" },
        { name: "oldest", label: "Oldest first" },
        { name: "longest", label: "Longest first" },
        { name: "shortest", label: "Shortest first" },
        { name: "largest", label: "Largest first" },
        { name: "smallest", label: "Smallest first" }
    ]

    // Read the library again. `listOnly` leaves the games' shelves as they
    // are, for when only what is listed changed (a search, another place).
    // What an empty library says: the key, how far back a clip reaches,
    // where games come from, and that videos can be brought in.
    function firstWords(status) {
        const key = status.hotkey || ""
        const secs = status.bufferSecs || 0
        const back = secs === 60 ? "minute" : secs > 0 && secs % 60 === 0 ? secs / 60 + " minutes" : secs > 0 ? secs + " seconds" : "moments"
        const lines = []
        const waiting = ["polling", "consent", "checking", "waiting", "starting", "stopping", "unavailable"].includes(status.state)
        if (waiting) {
            lines.push(status.detail || "Checking the recorder. No replay is available yet.")
            if (status.state === "consent") { lines.push("In Settings, choose “Show the welcome” to finish setup.") }
        } else if (!status.running) {
            lines.push("The recorder is not running, so nothing is being kept.")
        } else if (status.state === "failed") {
            lines.push("Capture failed. Check Settings before trying to save.")
        } else if (status.forced === false) {
            lines.push("Capture is turned off.")
        } else if (status.state === "restarting") {
            lines.push("Restarting capture. Wait for the buffer to start.")
        } else if (status.state === "capturing" || status.state === "saving") {
            lines.push("Press " + (key ? key : "your clip key") + " while a game is running\nand what happened in the last " + back + " lands here.")
        } else {
            lines.push("Start a game to begin capturing.")
        }
        if (!waiting && page.games.count > 0) {
            lines.push("Zenith knows " + page.games.count + " of your games through " + (Qt.platform.os === "windows" ? "your launchers" : "Steam") + ".\nAny other can be added in the settings.")
        } else if (!waiting) {
            lines.push("Zenith found no games here by itself:\nadd yours in the settings, or record always.")
        }
        lines.push("Videos made elsewhere can be dropped onto this window.")
        return lines.join("\n\n")
    }

    // Keep an empty search result stable until the next query actually
    // returns. Clearing the field must not flash the onboarding screen.
    property bool requestedSearch: false
    property bool emptySearch: false
    property int listSerial: 0
    property real listStarted: 0
    property string readProblem: ""
    property bool loading: false
    // Keep old rows painted while a new filter loads, but never act on them.
    readonly property bool actionsReady: !readProblem && (!forma || (!loading && !searching.running))
    property real readyMs: 0
    property bool awaitingPaint: false
    function refresh(listOnly) {
        if (!listOnly) {
            version = Library.dataVersion()
            shelvesText = Library.shelves()
            shelves = JSON.parse(shelvesText)
            tags = JSON.parse(Library.tags())
            total = shelves.reduce((n, s) => n + s.clips, 0)
            if (whole) { sessions = JSON.parse(Library.sessions()) }
            if (place !== "" && place !== "★" && !shelves.some(s => s.game === place)) {
                place = ""
            }
            if (tag !== "" && !tags.some(t => t.tag === tag)) {
                tag = ""
            }
        }
        const filter = { search: search.text, sort: sort, tag: tag }
        if (onlyFavorites) { filter.favorites = true }
        if (place === "★") {
            filter.favorites = true
        } else if (place !== "") {
            filter.game = place
        }
        awaitingPaint = false
        listStarted = Date.now()
        requestedSearch = search.text !== ""
        listSerial++
        loading = total > 250
        if (loading) {
            Library.listAsync(JSON.stringify(filter), listSerial)
        } else {
            acceptList(JSON.parse(Library.clips(JSON.stringify(filter))))
        }
    }
    function acceptList(listed) {
        readProblem = listed.error || ""
        // A failed refresh can leave a complete but stale list in memory.
        // Keep the error visible until recovery instead of repeating a
        // transient message each time the background poll retries.
        if (readProblem) { loading = false; return }
        const before = listStarted
        listMs = Date.now() - before
        // Long lists are grouped in short batches. Superseded searches
        // never publish partial rows or move the keyboard cursor.
        const serial = listSerial
        const chronological = sort === "newest" || sort === "oldest"
        const byDate = grouping === "day" && (forma || chronological)
        const byGame = grouping === "game"
        const sortLabel = sorts.find(s => s.name === sort).label
        const byKey = new Map()
        let at = 0
        let day = ""
        let first = 0
        let next = 0
        function batch() {
            if (serial !== page.listSerial) { return }
            const until = Math.min(at + 1000, listed.length)
            for (; at < until; ++at) {
                const clip = listed[at]
                let key = sortLabel
                if (byGame) {
                    key = clip.game
                } else if (byDate) {
                    // Format one label per local calendar day, including
                    // days which are shorter or longer than 24 hours.
                    const t = clip.savedAt * 1000
                    if (t < first || t >= next) {
                        const date = new Date(t)
                        first = date.setHours(0, 0, 0, 0)
                        next = date.setDate(date.getDate() + 1)
                        day = Theme.day(clip.savedAt)
                    }
                    key = day
                }
                if (!byKey.has(key)) { byKey.set(key, []) }
                byKey.get(key).push(clip)
            }
            if (at < listed.length) { Qt.callLater(batch); return }
            const cursorId = clips[current]?.id
            const anchorId = clips[anchor]?.id
            groups = Array.from(byKey, ([name, list]) => ({ name: name, clips: list }))
            // A duration or size sort can interleave days. Keyboard navigation
            // and range selection must follow the grouped cards on screen.
            if (byGame || (byDate && !chronological)) {
                const flat = []
                for (const g of groups) { for (const clip of g.clips) { flat.push(clip) } }
                clips = flat
            } else {
                clips = listed
            }
            emptySearch = requestedSearch && clips.length === 0
            layout()
            current = cursorId === undefined ? -1 : clips.findIndex(c => c.id === cursorId)
            anchor = anchorId === undefined ? -1 : clips.findIndex(c => c.id === anchorId)
            keepPicked()
            // Escape can return focus before the cleared search finishes.
            // Restore the keyboard cursor only if focus stayed on the grid.
            if (grid.activeFocus && byKeys && cursorId === undefined && clips.length > 0) {
                current = rows[grid.rowAt(grid.contentY + 60)].first
            }
            loading = false
            drawMs = Date.now() - before - listMs
            awaitingPaint = true
        }
        batch()
    }
    property var groups: []

    // Cut the groups into the grid's rows. Again when the window's width
    // changes how many cards fit side by side. How tall the cards are is
    // not in the rows (it changes with every step of the window being
    // sized, and the rows would be cut again at each): a row says only
    // what it adds to a card's height, in `h`.
    function layout() {
        const out = []
        let first = 0
        for (const g of groups) {
            for (let i = 0; i < g.clips.length; i += grid.columns) {
                const head = i === 0 && !(whole && grouping === "recent") ? { name: g.name, count: g.clips.length, top: out.length === 0 ? 0 : 8 } : null
                const some = g.clips.slice(i, i + grid.columns)
                out.push({ head: head, headH: head ? head.top + 48 : 0, clips: some, first: first, h: head ? head.top + 48 : 0 })
                first += some.length
            }
        }
        rows = out
    }

    // A clip that is not listed any more is not picked any more.
    function keepPicked() {
        if (pickedCount === 0) { return }
        const still = {}
        let n = 0
        for (const clip of clips) {
            if (picked[clip.id]) { still[clip.id] = true; n += 1 }
        }
        picked = still
        pickedCount = n
        current = Math.min(current, clips.length - 1)
        anchor = Math.min(anchor, clips.length - 1)
    }

    function setPicked(ids) {
        const now = {}
        for (const id of ids) { now[id] = true }
        picked = now
        pickedCount = ids.length
    }
    function clearPicked() {
        setPicked([])
        if (forma) byKeys = false
    }
    function togglePicked(index) {
        const id = clips[index].id
        const ids = Object.keys(picked).map(Number)
        const at = ids.indexOf(id)
        if (at >= 0) { ids.splice(at, 1) } else { ids.push(id) }
        setPicked(ids)
        anchor = index
        current = index
    }
    // Every clip from where the range began to `index`.
    function pickRange(index) {
        const from = Math.max(0, Math.min(anchor < 0 ? index : anchor, index))
        const to = Math.max(anchor, index)
        setPicked(clips.slice(from, to + 1).map(c => c.id))
        current = index
    }
    readonly property var pickedClips: pickedCount === 0 ? [] : clips.filter(c => picked[c.id])

    // What an action on `clip` is for: every picked clip when it is one of
    // them, else it alone.
    function targets(clip) {
        return clip && !picked[clip.id] ? [clip] : pickedCount > 0 ? pickedClips : clip ? [clip] : []
    }
    // Pointer actions can leave a hidden current index. Only the explicit
    // selection or a visible keyboard cursor can be a shortcut target.
    function cursorVisible() {
        if (current < 0 || current >= clips.length) return false
        const row = rowOf(current)
        const top = grid.tops[row] + rows[row].headH
        return top < grid.contentY + grid.height && top + grid.cardHeight > grid.contentY + grid.topCover
    }
    function keyboardTargets() {
        if (!actionsReady) return []
        if (pickedCount) { return pickedClips }
        return byKeys && grid.activeFocus && cursorVisible() ? [clips[current]] : []
    }
    function idsOf(list) { return JSON.stringify(list.map(c => c.id)) }
    function clipsWord(n) { return n === 1 ? "1 clip" : n + " clips" }

    function focusFromPointer() {
        byKeys = false
        grid.forceActiveFocus()
        // Entering an unfocused grid sets its initial keyboard cursor.
        // Leave that cursor hidden for a pointer selection.
        if (forma) byKeys = false
    }

    // A card was clicked: with Ctrl, Shift, or while clips are being
    // picked, it is picked; otherwise it opens.
    function press(index, modifiers) {
        if (loading || !actionsReady) { return }
        focusFromPointer()
        if (modifiers & Qt.ShiftModifier) { pickRange(index) }
        else if ((modifiers & Qt.ControlModifier) || pickedCount > 0) { togglePicked(index) }
        else { current = index; openClip(clips[index]) }
    }

    function favorite(list) {
        if (list.length === 0) { return }
        const on = !list.every(c => c.favorite)
        const error = Library.setFavorites(idsOf(list), on)
        if (error) { say(error); return }
        refresh(true)
        if (list.length > 1) { say(clipsWord(list.length) + (on ? " added to favourites." : " removed from favourites.")) }
    }
    function copy(list, approval) {
        if (list.length === 0) { return }
        const result = JSON.parse(Library.copyOriginals(idsOf(list), approval || "", false))
        if (result.review) {
            originalCopy.list = list
            originalCopy.review = result.review
            originalCopy.changed = result.changed
            originalCopy.recovery = result.recovery || null
            originalCopy.show()
            return
        }
        if (result.error) { say(result.error); return }
        say(list.length === 1 ? "Copied the original recording." : "Copied " + list.length + " original recordings.")
    }
    // A few clips go at once, since that can be taken back; many are
    // asked about first.
    function trash(list) {
        if (list.length === 0) { return }
        if (list.length > manyClips) { sure.list = list; sure.show(); return }
        trashNow(list)
    }
    function trashNow(list) {
        const n = Library.trash(idsOf(list))
        if (n === 0) { say("The clips could not be moved to the trash."); return }
        refresh()
        offerUndo(n === 1 ? "Moved to the trash." : n + " clips moved to the trash.")
    }
    function undoTrash() {
        const n = Library.undoTrash()
        if (n < 0) { offerUndo("Could not restore the clips. Try Undo again."); return }
        refresh()
        say(n === 0 ? "There was nothing to bring back." : n === 1 ? "The clip is back." : n + " clips are back.")
    }
    function finishTrash() { Library.finishTrash() }
    function details(list) { if (list.length > 0) { detailsSheet.edit(list) } }
    function move(list) { if (list.length > 0) moveSheet.ask(list, shelves) }

    // The row a clip is in, and the clip a row up or down from another:
    // the one under it, or the row's last when the row is shorter.
    function rowOf(index) {
        let low = 0
        let high = rows.length - 1
        while (low < high) {
            const middle = (low + high + 1) >> 1
            if (rows[middle].first <= index) { low = middle } else { high = middle - 1 }
        }
        return low
    }
    function vertical(index, by) {
        const from = rowOf(index)
        const to = Math.max(0, Math.min(rows.length - 1, from + by))
        if (to === from) { return index }
        return rows[to].first + Math.min(index - rows[from].first, rows[to].clips.length - 1)
    }
    // Move the keyboard's place; with Shift the clips on the way are picked.
    function go(index, extend) {
        if (clips.length === 0) { return }
        index = Math.max(0, Math.min(clips.length - 1, index))
        byKeys = true
        if (extend) {
            if (anchor < 0) { anchor = Math.max(0, current) }
            pickRange(index)
        } else {
            current = index
            anchor = index
        }
        grid.reveal(rowOf(index))
    }

    // What is indexed shows at once; the folder is read on another thread.
    Component.onCompleted: { refresh(); if (total === 0) { games = JSON.parse(Settings.gamesFound()) } Library.finishOldTrash(); Library.rescanStart() }
    Timer { interval: 11000; running: true; repeat: true; onTriggered: Library.finishOldTrash() }
    function relist() {
        // Chosen from the row at the top of the window: it stays there, and
        // the new list begins under it.
        hold = bar.away
        if (hold) { Qt.callLater(() => { grid.contentY = page.coverHeight - page.topInset; page.hold = false }) }
        else { grid.contentY = 0 }
        current = -1; anchor = -1; refresh(true)
    }
    onPlaceChanged: relist()
    onTagChanged: relist()
    onOnlyFavoritesChanged: relist()
    onGroupingChanged: relist()
    onSortChanged: relist()

    // New clips appear by themselves while the window is open. The grid
    // is only made again when something did change.
    Timer {
        interval: 4000
        running: page.visible
        repeat: true
        onTriggered: Library.pollFolders()
    }
    Connections {
        target: Library
        function onListed(serial, text) {
            if (serial === page.listSerial) { page.acceptList(JSON.parse(text)) }
        }
        function onRescanFinished(changed) {
            // The recorder also writes directly to the index. Comparing the
            // SQLite version avoids regrouping the whole library on idle polls.
            if (page.readProblem || changed > 0 || page.version < 0 || Library.dataVersion() !== page.version) { page.refresh() }
        }
        // Only said when some files could not be moved to the trash.
        function onTrashed(kept, problem) {
            page.refresh()
            page.say((kept === 1 ? "A clip is back: it" : kept + " clips are back: they") + " could not be moved to the trash. " + problem)
        }
        function onImported(added, problem) {
            page.refresh()
            page.say(problem !== "" ? (added > 0 ? page.clipsWord(added) + " added. " : "") + "Not added: " + problem
                : added === 0 ? "There was no video in what was dropped."
                : page.clipsWord(added) + " added to the library.")
        }
    }
    // Typing a word is one search, when the typing pauses.
    Timer { id: searching; interval: 150; onTriggered: page.relist() }

    // `--look down`, `--look games`, `--look earlier`, `--look game:Name`,
    // `--look picked`: the library in that state, for a look at it without a
    // person. Only in a test's own folder (see main.rs).
    Timer {
        readonly property int at: Qt.application.arguments.indexOf("--look")
        interval: 1800
        running: at >= 0 && page.whole && Qt.application.arguments.includes("--forma-demo")
        onTriggered: {
            const what = Qt.application.arguments[at + 1] || ""
            if (what === "down") { grid.contentY = page.coverHeight + 200 }
            // Scrolled down first, and then narrowed from the row up there.
            else if (what === "downgame") { grid.contentY = page.coverHeight + 200; Qt.callLater(() => page.place = page.shelves[0].game) }
            else if (what === "downsort") { grid.contentY = page.coverHeight + 200; Qt.callLater(() => page.sort = "oldest") }
            else if (what === "games") { gamePick.show() }
            else if (what === "order") { order.show() }
            else if (what === "earlier") { lastSession.show(1) }
            else if (what === "picked") { page.setPicked(page.clips.slice(0, 3).map(c => c.id)) }
            else if (what.startsWith("game:")) { page.place = what.slice(5) }
        }
    }

    // Everything under a sheet waits for it: no key or Tab reaches it.
    Item {
        id: workspace
        anchors.fill: parent
        enabled: !originalCopy.open && !detailsSheet.open && !moveSheet.open && !sure.open

        Shortcut {
            sequences: [StandardKey.Find]
            enabled: workspace.visible && workspace.enabled && !sortOrder.open && !order.open && !gamePick.open && !tagPick.open
            autoRepeat: false
            onActivated: search.focusSearch()
        }

        // The grid need not already own focus for Select All. Keep the
        // text editor and any sheet's shortcuts local to those controls.
        Shortcut {
            sequence: StandardKey.SelectAll
            enabled: page.forma && workspace.visible && workspace.enabled && grid.enabled &&
                     page.actionsReady && !search.editing && !sortOrder.open && !grid.activeFocus
            onActivated: {
                grid.forceActiveFocus(Qt.ShortcutFocusReason)
                page.setPicked(page.clips.map(c => c.id))
            }
        }
        Rectangle {
            id: side
            visible: !page.whole
            width: page.whole ? 0 : page.forma ? Math.round(Math.max(174, Math.min(256, page.width * 0.184))) : page.width < 1080 ? 172 : 248
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            color: page.forma ? "transparent" : Theme.bg

            // Dots gathering in the bottom corner, under the list.
            Frit { visible: !page.forma; anchors.bottom: parent.bottom; anchors.left: parent.left; width: parent.width; height: 230; rotation: 180 }

            Flickable {
                anchors.fill: parent
                anchors.margins: page.forma && page.width >= 1080 ? 16 : 12
                anchors.leftMargin: page.forma && page.width >= 1080 ? 24 : 12
                contentHeight: places.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: places
                    width: parent.width
                    spacing: page.forma ? 4 : 2
                    component Heading: Text {
                        leftPadding: 12
                        topPadding: page.forma ? 23 : 16
                        bottomPadding: 6
                        color: Theme.textFaint
                        font.family: Theme.monoFamily
                        font.pixelSize: page.forma ? 13 : 11
                        font.letterSpacing: page.forma ? 0 : 1.6
                    }
                    SideItem {
                        label: "All clips"
                        icon: "film"
                        count: page.total
                        selected: page.place === "" && page.tag === ""
                        onClicked: { page.tag = ""; page.place = "" }
                    }
                    SideItem {
                        label: "Favourites"
                        icon: "star"
                        selected: page.place === "★"
                        onClicked: { page.tag = ""; page.place = "★" }
                    }
                    Heading { visible: page.shelves.length > 0; text: page.forma ? "Games" : "GAMES" }
                    Repeater {
                        model: page.shelves
                        SideItem {
                            required property var modelData
                            label: modelData.game
                            icon: "gamepad"
                            cover: modelData.cover || ""
                            count: modelData.clips
                            selected: page.place === modelData.game
                            onClicked: { page.tag = ""; page.place = modelData.game }
                        }
                    }
                    Heading { visible: page.tags.length > 0; text: page.forma ? "Tags" : "TAGS" }
                    Repeater {
                        model: page.tags
                        SideItem {
                            required property var modelData
                            label: modelData.tag
                            icon: "tag"
                            count: modelData.clips
                            selected: page.tag === modelData.tag
                            onClicked: { page.place = ""; page.tag = modelData.tag }
                        }
                    }
                }
            }
            Rectangle { visible: !page.forma; anchors.right: parent.right; width: 1; height: parent.height; color: Theme.line; opacity: 0.6 }
        }

        Item {
            id: main
            anchors.left: side.right
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.bottom: parent.bottom

            Item {
                id: bar
                height: page.whole ? 78 : page.forma ? 84 : 92
                // With no clip there is nothing to filter or sort.
                visible: !(page.whole && page.total === 0 && (!page.looked || empty.onboarding && empty.visible))
                // Under the last session, until it has scrolled away; from
                // there on it stays under the window's bar.
                // Scrolled to there by someone, and not for want of a session.
                readonly property bool away: stuck && grid.contentY > 0.5
                readonly property bool stuck: page.whole && grid.contentY >= page.coverHeight - page.topInset - 0.5
                y: page.whole ? Math.max(page.topInset, page.coverHeight - grid.contentY) : 0
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: page.edge
                anchors.rightMargin: page.edge
                // Over the grid: what scrolls up goes under the bar.
                z: 1
                Rectangle { visible: !page.whole; anchors.fill: parent; anchors.leftMargin: -28; anchors.rightMargin: -28; color: page.forma ? "transparent" : Theme.bg }
                Rectangle { visible: bar.stuck; x: -page.edge; y: -bar.y; width: page.width; height: bar.y + bar.height; color: Theme.bg }

                Row {
                    id: filters
                    visible: page.whole
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    readonly property bool tight: bar.width < 1060
                    spacing: 2
                    Text {
                        visible: bar.width >= 1240
                        anchors.verticalCenter: parent.verticalCenter
                        rightPadding: 18
                        text: "Clips"
                        color: Theme.text
                        font.family: Theme.family
                        font.pixelSize: 26
                        font.weight: Font.DemiBold
                        Accessible.role: Accessible.Heading
                    }
                    PickMenu {
                        id: gamePick
                        what: "Game"
                        find: "Find a game"
                        // Its words begin where the cards do.
                        text: page.place === "" || page.place === "★" ? "All games" : page.place.length > 24 ? page.place.slice(0, 23).trim() + "…" : page.place
                        active: page.place !== "" && page.place !== "★"
                        chosenKeys: [page.place]
                        options: [{ key: "", label: "All games", count: page.total, icon: "grid" }].concat(
                            page.shelves.map(s => ({ key: s.game, label: s.game, count: s.clips, cover: s.cover || "", icon: "gamepad" })))
                        onChosen: key => page.place = key
                    }
                    PickMenu {
                        id: tagPick
                        visible: page.tags.length > 0
                        what: "Tag"
                        find: "Find a tag"
                        text: page.tag === "" ? (filters.tight ? "Tags" : "Any tag") : "#" + page.tag
                        active: page.tag !== ""
                        chosenKeys: [page.tag]
                        listWidth: 260
                        options: [{ key: "", label: "Any tag" }].concat(page.tags.map(t => ({ key: t.tag, label: "#" + t.tag, count: t.clips })))
                        onChosen: key => page.tag = key
                    }
                    PlainButton {
                        text: filters.tight ? "" : "Favourites"
                        icon: "star"
                        filled: active
                        active: page.onlyFavorites || page.place === "★"
                        tip: active ? "Show all clips again" : "Only favourites"
                        Accessible.checkable: true
                        Accessible.checked: active
                        onClicked: { if (page.place === "★") { page.place = "" } else { page.onlyFavorites = !page.onlyFavorites } }
                    }
                    // What the filters leave, played through like a session.
                    PlainButton {
                        visible: page.narrowed && page.clips.length > 1
                        enabled: !page.loading
                        icon: "play"
                        filled: true
                        text: filters.tight ? "" : "Recap " + page.clipsWord(page.clips.length)
                        tip: "Play these " + page.clips.length + " clips, the oldest first"
                        onClicked: page.recapWanted({
                            game: page.place === "★" ? "" : page.place,
                            title: page.place !== "" && page.place !== "★" ? "" : page.tag !== "" ? page.tag : page.onlyFavorites || page.place === "★" ? "Favourites" : "Clips",
                            clips: page.clips.slice().sort((a, b) => a.savedAt - b.savedAt)
                        })
                    }
                    PlainButton {
                        visible: page.narrowed
                        icon: "x"
                        text: filters.tight ? "" : "Clear"
                        tip: "Clear the filters"
                        Accessible.name: tip
                        onClicked: page.showEverything()
                    }
                }

                MoonriseHeading {
                    visible: !page.whole
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.right: barTools.left
                    anchors.rightMargin: 12
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: page.tag !== "" ? "#" + page.tag : page.place === "" ? (page.forma ? "Clips" : "All clips") : page.place === "★" ? "Favourites" : page.place
                    color: page.forma ? Theme.text : Theme.accentWords
                    moonrise: Theme.moonrise
                    displayFamily: Theme.editorial
                    bodyFamily: Theme.family
                    classicFamily: Theme.titleFamily
                    classicSize: page.forma ? (page.width < 1080 ? 26 : 33) : page.width < 1080 ? 30 : 46
                    displaySize: page.width < 1080 ? 34 : 43
                    Rectangle {
                        visible: page.forma && !Theme.moonrise && !parent.truncated
                        x: parent.implicitWidth + 3; y: parent.baselineOffset - 5
                        width: 5; height: 5; color: Theme.accent
                    }
                    classicWeight: page.forma ? Font.DemiBold : Font.Normal
                    classicCaps: page.forma ? Font.MixedCase : Font.AllUppercase
                }
                Row {
                    id: barTools
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 10
                    SearchField {
                        id: search
                        escapeTarget: grid
                        anchors.verticalCenter: page.whole ? parent.verticalCenter : undefined
                        // Narrower in a small window, so the title keeps some room.
                        implicitWidth: page.whole ? Math.max(150, Math.min(300, bar.width - filters.width - 250)) : page.forma ? Math.max(140, Math.min(276, bar.width - 510)) : Math.max(150, Math.min(260, bar.width - 444))
                        placeholder: width < (page.forma ? 232 : 205) ? "Search" : "Search clips, tags, notes"
                        onTextChanged: searching.restart()
                    }
                    PickMenu {
                        id: order
                        visible: page.whole
                        anchors.verticalCenter: parent.verticalCenter
                        fromRight: true
                        listWidth: 230
                        what: "Order"
                        text: page.sorts.find(s => s.name === page.sort).label
                        chosenKeys: [page.sort, "by " + page.grouping]
                        options: [{ heading: "Order" }].concat(page.sorts.map(s => ({ key: s.name, label: s.label })),
                            [{ heading: "Group" }, { key: "by recent", label: "All together" }, { key: "by day", label: "By day" }, { key: "by game", label: "By game" }])
                        onChosen: key => { if (key.startsWith("by ")) { page.grouping = key.slice(3) } else { page.sort = key } }
                    }
                    Segmented {
                        visible: !page.whole
                        shell: page.forma
                        readonly property bool compact: page.forma && page.width < 1080
                        width: page.forma ? (compact ? 222 : 290) : implicitWidth
                        readonly property var grouped: [
                            { key: "day", label: "By day", icon: compact ? "" : "clock" },
                            { key: "game", label: "By game", icon: compact ? "" : "gamepad" }
                        ]
                        options: page.forma ? [{ key: "recent", label: page.sort === "newest" ? "Recent" : "All",
                                                  icon: compact ? "" : "grid" }].concat(grouped) : grouped
                        value: page.grouping
                        onChosen: key => {
                            if (page.forma && sortOrder.activeFocus) page.forceActiveFocus(Qt.MouseFocusReason)
                            page.grouping = key
                        }
                    }
                    SortButton {
                        visible: !page.whole
                        id: sortOrder
                        anchors.verticalCenter: parent.verticalCenter
                        options: page.sorts
                        value: page.sort
                        onChosen: name => page.sort = name
                    }
                    IconButton {
                        shell: page.forma
                        anchors.verticalCenter: parent.verticalCenter
                        icon: "folder"
                        tip: "Open the clip folder"
                        onClicked: Qt.openUrlExternally(Library.fileUrl(Library.folder()))
                    }
                }
            }

            Rectangle {
                visible: page.whole
                z: 1
                width: parent.width
                height: page.topInset
                color: Theme.bg
                opacity: Math.max(0, Math.min(1, grid.contentY / 90))
            }

            // The first clip there is: what can be done with it, once.
            Rectangle {
                id: hint
                visible: !page.readProblem && page.firstClipHint && (page.forma ? page.total === 1 : page.total > 0) && search.text === "" && page.place === "" && page.tag === ""
                anchors.top: bar.bottom
                z: 1
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: page.edge
                anchors.rightMargin: page.edge
                height: visible ? hintWords.implicitHeight + 28 : 0
                radius: Theme.radiusLarge
                color: Theme.surface
                border.color: Theme.accent
                Text {
                    id: hintWords
                    anchors.left: parent.left
                    anchors.right: hintDone.left
                    anchors.leftMargin: 16
                    anchors.rightMargin: 16
                    anchors.verticalCenter: parent.verticalCenter
                    wrapMode: Text.WordWrap
                    text: "Your first clip is here. Open it to trim it, cut parts out, turn the voices down, and export it at a size Discord takes."
                    color: Theme.text
                    font.family: Theme.family
                    font.pixelSize: Theme.body
                    lineHeight: 1.3
                }
                Btn {
                    id: hintDone
                    anchors.right: parent.right
                    anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    implicitHeight: 32
                    text: "Got it"
                    onClicked: { Settings.hintDone("first-clip"); page.firstClipHint = false }
                }
            }

            VirtualRows {
                id: grid
                anchors.top: page.whole ? parent.top : hint.visible ? hint.bottom : bar.bottom
                anchors.topMargin: hint.visible && !page.whole ? 16 : 0
                topCover: page.whole ? page.topInset + bar.height : 0
                headSpace: page.whole ? page.coverHeight + bar.height + (hint.visible ? hint.height + 16 : 0) : 0
                anchors.bottom: parent.bottom
                anchors.left: parent.left
                anchors.right: parent.right
                enabled: !page.readProblem
                visible: !page.readProblem
                rows: page.rows
                gap: 20
                base: grid.cardHeight
                smallest: grid.cardHeight
                endSpace: 20 + page.lift

                LastSession {
                    id: lastSession
                    visible: page.coverOpen > 0.01
                    opacity: page.coverOpen
                    width: grid.width
                    height: page.coverFull
                    sessions: page.sessions
                    scrolled: grid.contentY
                    edge: page.edge
                    onRecap: session => page.recapWanted(session)
                }

                readonly property int inner: width - 2 * page.edge
                // Keep three columns at minimum size, then let preview detail grow on a large monitor.
                readonly property int pitch: page.whole ? Math.min(430, 270 + Math.max(0, page.width - 900) * 0.13) : Math.min(354, 246 + Math.max(0, page.width - 1280) * 0.1)
                // Grow the cards in small libraries. Filtering or sorting must not resize them.
                readonly property int capacity: Math.max(3, Math.floor((inner + 20) / pitch))
                readonly property int columns: page.forma ? Math.min(capacity, Math.max(3, page.total, Math.ceil(inner / 780)))
                                                         : Math.max(1, Math.floor((inner + 20) / (page.width < 1080 ? 330 : 400)))
                // Card widths change in steps. The remaining width goes
                // between the cards. So a window being sized mostly moves the
                // cards apart, which costs nothing, and only now and then has
                // every card in view lay out its words and picture anew.
                readonly property int cardWidth: Math.max(1, Math.floor((inner - (columns - 1) * 20) / columns / step) * step)
                readonly property int step: page.forma ? 2 : 8
                readonly property real between: columns > 1 ? (inner - columns * cardWidth) / (columns - 1) : 20
                readonly property int cardHeight: Math.round(cardWidth * 9 / 16) + 54
                // The most cards that have been side by side: each row
                // has that many places, and the ones past `columns` are
                // empty. So a window sized across where one more card
                // fits makes (or lets go of) that one card a row, and
                // not every card in view anew.
                property int most: columns
                onColumnsChanged: { most = Math.max(most, columns); page.layout() }

                // The cards are one stop for Tab; the arrows move among them.
                activeFocusOnTab: true
                onActiveFocusChanged: if (activeFocus && (page.current < 0 || page.forma)) {
                    // Tab came in: start at the first card in view.
                    if (page.clips.length > 0 && !page.cursorVisible()) page.current = page.rows[rowAt(contentY + 60)].first
                    if (!page.forma || !page.pickedCount) page.byKeys = true
                }
                Accessible.role: Accessible.List
                Accessible.name: "Clips"
                Keys.onPressed: event => handleKey(event)
                function handleKey(event) {
                    if (page.loading || !page.actionsReady) { return }
                    const ctrl = event.modifiers & Qt.ControlModifier
                    const shift = event.modifiers & Qt.ShiftModifier
                    const here = page.forma ? (page.byKeys && grid.activeFocus && page.cursorVisible() ? page.clips[page.current] : null)
                                            : page.clips[page.current]
                    event.accepted = true
                    if (event.isAutoRepeat && [Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter, Qt.Key_Delete,
                                              Qt.Key_F, Qt.Key_E, Qt.Key_F2, Qt.Key_M].includes(event.key)) return
                    if (event.key === Qt.Key_Left) { page.go(page.current - 1, shift) }
                    else if (event.key === Qt.Key_Right) { page.go(page.current + 1, shift) }
                    else if (event.key === Qt.Key_Up) { page.go(page.vertical(Math.max(0, page.current), -1), shift) }
                    else if (event.key === Qt.Key_Down) { page.go(page.current < 0 ? 0 : page.vertical(page.current, 1), shift) }
                    else if (event.key === Qt.Key_PageUp) { page.go(page.vertical(Math.max(0, page.current), -2), shift) }
                    else if (event.key === Qt.Key_PageDown) { page.go(page.vertical(Math.max(0, page.current), 2), shift) }
                    else if (event.key === Qt.Key_Home) { page.go(0, shift) }
                    else if (event.key === Qt.Key_End) { page.go(page.clips.length - 1, shift) }
                    else if (event.key === Qt.Key_A && ctrl) { page.setPicked(page.clips.map(c => c.id)) }
                    else if (event.key === Qt.Key_Z && ctrl) { page.undoAsked() }
                    else if (event.key === Qt.Key_Escape && page.pickedCount > 0) { page.clearPicked() }
                    else if (event.key === Qt.Key_Space && here) { page.byKeys = true; page.togglePicked(page.current) }
                    else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && here) { page.openClip(here) }
                    else if (event.key === Qt.Key_Delete) { page.trash(page.keyboardTargets()) }
                    else if (event.key === Qt.Key_C && ctrl) { page.copy(page.keyboardTargets()) }
                    else if (event.key === Qt.Key_F && !ctrl) { page.favorite(page.keyboardTargets()) }
                    else if ((event.key === Qt.Key_E && !ctrl) || event.key === Qt.Key_F2) { page.details(page.keyboardTargets()) }
                    else if (event.key === Qt.Key_M && !ctrl) { page.move(page.keyboardTargets()) }
                    else { event.accepted = false }
                }

                delegate: Item {
                    id: line
                    readonly property var row: parent ? parent.row : null
                    readonly property var head: row ? row.head : null
                    anchors.fill: parent

                    // The day or the game, a rule running on from it, and how many.
                    Item {
                        visible: line.head !== null
                        x: page.edge
                        y: line.head ? line.head.top : 0
                        width: grid.inner
                        height: groupName.implicitHeight
                        Text {
                            id: groupName
                            text: line.head ? line.head.name : ""
                            color: Theme.text
                            font.family: Theme.titleFamily
                            font.pixelSize: page.forma ? 17 : 22
                            textFormat: Text.PlainText
                            width: Math.min(implicitWidth, Math.max(0, grid.inner - groupCount.width - 40))
                            elide: Text.ElideRight
                            font.weight: page.forma ? Font.DemiBold : Font.Normal
                            font.capitalization: page.forma ? Font.MixedCase : Font.AllUppercase
                        }
                        Rectangle {
                            anchors.left: groupName.right
                            anchors.leftMargin: 14
                            anchors.right: groupCount.left
                            anchors.rightMargin: 14
                            anchors.verticalCenter: parent.verticalCenter
                            height: 1
                            color: Theme.line
                            visible: !page.forma
                        }
                        Text {
                            id: groupCount
                            anchors.right: page.forma ? undefined : parent.right
                            anchors.left: page.forma ? groupName.right : undefined
                            anchors.leftMargin: page.forma ? 12 : 0
                            anchors.verticalCenter: parent.verticalCenter
                            text: line.head ? page.clipsWord(line.head.count) : ""
                            color: Theme.textFaint
                            font.family: Theme.monoFamily
                            font.pixelSize: page.forma ? 13 : 11
                            font.letterSpacing: page.forma ? 0 : 1.6
                            font.weight: page.forma ? Font.DemiBold : Font.Normal
                            font.capitalization: page.forma ? Font.MixedCase : Font.AllUppercase
                        }
                    }
                    Row {
                        x: page.edge
                        y: line.row ? line.row.headH : 0
                        spacing: grid.between
                        Repeater {
                            model: grid.most
                            Loader {
                                id: place
                                required property int index
                                // Made when first wanted and kept from then on, hidden
                                // while there is no room for it: making a card is the
                                // slow part of a window being sized back and forth.
                                property bool wanted: false
                                readonly property bool fits: index < grid.columns
                                onFitsChanged: if (fits) { wanted = true }
                                Component.onCompleted: wanted = fits
                                active: wanted
                                visible: fits
                                sourceComponent: ClipCard {
                                // Where this card's clip is among the listed ones.
                                readonly property int at: line.row ? line.row.first + place.index : -1
                                entry: line.row && place.index < line.row.clips.length ? line.row.clips[place.index] : null
                                visible: entry !== null
                                enabled: page.actionsReady
                                cover: entry !== null ? page.covers[entry.game] || "" : ""
                                width: grid.cardWidth
                                viewportTop: page.y + grid.y
                                above: line.row ? grid.contentY + grid.topCover - (line.parent.y + line.row.headH) : 0
                                selected: entry !== null && page.picked[entry.id] === true
                                selecting: page.pickedCount > 0
                                batchCount: page.forma && selected ? page.pickedCount : 0
                                batchFavorite: batchCount > 1 && selection.allFavorite
                                current: entry !== null && page.byKeys && grid.activeFocus && page.current === at
                                Component.onCompleted: page.cardsMade += 1
                                onPressed: modifiers => page.press(at, modifiers)
                                onPicked: {
                                    if (!page.actionsReady) return
                                    page.focusFromPointer()
                                    page.togglePicked(at)
                                }
                                onFavoriteToggled: if (page.actionsReady) page.favorite(page.targets(entry))
                                onCopied: if (page.actionsReady) page.copy(page.targets(entry))
                                onTrashed: if (page.actionsReady) page.trash(page.targets(entry))
                                onDetailsAsked: if (page.actionsReady) page.details(page.targets(entry))
                                }
                            }
                        }
                    }
                }
            }

            // How far down the library the view is: a thin mark at the edge.
            Rectangle {
                visible: grid.visible && grid.contentHeight > grid.height
                anchors.right: parent.right
                anchors.rightMargin: 6
                y: grid.y + grid.topCover + (grid.height - grid.topCover - height) * grid.contentY / Math.max(1, grid.contentHeight - grid.height)
                width: 3
                height: Math.max(28, grid.height * grid.height / grid.contentHeight)
                radius: 2
                color: Theme.textFaint
                opacity: grid.moving ? 0.9 : 0.35
                Behavior on opacity { NumberAnimation { duration: Theme.smooth } }
            }

            SelectionBar {
                id: selection
                enabled: !page.readProblem && (!page.forma || (page.actionsReady && count > 0))
                anchors.horizontalCenter: grid.horizontalCenter
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 16
                count: page.readProblem ? 0 : page.pickedCount
                allFavorite: page.pickedClips.length > 0 && page.pickedClips.every(c => c.favorite)
                wide: main.width > 760
                recaps: page.whole && count > 1
                onRecap: page.recapWanted({
                    game: page.pickedClips.every(c => c.game === page.pickedClips[0].game) ? page.pickedClips[0].game : "",
                    title: page.pickedClips.every(c => c.game === page.pickedClips[0].game) ? "" : "Clips",
                    clips: page.pickedClips.slice().sort((a, b) => a.savedAt - b.savedAt)
                })
                onFavorite: page.favorite(page.pickedClips)
                onTag: page.details(page.pickedClips)
                onMove: page.move(page.pickedClips)
                onCopy: page.copy(page.pickedClips)
                onTrash: page.trash(page.pickedClips)
                onCleared: { if (page.forma) grid.forceActiveFocus(); page.clearPicked() }
            }

            // Before the first clip: the cover itself.
            Item {
                visible: page.whole && empty.onboarding && empty.visible
                anchors.fill: grid
                MoonriseArt {
                    kind: "moon"
                    width: Math.min(parent.height * 1.15, parent.width * 0.8)
                    height: width
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: parent.height * 0.3 - height / 2
                }
                MoonriseArt { kind: "satin"; anchors.fill: parent }
            }
            // Nothing to show: say why, and what to do about it, in an empty
            // viewfinder.
            Item {
                visible: empty.visible
                anchors.centerIn: grid
                width: empty.implicitWidth + 96
                height: empty.implicitHeight + 80
                Brackets { visible: !page.forma; arm: 22 }
            }
            Column {
                id: empty
                Item {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 144; height: 88
                    visible: page.forma && !Theme.moonrise && grid.height >= 575
                    FormaSkin { kind: "empty"; active: parent.visible }
                }
                // One entrance on reaching an empty result. Further typing
                // leaves the heading in place and never moves the controls.
                readonly property bool noMatch: Theme.moonrise && visible && !page.readProblem && page.emptySearch
                onNoMatchChanged: {
                    arrive.stop()
                    mark.scale = 1
                    lift.y = 0
                    if (!noMatch) return
                    if (!Theme.quiet) arrive.start()
                    if (search.editing) message.Accessible.announce("No matches")
                }
                ParallelAnimation {
                    id: arrive
                    NumberAnimation { target: mark; property: "scale"; from: 0.72; to: 1; duration: 135; easing.type: Easing.OutCubic }
                    NumberAnimation { target: lift; property: "y"; from: 6; to: 0; duration: 205; easing.type: Easing.OutCubic }
                }
                Icon {
                    id: mark
                    visible: Theme.moonrise && grid.height >= 300 && (empty.noMatch || page.place === "★" && !page.loading && !page.readProblem)
                    anchors.horizontalCenter: parent.horizontalCenter
                    size: 32
                    name: empty.noMatch ? "search" : "star"
                    color: Theme.action
                    Accessible.ignored: true
                }
                visible: !!page.readProblem || page.clips.length === 0 && (!page.whole || page.looked || page.total > 0)
                readonly property bool onboarding: !noMatch && !page.readProblem && !page.loading && page.total === 0 &&
                                                   search.text === "" && page.place === "" && page.tag === ""
                anchors.centerIn: grid
                anchors.verticalCenterOffset: page.whole && onboarding ? grid.height * 0.2 : 0
                spacing: 10
                MoonriseHeading {
                    id: message
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Theme.moonrise ? Math.max(80, grid.width - 90) : Math.min(implicitWidth, Math.max(80, grid.width - 90))
                    horizontalAlignment: Text.AlignHCenter
                    transform: Translate { id: lift }
                    text: page.readProblem ? "Library unavailable" : empty.noMatch ? "No matches"
                        : page.loading ? "Loading clips" : search.text !== "" ? "No clip matches “" + search.text + "”"
                        : page.place === "★" ? "No favourites yet"
                        : "No clips yet"
                    color: Theme.text
                    moonrise: Theme.moonrise
                    displayFamily: Theme.editorial
                    bodyFamily: Theme.family
                    displaySize: empty.onboarding ? (page.width < 1080 ? 64 : 92) : page.width < 1080 ? 34 : 43
                    classicFamily: Theme.titleFamily
                    classicSize: 30
                    classicWeight: page.forma ? Font.DemiBold : Font.Normal
                    classicCaps: page.forma ? Font.MixedCase : Font.AllUppercase
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    horizontalAlignment: Text.AlignHCenter
                    width: Math.min(540, Math.max(100, grid.width - 144))
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    text: page.readProblem ? (page.version < 0 ? "Zenith could not open the clip index. Check that your library is accessible." : page.readProblem) +
                                             "\nZenith will try again automatically."
                        : empty.noMatch && search.editing ? "Try a game or tag, or press Esc to clear your search."
                        : page.loading ? "" : search.text !== "" ? "Try another word, a tag, or a game's name."
                        : page.place === "★" ? "Star a clip to keep it here."
                        : page.firstWords(page.recorder)
                    color: Theme.textDim
                    font.family: Theme.family
                    font.pixelSize: page.whole && empty.onboarding ? 17 : Theme.body
                    lineHeight: 1.3
                }
                Btn {
                    visible: !!page.readProblem
                    enabled: !page.loading
                    anchors.horizontalCenter: parent.horizontalCenter
                    implicitHeight: 34
                    icon: "refresh"
                    text: "Retry"
                    onClicked: page.refresh()
                }
                Btn {
                    visible: empty.onboarding && (page.games.count === 0 || page.recorder.state === "consent")
                    anchors.horizontalCenter: parent.horizontalCenter
                    implicitHeight: 34
                    text: page.recorder.state === "consent" ? "Settings" : "Game settings"
                    onClicked: page.recorder.state === "consent" ? page.settingsWanted() : page.gameSettingsWanted()
                }
                // A recorder that is not running is started from here.
                Btn {
                    visible: !page.whole && empty.onboarding && !page.recorder.running
                    anchors.horizontalCenter: parent.horizontalCenter
                    implicitHeight: 34
                    icon: "play"
                    text: "Start the recorder"
                    onClicked: {
                        Settings.startRecorder()
                        Recorder.poll()
                    }
                }
                SolidButton {
                    visible: page.whole && empty.onboarding && !page.recorder.running
                    anchors.horizontalCenter: parent.horizontalCenter
                    icon: "play"
                    text: "Start the recorder"
                    onClicked: { Settings.startRecorder(); Recorder.poll() }
                }
            }
        }
    }

    // Videos dragged in from a file manager join the library: under the
    // game being looked at, else under "Imported".
    DropArea {
        id: drop
        anchors.fill: parent
        keys: ["text/uri-list"]
        onDropped: dropped => {
            if (!dropped.hasUrls) { return }
            const game = page.place !== "" && page.place !== "★" ? page.place : "Imported"
            Library.importFiles(dropped.urls.map(u => u.toString()).join("\n"), game)
            page.say("Adding to " + game + "…")
            dropped.accept()
        }
    }
    Rectangle {
        anchors.fill: parent
        visible: drop.containsDrag
        color: page.forma && Theme.customBackground ? Theme.bg : "#D906090B"
        Item {
            anchors.centerIn: parent
            width: dropWords.implicitWidth + 96
            height: dropWords.implicitHeight + 80
            Brackets { visible: !page.forma; arm: 22 }
            Text {
                id: dropWords
                anchors.centerIn: parent
                text: "Drop to add to the library"
                color: Theme.text
                font.family: Theme.titleFamily
                font.pixelSize: 30
                font.weight: page.forma ? Font.DemiBold : Font.Normal
                font.capitalization: page.forma ? Font.MixedCase : Font.AllUppercase
            }
        }
    }

    Sheet {
        id: originalCopy
        cue: page.forma ? "warning" : "question"
        title: "Copy original recordings?"
        property var list: []
        property string review: ""
        property bool changed: false
        property var recovery: null
        function reviewPrevious() { close(); page.details([recovery]) }
        function confirm() { close(); page.copy(list, review) }
        Text {
            width: parent.width
            wrapMode: Text.Wrap
            color: Theme.text
            font: page.forma ? Qt.font({family: Theme.family, pixelSize: Theme.body}) : Qt.application.font
            text: (originalCopy.changed ? "The selection changed since you last reviewed it. " : "") +
                  (originalCopy.recovery ? "Previous edits are available to review. " : "") +
                  "Originals include removed footage and muted audio. Open each clip and use Export to share its edited version."
        }
        actions: Row {
            spacing: 10
            Btn { text: "Cancel"; primary: true; onClicked: originalCopy.close() }
            Btn { visible: !!originalCopy.recovery; text: "Review edits"; onClicked: originalCopy.reviewPrevious() }
            Btn { text: "Copy originals"; onClicked: originalCopy.confirm() }
        }
        onClosed: grid.forceActiveFocus()
    }

    ClipDetails {
        id: detailsSheet
        onSaved: problem => {
            if (problem !== "") { page.say(problem); return }
            page.refresh()
            grid.forceActiveFocus()
        }
        onClosed: grid.forceActiveFocus()
    }
    MoveSheet {
        id: moveSheet
        onChosen: game => {
            const moving = moveSheet.movingTo(game)
            if (!moving.length) return
            const problem = Library.moveToGame(page.idsOf(moving), game)
            page.refresh()
            page.say(problem !== "" ? problem : (moving.length === 1 ? "Moved to " : page.clipsWord(moving.length) + " moved to ") + game + ".")
            grid.forceActiveFocus()
        }
        onClosed: grid.forceActiveFocus()
    }
    Sheet {
        id: sure
        cue: page.forma ? "warning" : "question"
        property var list: []
        title: "Move " + list.length + " clips to the trash?"
        onClosed: grid.forceActiveFocus()
        Text {
            width: parent.width
            wrapMode: Text.Wrap
            text: "They leave the library and go to the system's trash, where they stay until it is emptied."
            color: Theme.textDim
            font.family: Theme.family
            font.pixelSize: Theme.body
            lineHeight: 1.3
        }
        Row {
            anchors.right: parent.right
            spacing: 10
            Btn { text: "Keep them"; onClicked: sure.close() }
            Btn {
                primary: true
                destructive: page.forma
                icon: "trash"
                text: "Move to the trash"
                onClicked: { sure.open = false; page.trashNow(sure.list); grid.forceActiveFocus() }
            }
        }
    }
}
