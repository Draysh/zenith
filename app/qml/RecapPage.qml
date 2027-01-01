import QtQuick
import Zenith

// A session shown from its first clip to its last, over the whole window:
// for the end of an evening, or for a stream. Every clip plays as it was
// edited (its cuts, its volumes, its sync), and the next one follows on its
// own. What is on the screen goes away when the pointer rests.
FocusScope {
    id: page
    // { game, clips } with the oldest clip first; `title` in place of the
    // game's name when the clips are of more than one.
    required property var session
    signal closed()
    signal editing(var clip, int index)
    signal say(string message)

    // The window has no bar over this page; its buttons come with the page's.
    readonly property bool immersive: true
    readonly property bool barShown: controls
    readonly property var clips: session.clips
    readonly property string name: session.title || session.game
    // "open": the title. "play": a clip. "end": after the last one.
    property string stage: "open"
    property int at: 0
    property var edit: null
    readonly property var clip: clips[at] || null
    property var stars: ({})
    readonly property bool starred: clip ? stars[clip.id] ?? clip.favorite : false
    property bool awake: true
    readonly property bool controls: stage !== "play" || awake || player.paused && !covered
    // A clip that follows on its own says only which one it is.
    property bool named: false
    property bool slow: false
    // Between two clips the picture is black.
    property bool covered: true
    // The ones that would not open, by what they are: each counts once.
    property var broken: ({})
    readonly property int missing: Object.keys(broken).length
    // Which way someone is going: past a broken clip it goes on that way.
    property int way: 1
    // The clip to begin with, for coming back from editing it.
    property int startAt: -1
    readonly property bool mixed: clips.some(c => c.game !== clips[0].game)
    property string note: ""
    function tell(words) { note = words; noting.restart() }
    Timer { id: noting; interval: 1100; onTriggered: page.note = "" }
    readonly property color light: "#FFFAF3"

    readonly property var parts: edit ? edit.segments : []
    readonly property real length: parts.reduce((n, s) => n + s.end - s.start, 0)
    // How much of the result has been seen, whatever was cut out of it.
    readonly property real seen: {
        let n = 0
        for (const s of parts) {
            if (player.position >= s.end) { n += s.end - s.start }
            else { if (player.position > s.start) { n += player.position - s.start } break }
        }
        return n
    }

    function flush() { return true }
    // Whatever was about to happen belongs to the clip that is left.
    function cancel() {
        change.stop(); patience.stop(); uncover.stop(); late.stop()
        slow = false
        covered = true
        player.paused = true
    }
    function play(index, direction) {
        cancel()
        way = direction || 1
        // Past the last one: that was all of it.
        if (index >= clips.length) { finish(); return }
        // The title goes before the first picture comes.
        change.interval = Theme.quiet ? 1 : stage === "play" ? 170 : 420
        at = Math.max(0, index)
        stage = "play"
        change.restart()
        late.restart()
    }
    function finish() {
        cancel()
        stage = "end"
        again.forceActiveFocus(Qt.MouseFocusReason)
    }
    function begin() { broken = {}; page.forceActiveFocus(Qt.MouseFocusReason); play(0) }
    function back() { if (stage === "end") { play(clips.length - 1, -1) } else if (stage === "play") { stir(); seen > 2.5 || at === 0 ? play(at) : play(at - 1, -1) } }
    function next() { if (stage === "open") { begin() } else if (stage === "play") { stir(); play(at + 1) } }
    function togglePlay() {
        if (stage === "open") { begin() }
        else if (stage === "end") { begin() }
        else if (!covered) { player.paused = !player.paused; stir() }
    }
    function stir() { awake = true; rest.restart() }
    // To a place in what is left of the clip, over whatever was cut out.
    function seekTo(seconds) {
        if (stage !== "play" || covered || !parts.length) { return }
        let left = Math.max(0, Math.min(length - 0.3, seconds))
        for (const s of parts) {
            if (left < s.end - s.start) { player.seek(s.start + left, true); break }
            left -= s.end - s.start
        }
        stir()
    }
    function star() {
        if (stage !== "play" || !clip) { return }
        const on = !starred
        const problem = Library.setFavorite(clip.id, on)
        if (problem) { page.say(problem); return }
        stars = Object.assign({}, stars, { [clip.id]: on })
        stir()
    }
    function loud(volume) {
        player.volume = Math.max(0, Math.min(1, volume))
        Editor.setListening(player.volume)
        tell(player.volume > 0 ? "Volume " + Math.round(player.volume * 100) + " %" : "Muted")
        stir()
    }
    // The window's size from before is given back when the page goes.
    property int sizeBefore: -1
    readonly property bool full: Window.visibility === Window.FullScreen
    function toggleFull() {
        const w = page.Window.window
        if (!w) { return }
        if (full) { w.visibility = sizeBefore >= 0 ? sizeBefore : Window.Windowed; sizeBefore = -1 }
        else { sizeBefore = w.visibility; w.visibility = Window.FullScreen }
        stir()
    }
    function leave(then) {
        cancel()
        if (full && sizeBefore >= 0) { toggleFull() }
        then()
    }

    Timer { id: rest; interval: 2200; onTriggered: if (!player.paused && !foot.hovered && !head.hovered && page.Window.activeFocusItem === page) { page.awake = false } else { restart() } }
    Timer { interval: 2100; running: page.stage === "open" && page.startAt < 0 && !Qt.application.arguments.includes("--recap-open"); onTriggered: page.begin() }
    // Dark first, then the other clip.
    Timer {
        id: change
        onTriggered: {
            if (page.stage !== "play") { return }
            const state = JSON.parse(Editor.open(page.clip.id))
            if (!state.clip || !state.segments || !state.segments.length) { page.skip(); return }
            page.edit = state
            player.paused = true
            player.setTrackGains(state.gains.map(g => g.muted ? 0 : g.volume))
            player.setAudioDelay((state.audioOffsetMs || 0) / 1000)
            if (player.source === state.clip.path && player.loaded) { page.start() }
            else { player.source = state.clip.path; patience.restart() }
        }
    }
    // A recording that does not open is passed over, and said once at the end.
    Timer {
        id: patience
        property bool ended: false
        interval: 6000
        onTriggered: { ended = true; page.skip() }
    }
    function skip() {
        // No clip will: say it once, and do not sit in the dark for each.
        if (patience.ended && !player.canDraw) {
            say("The picture could not be started. Zenith shows video with OpenGL, which this computer's graphics driver did not provide.")
            leave(closed)
            return
        }
        patience.ended = false
        patience.stop(); if (clip) { broken = Object.assign({}, broken, { [clip.id]: true }) }
        // Nothing before it opens either: on from the first one.
        if (way < 0 && at > 0) { play(at - 1, -1) } else { play(at + 1) }
    }
    function start() {
        // A file that was still opening when someone went on is not this clip's.
        if (stage !== "play" || change.running || !edit || !clip || edit.clip.id !== clip.id) { return }
        patience.stop()
        player.setTrackGains(edit.gains.map(g => g.muted ? 0 : g.volume))
        player.setAudioDelay((edit.audioOffsetMs || 0) / 1000)
        player.seek(parts[0].start, true)
        player.paused = false
        uncover.restart()
    }
    Timer { id: uncover; interval: 90; onTriggered: { late.stop(); page.slow = false; page.covered = false; page.named = true; naming.restart() } }
    Timer { id: naming; interval: 2600; onTriggered: page.named = false }
    Timer { id: late; interval: 900; onTriggered: page.slow = true }

    Rectangle { anchors.fill: parent; color: "#000000" }
    MpvPlayer {
        id: player
        anchors.fill: parent
        volume: 1
        Component.onCompleted: volume = Editor.listening()
        onLoadedChanged: if (loaded) { page.start() }
        onPositionChanged: page.follow()
        onPausedChanged: { page.follow(); if (!page.covered) { page.stir() } }
        // The last picture of some recordings comes before their length.
        onEnded: if (page.stage === "play" && !page.covered) { page.play(page.at + 1) }
        onFailed: if (patience.running && !loaded) { page.skip() }
    }
    function follow() {
        if (stage !== "play" || covered || !edit) { return }
        const last = parts[parts.length - 1]
        if (player.position >= last.end - 0.05) { play(at + 1); return }
        const to = Editor.playable(player.position)
        if (to > player.position + 0.01) { player.seek(to, true) }
    }
    Rectangle {
        anchors.fill: parent
        color: "#000000"
        opacity: page.covered ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.quiet ? 0 : 160 } }
    }

    Text {
        anchors.centerIn: parent
        visible: text !== ""
        text: page.note !== "" ? page.note : page.slow && page.stage === "play" ? "Opening the clip" : ""
        style: Text.Outline
        styleColor: "#66000000"
        color: page.light
        font.family: Theme.family
        font.pixelSize: 18
    }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        enabled: page.stage !== "end"
        cursorShape: page.controls ? Qt.ArrowCursor : Qt.BlankCursor
        // A picture that changes under a resting pointer says "moved" too.
        property point last: Qt.point(-1, -1)
        onPositionChanged: mouse => {
            if (Math.abs(mouse.x - last.x) + Math.abs(mouse.y - last.y) < 3) { return }
            last = Qt.point(mouse.x, mouse.y)
            page.stir()
        }
        onClicked: page.togglePlay()
        // Its first press has paused or played already: that is taken back.
        onDoubleClicked: { page.togglePlay(); page.toggleFull() }
        onWheel: wheel => page.loud(player.volume + (wheel.angleDelta.y > 0 ? 0.05 : -0.05))
    }

    // ---- The title, before the first clip and after the last ----------------
    Item {
        anchors.fill: parent
        visible: opacity > 0
        opacity: page.stage === "play" ? 0 : 1
        Behavior on opacity { NumberAnimation { duration: Theme.quiet ? 0 : 420; easing.type: Easing.InOutSine } }
        Rectangle { anchors.fill: parent; color: "#050506" }
        MoonriseArt { anchors.fill: parent; kind: "satin"; ground: "#050506" }
        Column {
            x: Math.round(parent.width * 0.06)
            width: parent.width - 2 * x
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: -parent.height * 0.06
            Text {
                id: big
                readonly property int largest: Math.round(Math.max(64, Math.min(page.width * 0.15, page.height * 0.34)))
                x: -Math.round(ink.tightBoundingRect.x)
                TextMetrics { id: ink; font: big.font; text: big.text.charAt(0) }
                width: parent.width - x
                rightPadding: Math.round(font.pixelSize * 0.14)
                text: page.name
                textFormat: Text.PlainText
                renderType: Text.NativeRendering
                color: page.light
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: text.length <= 11 ? largest : Math.max(44, Math.round(largest * Math.max(0.42, 11 / text.length)))
                lineHeight: 0.86
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                elide: Text.ElideRight
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            Text {
                topPadding: 10
                width: parent.width
                wrapMode: Text.WordWrap
                text: (page.clips.length === 1 ? "1 clip" : page.clips.length + " clips")
                      + (page.stage !== "end" || page.missing === 0 ? "" : page.missing < page.clips.length ? ", " + page.missing + " could not be played"
                         : page.missing === 1 ? ", and it could not be played" : ", and none of them could be played")
                color: page.light
                font.family: Theme.family
                font.pixelSize: 20
            }
            Item { width: 1; height: 30; visible: page.stage === "end" }
            Row {
                visible: page.stage === "end"
                spacing: 16
                SolidButton { id: again; text: "Play again"; icon: "restart"; onClicked: page.begin() }
                PlainButton { onPicture: true; anchors.verticalCenter: again.verticalCenter; text: "Back to the library"; size: 17; onClicked: page.leave(page.closed) }
            }
        }
    }

    // ---- The controls ---------------------------------------------------------
    Item {
        anchors.fill: parent
        opacity: page.controls && !(page.stage === "play" && page.covered && !page.awake) || page.named ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: Theme.quiet ? 0 : page.controls || page.named ? 160 : 400 } }
        MoonriseArt { visible: page.stage === "play"; anchors.fill: parent; kind: "scrim"; ground: "#000000" }

        PlainButton {
            id: leaving
            onPicture: true
            visible: page.controls
            x: 14
            y: 1
            text: "Library"
            icon: "back"
            tip: "Back to the library (Esc)"
            onClicked: page.leave(page.closed)
            HoverHandler { id: head }
        }

        Item {
            id: bar
            visible: page.stage === "play"
            HoverHandler { id: foot }
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.leftMargin: page.width < 1080 ? 24 : 40
            anchors.rightMargin: anchors.leftMargin
            height: 132
            Text {
                anchors.left: parent.left
                anchors.right: count.left
                anchors.rightMargin: 20
                anchors.bottom: pieces.top
                anchors.bottomMargin: 8
                // A clip with no name of its own is known by its time.
                readonly property bool named: !!page.clip && !(page.clip.title.indexOf(page.clip.game) === 0 && /\d{4}-\d{2}-\d{2} \d{2}-\d{2}-\d{2}( \(\d+\))?$/.test(page.clip.title))
                id: caption
                text: !page.clip ? "" : (page.mixed ? page.clip.game + ", " : "") + (named ? page.clip.title : Theme.day(page.clip.savedAt) + " " + Theme.clock(page.clip.savedAt))
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: page.light
                font.family: Theme.family
                font.pixelSize: 24
                font.weight: Font.DemiBold
            }
            Text {
                id: count
                anchors.right: parent.right
                anchors.bottom: pieces.top
                anchors.bottomMargin: 10
                text: page.clip ? (caption.named ? Theme.clock(page.clip.savedAt) + "   " : "") + (page.at + 1) + " of " + page.clips.length : ""
                color: page.light
                font.family: Theme.family
                font.pixelSize: 16
                font.features: { "tnum": 1 }
            }
            // One piece for each clip, filled as far as it has been seen.
            Row {
                id: pieces
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: buttons.top
                height: 22
                readonly property int gap: page.clips.length > 60 ? 1 : page.clips.length > 24 ? 2 : 4
                spacing: gap
                Repeater {
                    model: page.clips.length
                    Item {
                        id: piece
                        required property int index
                        width: (pieces.width - pieces.gap * (page.clips.length - 1)) / page.clips.length
                        height: pieces.height
                        Accessible.role: Accessible.Button
                        Accessible.name: "Clip " + (index + 1)
                        Accessible.onPressAction: page.play(index)
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width
                            height: over.containsMouse ? 6 : 3
                            color: "#80FFFAF3"
                            Behavior on height { NumberAnimation { duration: Theme.quiet ? 0 : 120 } }
                            Rectangle {
                                height: parent.height
                                color: page.at === piece.index ? Theme.accent : page.light
                                width: piece.index < page.at ? parent.width
                                     : piece.index > page.at || page.length <= 0 || page.covered ? 0
                                     : parent.width * Math.min(1, page.seen / page.length)
                            }
                        }
                        MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor;
                            // The clip that plays is gone to where it is pressed.
                            onClicked: mouse => piece.index === page.at ? page.seekTo(page.length * mouse.x / width) : page.play(piece.index) }
                    }
                }
            }
            Row {
                id: buttons
                visible: page.controls
                anchors.left: parent.left
                anchors.leftMargin: -10
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 18
                spacing: 2
                PlainButton { onPicture: true; icon: "prevTrack"; tip: "Previous clip (←). Shift+← goes back 5 seconds"; onClicked: page.back() }
                PlainButton { onPicture: true; icon: player.paused ? "play" : "pause"; filled: true; tip: player.paused ? "Play (Space)" : "Pause (Space)"; onClicked: page.togglePlay() }
                PlainButton { onPicture: true; icon: "nextTrack"; tip: "Next clip (→). Shift+→ goes on 5 seconds"; onClicked: page.next() }
            }
            Row {
                visible: page.controls
                anchors.right: parent.right
                anchors.rightMargin: -10
                anchors.bottom: buttons.bottom
                spacing: 2
                PlainButton { onPicture: true; icon: "star"; filled: page.starred; active: page.starred; tip: page.starred ? "Remove from favourites (F)" : "Add to favourites (F)"; onClicked: page.star() }
                PlainButton { onPicture: true; icon: "edit"; tip: "Edit this clip (E)"; onClicked: page.toEditor() }
                PlainButton { onPicture: true; icon: player.volume > 0 ? "volume" : "mute"; tip: player.volume > 0 ? "Mute (M)" : "Sound on (M)"; onClicked: page.mute() }
                PlainButton { onPicture: true; icon: "cinema"; active: page.full; tip: page.full ? "Leave full screen (F11)" : "Full screen (F11)"; onClicked: page.toggleFull() }
            }
        }
    }
    // To the editor; the window comes back to this clip afterwards.
    function toEditor() { leave(() => editing(clip, at)) }
    property real volumeBefore: 1
    function mute() {
        if (player.volume > 0) { volumeBefore = player.volume; loud(0) } else { loud(volumeBefore || 1) }
    }

    Keys.onPressed: event => {
        if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) { return }
        const once = !event.isAutoRepeat
        switch (event.key) {
        case Qt.Key_Escape: if (once) { if (full) { toggleFull() } else { leave(closed) } } break
        case Qt.Key_Space: case Qt.Key_K: if (once) { togglePlay() } break
        case Qt.Key_Right: case Qt.Key_L: if (event.modifiers & Qt.ShiftModifier) { seekTo(seen + 5) } else if (once) { next() } break
        case Qt.Key_Left: case Qt.Key_J: if (event.modifiers & Qt.ShiftModifier) { seekTo(seen - 5) } else if (once) { back() } break
        case Qt.Key_Up: loud(player.volume + 0.05); break
        case Qt.Key_Down: loud(player.volume - 0.05); break
        case Qt.Key_M: if (once) { mute() } break
        case Qt.Key_F: if (once) { star() } break
        case Qt.Key_E: if (once && stage === "play") { toEditor() } break
        case Qt.Key_F11: if (once) { toggleFull() } break
        default: return
        }
        event.accepted = true
    }
    Component.onCompleted: {
        const look = Qt.application.arguments.indexOf("--recap")
        const n = look >= 0 ? parseInt(Qt.application.arguments[look + 1]) : NaN
        if (startAt >= 0) { play(startAt) }
        else if (n > 0) { play(n - 1) }
        else if (Qt.application.arguments[look + 1] === "end") { finish() }
        // The first clip is opened behind the title.
        else if (clip) { player.paused = true; player.source = clip.path }
    }
}
