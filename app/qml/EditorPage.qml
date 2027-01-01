import QtQuick
import Zenith

// Both layouts own the same player, edit, export job and timeline.
FocusScope {
    id: page
    readonly property bool forma: Theme.editorOptIn
    FormaTrack { id: geometry; visible: false }
    readonly property var plan: forma ? geometry.layoutFor(width, height, recording.tracks.length) : []
    readonly property bool compact: !plan.length
    readonly property real inset: compact ? 16 : plan[2].x
    readonly property real topEdge: compact ? 44 : plan[1].y
    readonly property real dock: compact ? 117 + 43 * Math.max(1, Math.min(3, recording.tracks.length)) : plan[2].height
    readonly property real rail: compact ? 220 : plan[1].width
    readonly property real railX: compact ? width - inset - rail : plan[1].x
    readonly property real rowHeight: height - topEdge - dock - 8
    readonly property real barWidth: compact ? Math.min(510, width - 600) : plan[3].width
    readonly property int mixerLane: Math.max(37, Math.min(108, Math.round((height - 600) / 10 + 37),
        Math.floor((height * 0.47 - 134) / Math.max(1, Math.min(8, audioRows.count))) - 6))
    readonly property real mixerHeight: Math.min(height - topEdge - 176, Math.max(dock, timeline.implicitHeight + 54))
    readonly property real mixGap: compact ? 16 : 28
    readonly property real mixRail: Math.min(540, Math.max(300, width * 0.235))
    readonly property bool mixerView: mixing && !cinema
    readonly property bool guidesVisible: forma && !cinema && !mixing && toolPanel.tab === 2 && !unavailable
    readonly property real displayAspect: player.displayAspect || (recording.width && recording.height ? recording.width / recording.height : 16/9)
    // A FocusScope keeps its last focused child. Move to a concrete target
    // so completing a rename really returns letters and arrows to the editor.
    Item { id: editorKeys }
    function focusEditor() {
        if (forma) editorKeys.forceActiveFocus()
        else page.forceActiveFocus()
    }
    readonly property alias editorHeader: formaHeader
    readonly property alias exportDialog: exportSheet
    readonly property alias exportDock: exportButton
    function showExport() {
        if (volumeOwner?.wheelPending) finishHold()
        if (!forma || holding || scrubbing || cinema || confirmOriginal.open || saveProblem.open) return
        const current = page.Window.window?.activeFocusItem
        exportSheet.restore = current?.activeFocusOnTab ? current : null
        page.focusEditor()
        exportSheet.show(exporting.focusOptions)
    }
    readonly property alias inspector: toolPanel
    readonly property alias videoItem: player
    readonly property bool mixing: forma && expandedTracks
    function mix() {
        if (holding || scrubbing || cinema || exportSheet.open) return
        expandedTracks = !expandedTracks
        timelineView.contentY = 0
        page.focusEditor()
    }
    readonly property bool formaTransport: forma || Qt.application.arguments.includes("--forma-transport")
    readonly property bool formaPlaying: playPaint.painted
    readonly property bool formaTrimming: timeline.forma
    readonly property alias formaTimeline: timeline
    // Watch the whole editor, since a tab or modal may reflow the timeline
    // under the pointer without an actual movement.
    HoverHandler {
        enabled: page.forma
        blocking: false
        readonly property point pointer: point.scenePosition
        onPointerChanged: if (timeline) timeline.peekSuppressed = false
    }
    onMixingChanged: if (timeline) timeline.dismissPeek()
    Connections {
        target: toolPanel
        function onTabChanged() { timeline.dismissPeek() }
    }
    readonly property bool modalVisible: commands.open || exportSheet.open || confirmOriginal.open || saveProblem.open
    onModalVisibleChanged: if (timeline) timeline.dismissPeek()
    readonly property real formaProbe: timeline.timeAt(timeline.span / 2)
    property bool expandedTracks: Qt.application.arguments.includes("--forma-demo") && Qt.application.arguments.includes("--forma-expanded")
    readonly property real originalTracks: Math.min(timeline.implicitHeight + 24, page.height - 272)
    readonly property real compactTracks: Math.max(192, Math.round(page.height * 0.30))
    readonly property bool canExpand: Theme.feedback && originalTracks > compactTracks
    readonly property size videoSize: Qt.size(stage.width,stage.height)
    property bool cinema: Theme.feedback && Qt.application.arguments.includes("--forma-demo") && Qt.application.arguments.includes("--forma-cinema")
    readonly property real toastLift: cinema ? transport.height : 0
    // Only the chrome enters. The player, focus and timeline coordinates
    // are final on the first frame, even when changing modes in quick succession.
    property real arrival: 360
    property bool tracksOnly: false
    property int entrance: 0
    function arrive(tracks) {
        if (!Theme.feedback || Theme.quiet) return
        tracksOnly = tracks
        entrance++
        welcome.restart()
    }
    function reveal(delay, duration) {
        const t = Math.max(0, Math.min(1, (arrival - delay) / duration))
        return 1 - Math.pow(1 - t, 3)
    }
    NumberAnimation {
        id: welcome
        target: page
        property: "arrival"
        from: 0
        to: 360
        duration: 360
    }
    onCinemaChanged: {
        if (timeline) timeline.dismissPeek()
        if (welcome) arrive(false)
    }
    onExpandedTracksChanged: if (welcome && (page.forma || page.canExpand)) arrive(true)
    function toggleCinema() {
        if (!Theme.feedback || page.holding || page.scrubbing || exportSheet.open || confirmOriginal.open || saveProblem.open) return
        if (!cinema && solo >= 0) audition(-1)
        cinema = !cinema
        page.focusEditor()
    }
    required property var entry
    signal closed()
    // Another clip is to be opened in this one's place.
    signal openClip(var clip)
    signal say(string message)

    // The card is just an ID. Its cached path may already belong to a
    // different recording. Resolve media and edit from one live snapshot.
    readonly property var initial: opened()
    readonly property var recording: initial.clip || Object.assign({}, entry, {path: ""})
    property var edit: initial
    property string title: recording.title
    property int revision: 0
    // The pointer is dragging the playhead or a handle: playback does not
    // jump cuts while it does.
    property bool scrubbing: false
    // Playing the result: cut parts are skipped and it stops where the
    // result ends. Otherwise playback stops at the end of the part it is
    // in (`stopAt`), and playing again goes on with the next part.
    property bool previewing: false
    // Where playback that is not of the result stops: the end of the kept
    // part it is in or comes to next. Past the last one, the clip's end.
    property real stopAt: -1
    // A trim handle or a volume slider is held: nothing else edits meanwhile.
    property bool holding: false
    property Item volumeOwner: null
    property bool trimming: false
    readonly property alias audioRows: timeline.audioRows
    // Where the handle being dragged has put its edge, to land on exactly.
    property real edge: -1
    readonly property real frame: 1 / Math.max(1, recording.fps)
    property bool unavailable: false
    function checkSource() {
        if (!unavailable && Editor.sourceCurrent()) { return true }
        player.paused = true
        unavailable = true
        return false
    }
    Timer {
        interval: 4000
        repeat: true
        running: page.visible && !page.initial.missing && !page.unavailable
        onTriggered: page.checkSource()
    }

    // The clip's edit. A clip that has left the library (deleted from
    // another window) gets a plain stand-in, so the page can say so and
    // close instead of failing halfway.
    function opened() {
        const state = JSON.parse(Editor.open(entry.id))
        if (state.segments) { return state }
        return {
            missing: true, duration: entry.seconds, kept: entry.seconds, changed: false, canUndo: false, canRedo: false,
            segments: [{ start: 0, end: entry.seconds }], gains: entry.tracks.map(() => ({ volume: 1, muted: false })), audioOffsetMs: 0
        }
    }
    readonly property real previewHeight: stage.height
    readonly property string previewSource: player.source
    property alias exportPanel: exporting
    readonly property alias clipFeed: toolPanel.feedView
    readonly property alias saveBlocked: saveProblem.open
    property bool discardChanges: false
    function flush() {
        if (discardChanges) { return true }
        // A wheel gesture can still be open when Back, a different clip
        // or the window close button is pressed. Finish it before leaving
        // so a conflict can keep this page and its unsaved edit alive.
        syncRest.stop()
        if (Editor.held()) {
            finishHold()
            if (!edit.error) { return true }
        } else {
            const state = JSON.parse(Editor.settle())
            if (!state.error) { return true }
            page.say(state.error)
        }
        saveProblem.show()
        return false
    }
    Sheet {
        id: saveProblem
        onClosed: page.focusEditor()
        cue: "warning"
        title: "Unsaved edit"
        BodyText { width: parent.width; text: "The last edit could not be saved. Stay to try again, or leave without it." }
        actions: Row {
            spacing: 12
            Btn { forma: Theme.feedback; text: "Stay"; primary: true; onClicked: saveProblem.close() }
            Btn { forma: Theme.feedback; text: "Discard and leave"; onClicked: { syncRest.stop(); Editor.discard(); page.discardChanges = true; saveProblem.close(); page.closed() } }
        }
    }
    // Solo is monitor-only. Leave the persisted gains and export draft alone.
    property int solo: -1
    function gains() { return edit.gains.map((g, i) => g.muted || (solo >= 0 && solo !== i) ? 0 : g.volume) }
    function audition(index) {
        if (volumeOwner?.wheelPending) finishHold()
        if (holding || scrubbing || cinema) return
        solo = solo === index ? -1 : index
        player.setTrackGains(gains())
    }
    function channelPeak(i) {
        const wave = timeline.waves[i]
        if (!wave?.length) return -1
        const fraction = (player.position - timeline.sync / 1000) / timeline.duration
        if (fraction < 0 || fraction > 1) return 0
        const gain = edit.gains[i]
        if (!gain || gain.muted || (solo >= 0 && solo !== i)) return 0
        return wave[Math.min(wave.length - 1, Math.floor(fraction * wave.length))] * gain.volume
    }
    readonly property real peak: {
        if (!mixerView && !guidesVisible) return -1
        let peak = -1
        for (let i = 0; i < edit.gains.length; ++i) peak = Math.max(peak, channelPeak(i))
        return peak
    }
    function apply(state) {
        const previous = edit.segments
        const parts = edit.segments.length
        edit = JSON.parse(state)
        if (edit.error) { page.say(edit.error) }
        else if (page.formaTransport && edit.segments.length !== parts) {
            timeline.traceEdit(previous, edit.segments)
        }
        revision += 1
        // The parts were renumbered: what was chosen may be another part now.
        if (edit.segments.length !== parts || timeline.selected >= edit.segments.length) {
            timeline.selected = -1
            leavingPart = -1
        }
        player.setTrackGains(gains())
        player.setAudioDelay((edit.audioOffsetMs || 0) / 1000)
        // The part being played may end somewhere else now.
        stopAt = stopFor(player.position)
    }
    function stopFor(t) {
        const part = edit.segments.find(s => t < s.end - frame * 1.5)
        return part ? part.end : edit.duration
    }
    // Go to a time, as playback or the playhead: it stops at the end of
    // the part that time is in.
    function go(t, exact, fromScrub) {
        navigateTo(t, fromScrub)
        stopAt = stopFor(t)
        player.seek(t, exact)
    }
    function rename(name) {
        name = name.trim()
        if (name === "" || name === title) { return }
        const error = Library.rename(recording.id, name)
        if (error) { page.say(error); return }
        title = name
    }
    function copySource(approval) {
        if (!checkSource() || holding || !flush()) { return }
        const result = JSON.parse(Library.copyOriginals(JSON.stringify([recording.id]), approval || "", edit.changed))
        if (result.review) {
            confirmOriginal.review = result.review
            confirmOriginal.changed = result.changed
            confirmOriginal.show()
            return
        }
        say(result.error || "Copied the original recording.")
    }
    Sheet {
        id: confirmOriginal
        property string review: ""
        property bool changed: false
        title: "Copy original recording?"
        BodyText {
            width: parent.width
            text: (confirmOriginal.changed ? "The clip changed since you last reviewed it. " : "") +
                  "The original includes scenes you cut and audio you muted. Choose Export to share only the edited result."
        }
        actions: Row {
            spacing: 10
            Btn { forma: Theme.feedback; text: "Cancel"; primary: true; onClicked: confirmOriginal.close() }
            Btn { forma: Theme.feedback; text: "Copy original"; onClicked: { confirmOriginal.close(); page.copySource(confirmOriginal.review) } }
        }
        onClosed: page.focusEditor()
    }

    function outputTime(t) {
        let out = 0
        for (const s of edit.segments) {
            if (t < s.start) { break }
            out += Math.min(t, s.end) - s.start
        }
        return out
    }
    function togglePlay() {
        if (!player.paused) { player.paused = true; return }
        // Past the end of the result, there is no more of it to play.
        if (previewing && Editor.playable(player.position + 0.001) < 0) { previewing = false }
        if (!previewing) {
            // Stopped at the end of a part: go on with the next one, or
            // from the first again after the last.
            const at = player.position
            const parts = edit.segments
            const done = parts.findIndex(s => at >= s.end - frame * 1.5 && at <= s.end + frame * 0.5)
            if (done >= 0) { go(parts[(done + 1) % parts.length].start, true) }
            else if (at >= edit.duration - frame) { go(parts[0].start, true) }
            else { stopAt = stopFor(at) }
        }
        player.paused = false
    }
    // Play the result from its start, as it will be exported.
    function playResult() {
        if (solo >= 0) audition(-1)
        previewing = true
        go(edit.segments[0].start, true)
        player.paused = false
    }
    function splitHere() {
        finishHold()
        const parts = edit.segments.length
        apply(Editor.split(player.position))
        if (edit.segments.length === parts) {
            page.say("Nothing to split here: move the playhead into a kept part, away from its ends.")
        }
    }
    // An end of a part is held (a handle on the timeline), moved, and
    // let go: the picture follows it,
    // and the whole of it is one step to undo.
    function finishHold() {
        if (!holding) { return }
        if (trimming) { edgeRelease() } else { volumeRelease(volumeOwner) }
    }
    function edgeGrab() {
        finishHold()
        trimming = true
        holding = true
        scrubbing = true
        previewing = false
        player.paused = true
        Editor.grab()
    }
    function edgeMove(index, start, t) {
        if (!trimming) { return }
        edit = JSON.parse(start ? Editor.setStart(index, t) : Editor.setEnd(index, t))
        const s = edit.segments[index]
        edge = start ? s.start : Math.max(s.start, s.end - frame)
        // Nearest keyframe while dragging: fast enough to follow.
        player.seek(edge, false)
    }
    function edgeRelease() {
        if (!trimming) { return }
        apply(Editor.release())
        trimming = false
        scrubbing = false
        holding = false
        // Now the very frame the edge is on.
        player.seek(edge >= 0 ? edge : player.position, true)
        edge = -1
    }
    // While a volume slider moves, the slider, the waveform and what is
    // heard follow each step; the export plans are worked out on release.
    function volumeGrab(owner = null) {
        finishHold()
        volumeOwner = owner
        holding = true
        Editor.grab()
    }
    function volumeMove(track, volume, owner = null) {
        if (!holding || trimming || owner !== volumeOwner) { return }
        edit = JSON.parse(Editor.setVolume(track, volume))
        player.setTrackGains(gains())
    }
    function volumeRelease(owner = null) {
        if (!holding || trimming || owner !== volumeOwner) { return }
        if (owner) { owner.cancelWheelTimer() }
        volumeOwner = null
        apply(Editor.release())
        holding = false
    }
    function toggleMute(track) {
        finishHold()
        apply(Editor.setMuted(track, !edit.gains[track].muted))
    }
    function undoEdit() { finishHold(); apply(Editor.undo()) }
    function redoEdit() { finishHold(); apply(Editor.redo()) }
    // The sound a step later or earlier. Steps that follow one another (the
    // wheel's notches, a key held down) are one step to undo and one write
    // to the library, when they come to rest: until then only what is seen
    // and heard follows, as with a volume slider.
    function syncMove(ms) {
        finishHold()
        edit = JSON.parse(Editor.setAudioOffset(ms))
        player.setAudioDelay((edit.audioOffsetMs || 0) / 1000)
        syncRest.restart()
    }
    Timer { id: syncRest; interval: 600; onTriggered: page.apply(Editor.settle()) }
    // The part the playhead is in starts (or ends) where the playhead is:
    // what is before (or after) it in that part is cut away.
    function trimHere(start) {
        finishHold()
        const at = player.position
        const index = edit.segments.findIndex(s => at >= s.start && at < s.end)
        if (index < 0) {
            page.say("Move the playhead into a kept part first.")
            return
        }
        const kept = edit.kept
        // Ending here keeps the frame that is showing.
        apply(start ? Editor.setStart(index, at) : Editor.setEnd(index, at + frame))
        if (Math.abs(edit.kept - kept) < 0.0005) { page.say(start ? "The part already starts here." : "The part already ends here.") }
        else if (!start) { player.paused = true; go(Math.max(0, edit.segments[index].end - frame), true) }
    }
    // Go to the cut before the playhead (-1) or after it (1): where a
    // kept part starts, or its last frame.
    function toCut(way) {
        const at = player.position
        const cuts = []
        for (const s of edit.segments) { cuts.push(s.start, Math.max(s.start, s.end - frame)) }
        const next = way > 0 ? cuts.find(c => c > at + frame * 0.5) : cuts.reverse().find(c => c < at - frame * 0.5)
        if (next === undefined) { return }
        player.paused = true
        previewing = false
        go(next, true)
    }
    // Keep the frame that is showing as a picture beside the clip, and
    // put it on the clipboard to paste.
    function saveFrame() {
        if (!checkSource()) { return "" }
        player.paused = true
        const dir = recording.path.replace(/[\\/][^\\/]*$/, "")
        const slash = recording.path.indexOf("\\") >= 0 ? "\\" : "/"
        // The clip's name, without what a file's name cannot hold.
        const name = (title.replace(/[\\/:*?"<>|]/g, " ").trim() || "Clip") + " at " + Theme.timecode(player.position).replace(":", "-") + ".png"
        const file = dir + slash + name
        if (!player.saveFrame(file)) {
            page.say("The frame could not be saved.")
            return ""
        }
        Library.copyToClipboard(file)
        page.say("Frame saved beside the clip and copied.")
        return file
    }
    // Manual navigation supersedes an explicit double-click or handle selection.
    // mpv seeks asynchronously. Never delete the old part while crossing a cut.
    function partAt(t) { return edit.segments.findIndex(s => t >= s.start && t < s.end) }
    readonly property int playheadPart: partAt(player.position)
    property int leavingPart: -1
    onPlayheadPartChanged: if (playheadPart !== leavingPart) leavingPart = -1
    function navigateTo(t, fromScrub) {
        if (!fromScrub) timeline.selected = -1
        leavingPart = partAt(t) === playheadPart ? -1 : playheadPart
    }
    function stepFrame(direction) {
        player.paused = true
        navigateTo(Math.max(0, Math.min(edit.duration - frame, player.position + direction * frame)))
        player.step(direction)
    }
    readonly property int removalIndex: timeline.selected >= 0 ? timeline.selected
        : leavingPart >= 0 ? -1 : playheadPart
    readonly property string removeLabel: removalIndex >= 0 && edit.segments.length > 1
        ? "Remove part " + (removalIndex + 1) : "Remove part"
    function removeSelected(given) {
        finishHold()
        const index = given !== undefined && given >= 0 ? given : removalIndex
        if (edit.segments.length <= 1) {
            page.say("Split the clip first (S), then remove a part.")
        } else if (index >= 0) {
            apply(Editor.remove(index))
            timeline.selected = -1
        } else if (leavingPart >= 0) {
            page.say("Wait for the playhead to reach the next part.")
        } else {
            page.say("Move the playhead into the part to remove, or take hold of one of its handles.")
        }
    }

    // `--keep-frame` keeps a frame as a picture a moment after opening,
    // for checking that it can be.
    Timer {
        interval: 1500
        running: Qt.application.arguments.indexOf("--keep-frame") >= 0
        onTriggered: page.saveFrame()
    }

    // `--hop` goes on to the library's next clip a moment after opening,
    // for checking that one clip can be left for another.
    Timer {
        interval: 1500
        running: Qt.application.arguments.indexOf("--hop") >= 0
        onTriggered: {
            const clips = toolPanel.clips
            const next = clips[clips.findIndex(c => c.id === page.recording.id) + 1]
            if (next) { page.openClip(next) }
        }
    }
    // `--split 1.5` splits the clip there a moment after opening, for a
    // look at a clip that is cut.
    Timer {
        readonly property int at: Qt.application.arguments.indexOf("--split")
        interval: 1200
        running: at >= 0
        onTriggered: page.apply(Editor.split(parseFloat(Qt.application.arguments[at + 1])))
    }

    focus: true
    // Closing with a handle still held: the drag ends as one undo step.
    Component.onDestruction: { if (Editor.held()) { Editor.release() } Editor.settle() }
    Component.onCompleted: {
        forceActiveFocus()
        if (edit.missing) {
            // Once the window has this page in hand, so it hears the close.
            Qt.callLater(() => { page.say("This clip is no longer in the library."); page.closed() })
            return
        }
        player.setTrackGains(gains())
        player.setAudioDelay((edit.audioOffsetMs || 0) / 1000)
        page.arrive(false)
        player.volume = Editor.listening()
        // `--zoom 3` opens zoomed in, for checking the timeline's look.
        const at = Qt.application.arguments.indexOf("--zoom")
        if (at >= 0) { Qt.callLater(() => timeline.zoomTo(parseFloat(Qt.application.arguments[at + 1]), 300)) }
    }
    Keys.onPressed: event => {
        if (commands.open || exportSheet.open || confirmOriginal.open || saveProblem.open) { return }
        // Typing in a field: its keys are not shortcuts. Enter and Escape
        // leave the field, so the shortcuts work again.
        const focused = page.Window.window?.activeFocusItem
        if (focused && focused !== page && focused.cursorPosition !== undefined) {
            if (focused.inputMethodComposing) return
            if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Escape) {
                page.focusEditor()
                event.accepted = true
            }
            return
        }
        // An action may have moved focus here while the key was still held.
        // Consume its repeats without starting another action or ending a drag.
        if (event.isAutoRepeat && ![Qt.Key_Left, Qt.Key_Right, Qt.Key_Up, Qt.Key_Down].includes(event.key)) {
            event.accepted = true
            return
        }
        if (volumeOwner?.wheelPending) { finishHold() }
        // A handle or slider is held: an edit now would pull the part out
        // from under the pointer, so the keys wait.
        if (page.holding || (forma && page.scrubbing)) {
            event.accepted = true
            return
        }
        const ctrl = event.modifiers & Qt.ControlModifier
        const shift = event.modifiers & Qt.ShiftModifier
        if (forma && !cinema && event.modifiers === Qt.ControlModifier && event.key === Qt.Key_E) {
            showExport()
        } else if (forma && !cinema && event.modifiers === Qt.ControlModifier && event.key === Qt.Key_K) {
            commands.show()
        } else if (forma && !cinema && event.modifiers === Qt.NoModifier && [Qt.Key_M, Qt.Key_V].includes(event.key)) {
            if (event.key === Qt.Key_M) mix()
            else { if (mixing) mix(); toolPanel.tab = 2 }
        } else if (Theme.feedback && event.key === Qt.Key_C && event.modifiers === Qt.NoModifier) {
            page.toggleCinema()
        } else if (page.cinema && event.key === Qt.Key_Escape) { page.toggleCinema() }
        else if (page.cinema && [Qt.Key_S,Qt.Key_Q,Qt.Key_W,Qt.Key_Delete,Qt.Key_Backspace,Qt.Key_Z,Qt.Key_Y].includes(event.key)) { event.accepted = true; return }
        else if (event.key === Qt.Key_Space) { togglePlay() }
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { playResult() }
        else if (event.key === Qt.Key_S && !ctrl) { splitHere() }
        else if (event.key === Qt.Key_Q && !ctrl) { trimHere(true) }
        else if (event.key === Qt.Key_W && !ctrl) { trimHere(false) }
        else if (event.key === Qt.Key_Up) { toCut(-1) }
        else if (event.key === Qt.Key_Down) { toCut(1) }
        else if (event.key === Qt.Key_Delete || event.key === Qt.Key_Backspace) { removeSelected() }
        else if (event.key === Qt.Key_Z && ctrl && shift) { redoEdit() }
        else if (event.key === Qt.Key_Z && ctrl) { undoEdit() }
        else if (event.key === Qt.Key_Y && ctrl) { redoEdit() }
        else if (event.key === Qt.Key_Left || event.key === Qt.Key_Right) {
            const direction = event.key === Qt.Key_Left ? -1 : 1
            if (shift) {
                player.paused = true
                go(player.position + direction, true)
            } else stepFrame(direction)
        }
        else if (event.key === Qt.Key_Home) { go(edit.segments[0].start, true) }
        else if (event.key === Qt.Key_End) { player.paused = true; go(edit.segments[edit.segments.length - 1].end - page.frame, true) }
        else if (event.key === Qt.Key_Escape) { page.closed() }
        else { return }
        event.accepted = true
    }

    Rectangle {
        anchors.fill: parent
        visible: page.forma
        z: -1
        color: page.cinema ? "black" : Theme.bg
        gradient: page.cinema || Theme.moonrise || Theme.customBackground ? null : editorBackdrop
        Gradient {
            id: editorBackdrop
            GradientStop { position: 0; color: Theme.bg }
            GradientStop { position: 0.21; color: Theme.backdropGlow }
            GradientStop { position: 0.56; color: Theme.backdropShade }
            GradientStop { position: 1; color: Theme.bg }
        }
    }
    FormaHeader {
        id: formaHeader
        visible: page.forma && !page.cinema
        enabled: !exportSheet.open
        x: page.inset
        // The standalone editor and system-decorated windows use the full row.
        readonly property real caption: page.parent && "captionWidth" in page.parent ? page.parent.captionWidth : 0
        width: parent.width - x - Math.max(x, caption ? caption + 12 : 0)
        height: page.topEdge
        title: page.title
        game: page.recording.game || ""
        savedAt: page.recording.savedAt || 0
        fps: page.recording.fps
        favorite: toolPanel.favorite
        listening: player.volume
        edited: !!page.edit.changed && !page.mixing
        kept: page.edit.kept || 0
        mixing: page.mixing
        solo: page.solo >= 0
        onClearSolo: page.audition(-1)
        onCommands: if (!page.holding && !page.scrubbing) commands.show()
        onBack: { page.focusEditor(); page.closed() }
        onRename: name => page.rename(name)
        onStar: toolPanel.star()
        onCinema: page.toggleCinema()
        onListen: value => player.volume = value
        onReview: { page.focusEditor(); page.playResult() }
        onDone: page.focusEditor()
    }
    Item {
        id: header
        opacity: page.tracksOnly ? 1 : 0.62 + 0.38 * page.reveal(0, 180)
        visible: !page.forma && !page.cinema
        height: page.cinema ? 0 : 56
        Btn {
            id: watch
            visible: Theme.feedback
            forma: true
            anchors.right: parent.right
            anchors.rightMargin: 16
            anchors.verticalCenter: parent.verticalCenter
            implicitHeight: 32
            icon: "cinema"
            text: "Cinema"
            tip: "Show the video without editing panels (C)"
            onClicked: page.toggleCinema()
        }
        anchors.left: parent.left
        anchors.right: side.left
        IconButton {
            id: back
            shell: Theme.shell
            x: 16
            anchors.verticalCenter: parent.verticalCenter
            icon: "back"
            tip: "Back to the library (Esc)"
            onClicked: page.closed()
        }
        Btn {
            id: trackView
            visible: page.canExpand
            enabled: !page.holding
            forma: true
            anchors.right: watch.left
            anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            implicitHeight: 32
            icon: page.width < 1120 ? "" : "tracks"
            text: page.expandedTracks ? "Compact tracks" : "Expand tracks"
            tip: page.expandedTracks ? "Give the picture more room" : "Give the timeline more room"
            onClicked: {
                page.expandedTracks = !page.expandedTracks
                page.focusEditor()
            }
        }
        Btn {
            id: review
            visible: page.edit.changed
            anchors.right: trackView.visible ? trackView.left : watch.visible ? watch.left : parent.right
            anchors.rightMargin: 16
            anchors.verticalCenter: parent.verticalCenter
            implicitHeight: 32
            text: page.canExpand && header.width < 740 ? "Preview" : "Preview edit · " + Theme.timecode(page.edit.kept || 0)
            onClicked: { page.focusEditor(); page.playResult() }
        }
        Column {
            anchors.left: back.right
            anchors.leftMargin: 10
            anchors.right: review.visible ? review.left : trackView.visible ? trackView.left : watch.visible ? watch.left : parent.right
            anchors.rightMargin: 14
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2
            Item {
                width: parent.width
                height: 20
                Text {
                    id: titleText
                    visible: !titleEdit.visible
                    width: Math.min(implicitWidth, parent.width)
                    text: page.title
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: titleArea.containsMouse ? Theme.action : Theme.text
                    font.family: Theme.family
                    font.pixelSize: Theme.shell ? 16 : 15
                    font.weight: Font.DemiBold
                    MouseArea {
                        id: titleArea
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.IBeamCursor
                        onClicked: { titleEdit.text = page.title; titleEdit.visible = true; titleEdit.forceActiveFocus(); titleEdit.selectAll() }
                    }
                    Tip { shown: titleArea.containsMouse; text: "Rename" }
                }
                TextInput {
                    id: titleEdit
                    Accessible.name: "Clip title"
                    visible: false
                    width: parent.width
                    color: Theme.text
                    selectionColor: Theme.action
                    selectedTextColor: Theme.actionInk
                    selectByMouse: true
                    clip: true
                    font: titleText.font
                    function finish(keep) {
                        if (!visible) { return }
                        const returnFocus = activeFocus
                        visible = false
                        if (keep) { page.rename(text) }
                        if (returnFocus) page.focusEditor()
                    }
                    Keys.onPressed: event => {
                        if (inputMethodComposing) return
                        if (event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter && event.key !== Qt.Key_Escape) return
                        event.accepted = true
                        if (!event.isAutoRepeat) finish(event.key !== Qt.Key_Escape)
                    }
                    onActiveFocusChanged: if (!activeFocus) { finish(true) }
                }
            }
            Text {
                width: parent.width
                elide: Text.ElideRight
                text: page.recording.game + "  ·  " + Theme.day(page.recording.savedAt) + " " + Theme.clock(page.recording.savedAt)
                textFormat: Text.PlainText
                color: Theme.textFaint
                font.family: Theme.family
                font.pixelSize: Theme.small
            }
        }
    }

    Rectangle {
        id: stage
        x: page.cinema ? 0 : page.forma ? page.inset : 20
        y: page.cinema ? 0 : !page.forma ? header.height : page.mixing ? page.topEdge : page.compact ? page.topEdge : page.plan[0].y
        width: page.cinema ? parent.width : !page.forma ? side.x - 40 :
               page.mixing ? Math.min(height * 16/9, parent.width - 2*x - page.mixGap - page.mixRail) :
               page.compact ? page.railX - x - 16 : Math.round(page.plan[0].width)
        height: page.cinema ? transport.y : !page.forma ? transport.y - y :
                page.mixing ? transport.y - page.topEdge - 10 : page.compact ? page.rowHeight : page.plan[0].height
        color: "#000000"
        clip: true

        MpvPlayer {
            id: player
            // A new item size allocates a new OpenGL framebuffer. During a
            // resize, reuse the last one and scale its *picture* uniformly.
            // The stage clips any excess black bars. The final frame is
            // rendered at native size, with the same bounds as the guides.
            property size raster: Qt.size(0, 0)
            readonly property size viewport: Qt.size(stage.width, stage.height)
            function fitRaster() { raster = viewport }
            Component.onCompleted: fitRaster()
            onViewportChanged: if (page.forma && settleRaster) settleRaster.restart()
            Timer { id: settleRaster; interval: 100; onTriggered: player.fitRaster() }
            // Subtract before centering. Rounding the two centers separately
            // can leave a half-pixel translation on an odd-height Mixer.
            x: (stage.width - width) / 2
            y: (stage.height - height) / 2
            width: page.forma && raster.width > 0 ? raster.width : stage.width
            height: page.forma && raster.height > 0 ? raster.height : stage.height
            scale: page.forma && width > 0 && height > 0
                ? Math.min(stage.width, stage.height * page.displayAspect) / Math.min(width, height * page.displayAspect)
                : 1
            source: page.unavailable ? "" : page.recording.path
            visible: !page.unavailable
            onLoadedChanged: if (loaded) { seek(page.edit.segments.length ? page.edit.segments[0].start : 0, true) }
            onPositionChanged: {
                if (page.scrubbing || paused) { return }
                if (!page.previewing) {
                    // The end of the part: stop on its last frame.
                    if (page.stopAt >= 0 && page.stopAt < page.edit.duration - page.frame && position >= page.stopAt - page.frame * 0.5) {
                        paused = true
                        if (position >= page.stopAt) { seek(Math.max(0, page.stopAt - page.frame), true) }
                    }
                    return
                }
                const next = Editor.playable(position)
                if (next < 0) {
                    paused = true
                    page.previewing = false
                } else if (next - position > 0.02) {
                    seek(next, true)
                }
            }
            onEnded: paused = true
            onFailed: reason => page.say("This clip cannot be played: " + reason)
        }
        // The picture is drawn with OpenGL and nothing else. Where that
        // does not start, the stage would stay black without a word: after
        // a few seconds it says so. (It goes again should the picture come,
        // as after a window that was opened minimised is shown.)
        Timer { id: pictureWait; interval: 5000; running: !player.canDraw }
        Text {
            visible: page.unavailable || (!player.canDraw && !pictureWait.running)
            anchors.centerIn: parent
            width: Math.min(parent.width - 48, 520)
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            text: page.unavailable ? "This recording moved or is unavailable. Reopen it from the library." :
                  "The picture could not be started. Zenith shows video with OpenGL, which this computer's graphics driver did not provide. The clip can still be exported."
            // On black whatever the window's colour: light, always.
            color: "#EEF4F6"
            font.family: Theme.family
            font.pixelSize: Theme.body
            lineHeight: 1.3
        }
        FrameGuides {
            visible: page.guidesVisible
            aspect: page.displayAspect
            grid: toolPanel.grid
            shape: toolPanel.frameShape
            timecode: toolPanel.timecode
            position: player.position
        }
        // Corner masks leave the native OpenGL image on its own surface.
        Repeater {
            model: page.forma && !page.cinema ? 4 : 0
            Canvas {
                required property int index
                width: 18; height: 18
                x: index % 2 ? stage.width - width : 0
                y: index >= 2 ? stage.height - height : 0
                rotation: [0,90,270,180][index]
                readonly property color backing: Theme.backdropAt((stage.y + y + height/2) / Math.max(1, page.height))
                onBackingChanged: requestPaint()
                onPaint: {
                    const ctx = getContext("2d")
                    ctx.clearRect(0,0,width,height)
                    ctx.fillStyle = backing
                    ctx.beginPath(); ctx.moveTo(0,0); ctx.lineTo(18,0)
                    ctx.arc(18,18,18,-Math.PI/2,-Math.PI,true); ctx.closePath(); ctx.fill()
                }
            }
        }
        MouseArea { anchors.fill: parent; onClicked: { page.focusEditor(); page.togglePlay() } }
    }

    Item {
        id: mixerPanel
        visible: page.mixerView
        x: stage.x + stage.width + page.mixGap
        width: Math.max(0, page.width - page.inset - x)
        y: stage.y
        height: stage.height
        MixerChannels {
            anchors.fill: parent
            editor: page
            panel: exporting
        }
    }

    // The marks of a viewfinder, just outside the picture's corners.
    Item {
        visible: !page.cinema && !page.formaTransport
        anchors.fill: stage
        anchors.margins: -7
        Brackets {}
    }

    Item {
        id: transport
        opacity: 0.55 + 0.45 * page.reveal(0, 210)
        height: page.forma ? (page.cinema ? 60 : 38) : 56
        anchors.bottom: page.cinema ? parent.bottom : bottom.top
        anchors.left: parent.left
        anchors.right: page.forma || page.cinema ? parent.right : side.left
        anchors.leftMargin: page.forma ? page.inset : 20
        anchors.rightMargin: anchors.leftMargin
        FormaBar {
            id: bar
            visible: page.forma
            anchors.fill: parent
            barWidth: page.cinema ? Math.min(510, width - 300) : page.barWidth
            barX: (width - barWidth) / 2 + (page.cinema ? 0 : 10)
            barY: (height - 38)/2
            tracks: page.audioRows.count
            cinema: page.cinema
            mixing: page.mixing
            position: page.previewing ? page.outputTime(player.position) : player.position
            duration: page.previewing ? page.edit.kept : page.edit.duration
            kept: page.edit.changed && Math.abs(page.edit.kept - page.edit.duration) > 0.05
                ? Theme.duration(page.edit.kept) + " of " + Theme.duration(page.edit.duration) + " kept" : ""
            onMixer: page.mix()
        }
        // Three groups: the time, the player's buttons, the editing. As
        // the window gets small they are kept from running into each
        // other: the buttons lose their words, the player's outer buttons
        // go (their keys stay), then the second time, then zooming
        // is left to Ctrl and the wheel. The volume's number is only for
        // wide windows.
        readonly property bool tight: page.forma || width < 1470
        readonly property bool narrow: width < 900
        readonly property bool small: width < 700
        // At smaller widths the same commands stay available via Ctrl+K.
        readonly property bool extended: page.forma && bar.barWidth >= 450
        readonly property real editRoom: width - bar.barX - bar.barWidth
        readonly property bool trimButtons: !page.forma || editRoom >= 400
        readonly property bool showZoom: !page.forma || editRoom >= 325
        // How many buttons are on each side of play.
        readonly property int flanks: width >= 1180 ? 3 : width >= 1000 ? 2 : width >= 780 ? 1 : 0

        Row {
            id: times
            visible: !page.forma
            anchors.verticalCenter: parent.verticalCenter
            spacing: 12
            // Where playback is, as a camera burns the time into a picture.
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: clock.implicitWidth + 20
                height: 32
                radius: 2
                color: "#000000"
                border.color: Theme.line
                Text {
                    id: clock
                    anchors.centerIn: parent
                    text: Theme.timecode(page.previewing ? page.outputTime(player.position) : player.position)
                    // On black whatever the window's colour: light, always.
                    color: page.previewing ? Theme.accent : "#EEF4F6"
                    font.family: Theme.monoFamily
                    font.pixelSize: 16
                    font.features: { "tnum": 1 }
                }
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                visible: !transport.narrow
                text: {
                    const cut = transport.width >= 1640 && page.edit.changed && Math.abs(page.edit.kept - page.edit.duration) > 0.05
                    if (page.previewing) { return "/  " + Theme.timecode(page.edit.kept || 0) + (cut ? "   of " + Theme.timecode(page.edit.duration) : "") }
                    return "/  " + Theme.timecode(page.edit.duration || 0) + (cut ? "   " + Theme.timecode(page.edit.kept || 0) + " kept" : "")
                }
                color: Theme.textFaint
                font.family: Theme.monoFamily
                font.pixelSize: Theme.body
                font.features: { "tnum": 1 }
            }
        }
        // The player: play in the middle, and on each side of it a frame,
        // a cut, and the start or the end, nearest first. In the middle of
        // the bar while there is room; otherwise between the other two.
        component TransportButton: IconButton {
            id: button
            property bool boxed: page.forma && parent !== playing
            implicitWidth: parent === playing && playing.compressed ? 30 : 34
            FormaSkin { active: boxed; kind: "capsule"; z: -1 }
            externalPaint: face.painted
            FormaSkin {
                id: face
                active: page.formaTransport && button.visible
                kind: "transport"
                model: ({icon: button.icon, selected: button.active, entrance: page.entrance})
                over: button.formaHover ? 1 : 0
                down: button.formaPressed ? 1 : 0
            }
        }
        Row {
            id: playing
            y: (page.forma ? bar.barY + 19 : parent.height/2) - height/2
            x: page.forma ? bar.barX + (bar.barWidth - width)/2 : Math.round(Math.max(times.width + 12, Math.min((parent.width - width) / 2, editing.x - 12 - width)))
            // Lose the frame pair first. Keep restart and end on their own sides.
            readonly property bool compressed: page.forma && bar.barWidth < 360
            spacing: compressed ? 0 : 4
            TransportButton {
                anchors.verticalCenter: parent.verticalCenter
                visible: page.forma || transport.flanks >= 3
                icon: "restart"
                active: page.previewing
                tip: page.edit.changed ? "Play the result from its start (Enter)" : "Play from the start (Enter)"
                onClicked: { page.focusEditor(); page.playResult() }
            }
            TransportButton {
                anchors.verticalCenter: parent.verticalCenter
                visible: page.forma || transport.flanks >= 2
                icon: "prevCut"
                tip: "To the cut before (Up)"
                onClicked: { page.focusEditor(); page.toCut(-1) }
            }
            TransportButton {
                anchors.verticalCenter: parent.verticalCenter
                visible: page.forma ? transport.extended : transport.flanks >= 1
                icon: "prevFrame"
                tip: "A frame back (Left)"
                onClicked: { page.focusEditor(); page.stepFrame(-1) }
            }
            Item { width: 2; height: 1; visible: page.forma ? transport.extended : transport.flanks >= 1 }
            KeyButton {
                id: playButton
                width: page.forma ? 34 : 44
                height: width
                activeFocusOnTab: page.forma
                onKeyActivated: page.togglePlay()
                FocusRing {}
                radius: Theme.radius
                color: playPaint.painted ? "transparent" : playArea.containsMouse || playButton.keyDown ? Theme.actionHover : Theme.action
                Accessible.role: Accessible.Button
                Accessible.name: player.paused ? "Play" : "Pause"
                Accessible.onPressAction: page.togglePlay()
                FormaSkin {
                    id: playPaint
                    active: page.formaTransport
                    kind: "play"
                    action: true
                    model: ({playing: !player.paused, entrance: page.entrance})
                    over: playArea.containsMouse || playButton.activeFocus ? 1 : 0
                    down: playArea.pressed || playButton.keyDown ? 1 : 0
                }
                Icon {
                    visible: !playPaint.painted
                    anchors.centerIn: parent
                    anchors.horizontalCenterOffset: player.paused ? 1 : 0
                    name: player.paused ? "play" : "pause"
                    filled: player.paused
                    size: 20
                    color: Theme.actionInk
                }
                MouseArea { id: playArea; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { page.focusEditor(); page.togglePlay() } }
                Tip { shown: playArea.containsMouse; text: player.paused ? "Play (Space)" : "Pause (Space)" }
            }
            Item { width: 2; height: 1; visible: page.forma ? transport.extended : transport.flanks >= 1 }
            TransportButton {
                anchors.verticalCenter: parent.verticalCenter
                visible: page.forma ? transport.extended : transport.flanks >= 1
                icon: "nextFrame"
                tip: "A frame on (Right)"
                onClicked: { page.focusEditor(); page.stepFrame(1) }
            }
            TransportButton {
                anchors.verticalCenter: parent.verticalCenter
                visible: page.forma || transport.flanks >= 2
                icon: "nextCut"
                tip: "To the cut after (Down)"
                onClicked: { page.focusEditor(); page.toCut(1) }
            }
            TransportButton {
                anchors.verticalCenter: parent.verticalCenter
                visible: page.forma || transport.flanks >= 3
                icon: "last"
                tip: "To the end (End)"
                onClicked: { page.focusEditor(); player.paused = true; page.go(page.edit.segments[page.edit.segments.length - 1].end - page.frame, true) }
            }
        }
        Row {
            id: editing
            Btn {
                visible: page.cinema
                anchors.verticalCenter: parent.verticalCenter
                forma: true
                text: "Exit cinema"
                icon: "x"
                tip: "Restore the editor (C or Esc)"
                onClicked: page.toggleCinema()
            }
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: transport.small ? 4 : 8
            // What is done to the clip, and taking it back, over the
            // tracks it is done to.
            Row {
                anchors.verticalCenter: parent.verticalCenter
                visible: !page.cinema
                spacing: 2
                TransportButton { icon: "undo"; tip: "Undo (Ctrl+Z)"; enabled: !!page.edit.canUndo || !!page.volumeOwner?.wheelPending; onClicked: { page.focusEditor(); page.undoEdit() } }
                TransportButton { icon: "redo"; tip: "Redo (Ctrl+Shift+Z)"; enabled: !!page.edit.canRedo && !page.holding; onClicked: { page.focusEditor(); page.redoEdit() } }
                Item { width: 6; height: 1 }
                TransportButton { visible: transport.trimButtons; icon: "startHere"; tip: "The part starts at the playhead (Q)"; onClicked: { page.focusEditor(); page.trimHere(true) } }
                TransportButton { visible: transport.trimButtons; icon: "endHere"; tip: "The part ends at the playhead (W)"; onClicked: { page.focusEditor(); page.trimHere(false) } }
            }
            Btn {
                forma: page.formaTransport
                anchors.verticalCenter: parent.verticalCenter
                visible: !page.cinema
                icon: "split"
                text: transport.tight ? "" : "Split"
                tip: "Split at the playhead (S)"
                onClicked: { page.focusEditor(); page.splitHere() }
            }
            Btn {
                forma: page.formaTransport
                anchors.verticalCenter: parent.verticalCenter
                destructive: page.formaTransport
                visible: !page.cinema
                icon: "trash"
                text: transport.tight ? "" : "Remove part"
                tip: page.removeLabel + " (Delete)"
                Accessible.name: tip
                enabled: page.edit.segments.length > 1 && page.removalIndex >= 0
                onClicked: { page.focusEditor(); page.removeSelected() }
            }
            // Zooming the timeline under this bar.
            Row {
                anchors.verticalCenter: parent.verticalCenter
                visible: !page.cinema && !transport.small
                spacing: 2
                Item { width: 6; height: 1 }
                TransportButton {
                    icon: "minus"
                    tip: "Zoom the timeline out"
                    enabled: timeline.zoom > 1
                    onClicked: { page.focusEditor(); timeline.zoomTo(timeline.zoom / 1.6, timeline.cx(timeline.position) - timeline.scroll) }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: transport.showZoom
                    width: page.forma ? 36 : 30
                    horizontalAlignment: Text.AlignHCenter
                    text: "\u00d7" + (timeline.zoom >= 10 ? Math.round(timeline.zoom) : timeline.zoom.toFixed(1))
                    color: timeline.zoom > 1.01 ? Theme.textDim : Theme.textFaint
                    font.family: Theme.monoFamily
                    font.pixelSize: 11
                    font.features: { "tnum": 1 }
                }
                TransportButton {
                    icon: "plus"
                    tip: "Zoom the timeline in (Ctrl + wheel)"
                    enabled: timeline.zoom < timeline.maxZoom
                    onClicked: { page.focusEditor(); timeline.zoomTo(timeline.zoom * 1.6, timeline.cx(timeline.position) - timeline.scroll) }
                }
            }
            Item { visible: !page.forma; width: transport.small ? 2 : 8; height: 1 }
            Icon { visible: !page.forma; anchors.verticalCenter: parent.verticalCenter; name: "volume"; pixel: page.formaTransport; size: 16; color: Theme.textFaint }
            Slider {
                id: listening
                visible: !page.forma
                shell: page.formaTransport
                anchors.verticalCenter: parent.verticalCenter
                width: transport.width >= 1560 ? 90 : 64
                modelValue: player.volume * 100
                to: 100
                unit: "%"
                wheelStep: 1
                fill: Theme.textDim
                onMoved: v => player.volume = v / 100
                // Kept for the next clip.
                onReleased: Editor.setListening(player.volume)
                Accessible.name: "Playback volume"
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                visible: !page.forma && transport.width >= 1560
                width: 34
                horizontalAlignment: Text.AlignRight
                text: Math.round(player.volume * 100) + "%"
                color: Theme.textFaint
                font.family: Theme.monoFamily
                font.pixelSize: 11
                font.features: { "tnum": 1 }
            }
        }
    }

    Rectangle {
        id: bottom
        opacity: 0.42 + 0.58 * page.reveal(40, 260)
        visible: !page.cinema
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: page.forma ? parent.right : side.left
        height: page.forma ? (page.mixing ? page.mixerHeight : page.dock) - 38 : page.canExpand && !page.expandedTracks ? page.compactTracks : page.originalTracks
        color: Theme.bg
        Rectangle { visible: !page.forma; width: parent.width; height: 1; color: Theme.line; opacity: 0.6 }

        Flickable {
            id: timelineView
            readonly property bool mixer: page.forma || Qt.application.arguments.includes("--forma-mixer")
            function revealChannel() {
                if (!visible || !page.Window.window) { return }
                const item = page.Window.window.activeFocusItem
                for (let i = 0; i < page.audioRows.count; ++i) {
                    const row = page.audioRows.itemAt(i)
                    if (!row || (item !== row.volumeSlider && item !== row.muteButton && item !== row.soloButton)) { continue }
                    const top = row.mapToItem(contentItem, 0, 0).y
                    const target = Math.min(top - 5, Math.max(contentY, top + row.height + 5 - height))
                    contentY = Math.max(0, Math.min(target, contentHeight - height))
                    return
                }
            }
            onHeightChanged: if (mixer) { Qt.callLater(revealChannel) }
            Timer {
                interval: 350
                running: timelineView.mixer && Qt.application.arguments.includes("--forma-demo")
                    && Qt.application.arguments.includes("--forma-bottom")
                onTriggered: {
                    if (page.audioRows.count) {
                        page.audioRows.itemAt(page.audioRows.count - 1).volumeSlider.forceActiveFocus(Qt.TabFocusReason)
                    }
                }
            }
            anchors.fill: parent
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            // Avoid a sliver of the next row below the three-lane editor.
            // The complete set remains reachable by scrolling and in Mixer.
            anchors.bottomMargin: page.forma && !page.mixing && page.audioRows.count > 3
                ? Math.max(0, bottom.height - timeline.threeLaneHeight - 1) : 0
            contentHeight: timeline.implicitHeight + (page.forma ? 0 : 24)
            Connections {
                target: page.Window.window
                function onActiveFocusItemChanged() {
                    const item = page.Window.window.activeFocusItem
                    for (let p = item; p; p = p.parent) {
                        if (p !== timeline) { continue }
                        if (timelineView.mixer) { Qt.callLater(timelineView.revealChannel) }
                        const top = item.mapToItem(timelineView.contentItem, 0, 0).y
                        timelineView.contentY = Math.max(0, Math.min(top, Math.max(timelineView.contentY, top + item.height + 8 - timelineView.height)))
                        return
                    }
                }
            }
            Timeline {
                id: timeline
                filmAspect: page.displayAspect
                mixerLane: page.mixerLane
                mixing: page.mixing
                solo: page.solo
                onSoloRequested: index => page.audition(index)
                onMixerRequested: page.mix()
                verticalOverflow: timelineView.contentHeight > timelineView.height
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.leftMargin: page.forma ? page.inset : 20
                anchors.rightMargin: page.forma ? page.inset + 10 : 20
                anchors.topMargin: page.forma ? 1 : 12
                height: implicitHeight
                entry: page.recording
                edit: page.edit
                position: player.position
                onScrubbed: (t, exact) => {
                    page.focusEditor()
                    page.scrubbing = !exact
                    page.previewing = false
                    page.go(t, exact, true)
                }
                onHandleGrabbed: page.edgeGrab()
                onHandleMoved: (index, start, t) => page.edgeMove(index, start, t)
                onHandleReleased: page.edgeRelease()
                onVolumeGrabbed: owner => page.volumeGrab(owner)
                onVolumeMoved: (owner, track, volume) => page.volumeMove(track, volume, owner)
                onVolumeReleased: owner => page.volumeRelease(owner)
                onMuteToggled: track => page.toggleMute(track)
                // The keyboard stays on the sync while its keys move it.
                onSyncMoved: ms => { if (!timeline.syncFocused) { page.focusEditor() } page.syncMove(ms) }
            }
        }
        Rectangle {
            visible: (!page.forma || page.mixing || timelineView.moving) && timelineView.visibleArea.heightRatio < 1
            color: Theme.textDim
            width: 4
            height: timelineView.visibleArea.heightRatio * parent.height
            y: timelineView.visibleArea.yPosition * parent.height
            anchors.right: parent.right
            anchors.rightMargin: 4
        }
    }

    // Beside the picture: export in the corner, and under it the clip
    // and the library's others.
    Item {
        id: side
        opacity: page.tracksOnly ? 1 : 0.4 + 0.6 * page.reveal(78, 280)
        visible: !page.cinema && !page.mixing
        width: page.forma ? page.rail : page.width >= 2000 ? 440 : 340
        x: page.forma ? page.railX : parent.width - width
        y: page.forma ? page.topEdge : 0
        height: page.forma ? page.rowHeight : parent.height
        Rectangle { visible: !page.forma; width: 1; height: parent.height; color: Theme.line; opacity: 0.6 }
        FormaExportDock {
            id: exportButton
            visible: page.forma
            anchors.bottom: parent.bottom
            width: parent.width
            compact: page.compact || side.height < 410
            panel: exporting
            onRequested: page.showExport()
        }
        ExportPanel {
            id: exporting
            game: page.recording.game || ""
            savedAt: page.recording.savedAt || 0
            cinema: page.cinema
            parent: page.forma ? exportHost : side
            width: parent.width
            revision: page.revision
            clipId: page.recording.id
            edit: page.edit
            blocked: page.holding || page.unavailable || page.scrubbing
            title: page.title
            onRenamed: name => page.rename(name)
            onEntered: page.forma ? exporting.focusOptions() : page.focusEditor()
            onSay: message => {
                if (!exporting.receipt || !exporting.visible) page.say(message)
            }
        }
        ToolPanel {
            id: toolPanel
            unavailable: page.unavailable
            peak: page.peak
            anchors.top: page.forma ? parent.top : exporting.bottom
            anchors.bottom: page.forma ? exportButton.top : parent.bottom
            anchors.bottomMargin: page.forma ? 12 : 0
            width: parent.width
            entry: page.recording
            currentTitle: page.title
            edit: page.edit
            onClipWanted: clip => page.openClip(clip)
            onCopyOriginal: page.copySource()
            onFrameWanted: page.saveFrame()
            onSay: message => page.say(message)
        }
    }

    EditorCommands {
        id: commands
        editor: page
        onClosed: page.focusEditor()
    }

    Sheet {
        id: exportSheet
        property Item restore: null
        title: Theme.moonrise && exporting.running ? "Exporting" :
            exporting.receipt ? "Export complete" : "Export settings"
        viewportHeight: Theme.moonrise ? 332 : 0
        cue: ""
        panelWidth: 492
        Item { id: exportHost; width: parent.width; height: exporting.height }
        actions: Btn { x: exporting.contentInset; forma: page.forma; text: "Close"; onClicked: exportSheet.close() }
        onClosed: {
            const target = restore
            restore = null
            if (target?.visible && target.enabled) target.forceActiveFocus(Qt.BacktabFocusReason)
            else page.focusEditor()
        }
    }
    Item {
        id: peek
        visible: !page.cinema && timeline.peek && !timeline.grabbing
        z: 2
        width: 132
        height: 98
        x: Math.max(8, Math.min((page.forma ? page.width : side.x) - width - 8,
             timeline.x + timeline.gutter + timeline.probeX - width/2))
        y: transport.y - height - 6
        readonly property real at: timeline.timeAt(timeline.probeX)
        FormaSkin {
            active: peek.visible
            kind: "preview"
            model: ({label: Theme.timecode(peek.at)})
        }
        Item {
            x: 4; y: 4; width: 124; height: 69
            clip: true
            FilmFrame {
                id: sample
                anchors.fill: parent
                fit: true
                aspect: page.displayAspect
                count: Math.max(1, timeline.filmCount)
                file: peek.visible ? timeline.film : ""
                cell: Math.min(count - 1, Math.floor(count * peek.at / timeline.duration))
            }
            Text {
                visible: !sample.ready
                anchors.centerIn: parent
                text: "Preview"
                color: Theme.textDim
                font.family: Theme.family
                font.pixelSize: Theme.small
            }
        }
    }
}
