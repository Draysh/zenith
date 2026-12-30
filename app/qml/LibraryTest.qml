import QtQuick
import Zenith

// `--librarytest <video> [<folder for pictures>]`: use the library the way
// a person would (pick clips, favourite, trash and take it back, sort, drop
// a video in, tag it, rename its file, move it, trash it for good), say on
// the terminal how each step went, and quit. Everything is left as it was:
// the only clip changed for good is the one the test brought in itself.
Item {
    id: test
    // The library page and the window it is in.
    property var page: null
    property var window: null

    readonly property var args: Qt.application.arguments
    readonly property int at: args.indexOf("--librarytest")
    readonly property string video: args[at + 1] || ""
    readonly property string pictures: args.length > at + 2 && args[at + 2].indexOf("--") !== 0 ? args[at + 2] : ""
    property int failed: 0
    property int step: 0
    // The clip the test brought in.
    property var own: null
    property int before: 0
    readonly property bool sharing: args.includes("--sharing-tests")
    // Load the real editor with a deliberately stale feed item.
    Loader { id: preview; visible: false; width: 900; height: 600 }
    // The test runs on Qt's isolated offscreen clipboard.
    TextEdit { id: pasteTarget; visible: false; textFormat: TextEdit.PlainText }
    function checkBatch(count) {
        if (!Theme.moonrise) return
        const bar = page.selectionBar
        const saved = Theme.ownBg
        for (const bg of ["", "#000000", "#FBF9F6"]) {
            Theme.ownBg = bg
            check("Moonrise readable batch selection " + count + " on " + (bg || "default"),
                  bar.countText.text === count + " selected" && bar.opacity === 1 && bar.color.a === 1 &&
                  Theme.contrast(bar.countText.color, bar.color) >= 4.5)
        }
        Theme.ownBg = saved
    }
    function checkFavorite(on) {
        const bar = page.selectionBar
        if (!Theme.moonrise || bar.wide) return
        const star = bar.compactFavorite
        check("compact batch favourite state " + on, star.visible && star.shell &&
              star.active === on && star.filled === on &&
              star.Accessible.name === (on ? "Unfavourite" : "Favourite"))
    }
    function clipboard() { pasteTarget.clear(); pasteTarget.paste(); return pasteTarget.text }
    property string lastCopy: ""
    property var exportFooter: null
    // Compare the actual Close target in editor coordinates after layout.
    // The full-window sheet itself never changes size, even if its card jumps.
    function checkExportFooter(state) {
        const editor = preview.item
        const dialog = editor.exportDialog
        const close = dialog.actions[0]
        const pos = close.mapToItem(editor, 0, 0)
        if (!exportFooter) exportFooter = pos
        check("Moonrise export footer stable during " + state,
              dialog.open && close.visible && pos.x >= 0 && pos.y > 0 &&
              pos.x + close.width <= editor.width && pos.y + close.height <= editor.height &&
              Math.abs(exportFooter.x - pos.x) < 1 && Math.abs(exportFooter.y - pos.y) < 1)
    }

    // Exercise Delete with a real split and a paused playhead at the start.
    // The offscreen backend cannot advance mpv, so assert the in-flight
    // guard before returning Home to a known position.
    function checkRemoval(editor, input) {
        const timeline = editor.formaTimeline
        editor.apply(Editor.split(4))
        timeline.selected = 1
        check("explicit selection names the second part", editor.removeLabel === "Remove part 2")
        input.keyClick(Qt.Key_Right)
        check("frame stepping releases the previous selection", timeline.selected === -1)
        timeline.selected = 0
        input.keyClick(Qt.Key_End)
        input.keyClick(Qt.Key_Delete)
        check("Delete cannot remove the old part while seeking across a cut",
              timeline.selected === -1 && editor.removalIndex === -1 && editor.edit.segments.length === 2)
        timeline.selected = 1
        input.keyClick(Qt.Key_Home)
        check("Home retargets Delete to the playhead", editor.removeLabel === "Remove part 1")
        input.keyClick(Qt.Key_Delete)
        check("Delete keeps the previously selected second part",
              editor.edit.segments.length === 1 && editor.edit.segments[0].start === 4)
        editor.undoEdit()
        editor.apply(Editor.setStart(0, 0.1))
        input.keyClick(Qt.Key_Delete)
        check("Delete in a gap leaves both parts intact", editor.removalIndex === -1 && editor.edit.segments.length === 2)
        editor.undoEdit()
        editor.undoEdit()
    }

    // Only the completion signal is synthetic. Observe the message that
    // leaves the editor, including which shortcut can actually open details.
    function checkExportFailures(editor) {
        const panel = editor.exportPanel
        const messages = []
        const collect = message => messages.push(message)
        editor.say.connect(collect)
        function finish(error) {
            panel.problem = ""
            panel.running = true
            Editor.exportFinished(panel.clipId, "", 0, error)
        }
        finish("cancelled")
        check("cancelling is quiet", !messages.length && !panel.problem)
        finish("Disk full")
        check("hidden failure reaches the editor and export dock",
              messages.length === 1 && messages[0] === "Export failed. Press Ctrl+E for details." &&
              editor.exportDock.action === "Export failed" && panel.problem === "Disk full")
        editor.toggleCinema()
        finish("Disk full")
        check("cinema failure explains how to reach export details",
              editor.cinema && messages.length === 2 && messages[1] === "Export failed. Press Esc, then Ctrl+E for details.")
        const cinemaLift = editor.toastLift
        editor.toggleCinema()
        check("export notice clears cinema controls only during cinema", cinemaLift > 0 && editor.toastLift === 0)
        preview.visible = true
        editor.showExport()
        finish("Disk full")
        check("visible failure stays in the sheet without a duplicate toast",
              panel.visible && panel.problem === "Disk full" && messages.length === 2)
        editor.say.disconnect(collect)
        editor.exportDialog.close()
        preview.visible = false
        panel.problem = ""
    }

    // Change the job state between a close request and its confirmation.
    function checkCloseVeto() {
        const prompt = window.exportClosePrompt
        let busy = true, saved = false, stops = 0, accepted = false
        const job = { exportBusy: () => busy, exportCancel: () => { stops++ } }
        const ask = () => window.canClose({ flush: () => saved }, job)
        const stop = () => prompt.stopAndClose(() => { accepted = ask() })
        check("closing asks before stopping a job", !ask() && prompt.open)
        stop()
        check("a save veto keeps the export alive", !accepted && !prompt.open && stops === 0)
        saved = true
        check("a veto does not bypass the next prompt", !ask() && prompt.open)
        busy = false
        stop()
        check("a finished job cannot be cancelled by a late click", !accepted && !prompt.open && stops === 0)
        busy = true
        check("new job has a new confirmation", !ask() && prompt.open)
        stop()
        check("confirmed stop is consumed once", accepted && !prompt.open && stops === 1 && !ask() && prompt.open)
        prompt.close()
    }

    function check(what, ok) {
        if (!ok) { failed += 1 }
        console.log("librarytest:", ok ? "ok  " : "FAIL", what)
    }
    // A picture of the window as it is once what the step changed has
    // settled (a bar sliding in, a sheet fading up).
    function picture(name) {
        if (pictures === "") { return }
        shutter.name = name
        shutter.restart()
    }
    Timer {
        id: shutter
        property string name: ""
        interval: 800
        onTriggered: test.window.contentItem.grabToImage(result => result.saveToFile(test.pictures + "/" + name + ".png"))
    }
    function mine() { return JSON.parse(Library.clips(JSON.stringify({ search: "library test" }))).find(c => c.game.indexOf("Library test") === 0) }

    // One step at a time, with a moment between them for what a step
    // started (a copy, the trash, a picture) to finish.
    readonly property var steps: [
        () => {
            before = page.clips.length
            for (const state of ["consent", "checking", "waiting", "starting", "stopping", "unavailable"]) {
                const words = page.firstWords({running: true, state: state, detail: "Not ready", hotkey: "Ctrl+F10"})
                check(state + " explains the delay without prompting a save",
                      words.includes("Not ready") && !words.includes("Ctrl+F10") && (state !== "consent" || words.includes("Show the welcome")))
            }
            check("capturing offers the clip key", page.firstWords({running: true, state: "capturing", hotkey: "Ctrl+F10"}).includes("Ctrl+F10"))
            check("the library lists its clips (" + before + ")", before >= 6)
            if (Theme.editorOptIn) {
                const columns = page.scroller.columns
                check("Recent uses a single grid, even across sparse recording days",
                      page.grouping === "recent" && page.groups.length === 1 &&
                      page.rows.length === Math.ceil(before / columns) &&
                      page.rows[0].clips.length === Math.min(columns, before))
                check("Forma library keeps at least three columns within the viewport",
                      columns >= 3 && page.scroller.cardWidth * columns +
                      page.scroller.between * (columns - 1) <= page.scroller.inner + 0.1)
            } else {
                check("classic library still opens grouped by day", page.grouping === "day")
            }
            page.go(0, false)
            page.go(page.vertical(0, 1), true)
            check("Shift and Down picks from the first card to the one under it", page.current > 0 && page.pickedCount === page.current + 1)
            page.go(page.clips.length - 1, false)
            const view = page.scroller
            check("End goes to the last clip and scrolls to it (" + Math.round(view.contentY) + " of " + Math.round(view.contentHeight - view.height) + ")",
                page.current === before - 1 && (view.contentHeight <= view.height || view.contentY + view.height >= view.contentHeight - 60))
            page.clearPicked()
            page.scroller.contentY = 0
            page.press(1, Qt.ControlModifier)
            page.press(1, Qt.ControlModifier)
            page.scroller.handleKey({key: Qt.Key_Delete, modifiers: 0})
            check("Delete ignores a hidden cursor after Ctrl deselects the last card", page.clips.length === before && page.pickedCount === 0)
            if (Theme.moonrise) check("clearing selection hides the empty batch bar immediately", !page.selectionBar.visible)
            if (Theme.editorOptIn) {
                const hiddenEnter = {key: Qt.Key_Return, modifiers: 0}
                page.scroller.handleKey(hiddenEnter)
                page.scroller.handleKey({key: Qt.Key_Space, modifiers: 0})
                check("Enter and Space ignore the hidden pointer cursor", !hiddenEnter.accepted && page.pickedCount === 0)
            }
            page.go(0, false)
            check("a visible keyboard cursor has a target", page.keyboardTargets()[0]?.id === page.clips[0].id)
            page.press(1, Qt.ControlModifier)
            checkBatch(1)
            page.press(4, Qt.ShiftModifier)
            checkBatch(4)
            check("Ctrl and Shift clicks pick a range of 4", page.pickedCount === 4)
            page.press(2, 0)
            check("a plain click while picking leaves one out", page.pickedCount === 3)
            check("keyboard shortcuts still target the three selected clips", page.keyboardTargets().length === 3)
            page.press(2, 0)
            if (Theme.editorOptIn) {
                page.loading = true
                page.press(1, Qt.ControlModifier)
                check("a pending filter blocks stale card and batch actions",
                      !page.actionsReady && !page.selectionBar.enabled && page.keyboardTargets().length === 0 && page.pickedCount === 4)
                page.loading = false
                page.readProblem = "Test read failure"
                check("a failed filter hides stale rows and disables the old selection",
                      !page.scroller.visible && !page.selectionBar.enabled && page.selectionBar.count === 0 &&
                      page.keyboardTargets().length === 0)
                page.readProblem = ""
                check("a current filter restores rows and the selection bar",
                      page.scroller.visible && page.selectionBar.enabled && page.selectionBar.count === 4)
            }
            picture("selection")
        },
        () => {
            const were = page.pickedClips.map(c => c.favorite)
            if (Theme.editorOptIn) {
                page.details(page.pickedClips)
                page.detailsDialog.save()
                check("an empty batch tag submission stays open", page.detailsDialog.open && !page.detailsDialog.canSave)
                page.detailsDialog.toggle("test")
                check("a tag enables batch save", page.detailsDialog.canSave)
                page.detailsDialog.toggle("test")
                check("removing the last tag disables batch save", !page.detailsDialog.canSave)
                page.closeSheets()
            }
            if (Theme.moonrise && !page.selectionBar.wide) {
                page.favorite(page.pickedClips)
                if (page.selectionBar.allFavorite) page.favorite(page.pickedClips)
                checkFavorite(false)
                page.favorite([page.pickedClips[0]])
                checkFavorite(false)
                page.selectionBar.compactFavorite.clicked()
            } else page.favorite(page.pickedClips)
            check("one press favourites all 4", page.pickedCount === 4 && page.pickedClips.every(c => c.favorite))
            checkFavorite(true)
            if (Theme.moonrise && !page.selectionBar.wide) page.selectionBar.compactFavorite.clicked()
            else page.favorite(page.pickedClips)
            checkFavorite(false)
            check("and again takes it away", page.pickedClips.every(c => !c.favorite))
            // As they were, for the ones that were favourites before.
            page.pickedClips.forEach((c, i) => Library.setFavorite(c.id, were[i]))
            page.copy(page.pickedClips)
            page.trash(page.pickedClips)
            check("4 clips trashed leave the list", page.clips.length === before - 4 && page.pickedCount === 0)
            window.say("A second notification while Undo is available")
            Library.rescanStart()
            picture("undo")
        },
        () => {
            window.undo()
            check("Undo brings all 4 back", page.clips.length === before)
            page.go(2, false)
            const focusId = page.clips[page.current].id
            const anchorId = page.clips[page.anchor]?.id
            page.acceptList([...page.clips].reverse())
            check("refresh keeps cursor and anchor on the same IDs", page.clips[page.current]?.id === focusId && page.clips[page.anchor]?.id === anchorId)
            page.sort = "longest"
            check("longest first", page.clips[0].seconds >= page.clips[page.clips.length - 1].seconds && page.clips[0].seconds >= page.clips[1].seconds)
            page.sort = "smallest"
            check("smallest first", page.clips[0].bytes <= page.clips[page.clips.length - 1].bytes)
            page.grouping = "game"
            picture("sorted")
        },
        () => {
            page.sort = "newest"
            page.grouping = "day"
            if (Theme.editorOptIn && before <= 250) {
                const days = new Set(page.clips.map(clip => Theme.day(clip.savedAt)))
                check("By day restores one heading per recording day", page.groups.length === days.size)
                page.sort = "largest"
                check("size sort respects By day and keeps keyboard targets in visual order",
                      page.groups.length === days.size && page.rows.every(row =>
                          row.clips.every((clip, i) => page.clips[row.first + i]?.id === clip.id)))
                page.sort = "newest"
                page.grouping = "recent"
                check("switching back to Recent keeps every clip", page.groups.length === 1 && page.clips.length === before)
                page.grouping = "day"
            }
            // Only a library with that many clips can show it.
            if (before <= page.manyClips) { return }
            page.trash(page.clips.slice(0, page.manyClips + 1))
            check("many clips are asked about, not trashed", page.clips.length === before)
            if (page.clips.length !== before) { window.undo() }
            picture("confirm")
        },
        () => {
            page.closeSheets()
            Library.importFiles(video, "Library test")
        },
        () => {
            own = mine()
            check("a dropped video joins the library under its game", !!own && page.clips.length === before + 1)
            if (!own) { return }
            Library.setTags(own.id, "Test tag, #second")
            Library.setNotes(own.id, "a note with zzzunique in it")
            page.searchText = "zzzunique"
        },
        () => {
            check("a word in the notes finds it", page.clips.length === 1)
            page.searchText = "#second"
        },
        () => {
            check("and so does a tag", page.clips.length === 1 && page.clips[0].tags.join() === "test tag,second")
            page.details(page.clips)
            if (args.includes("--dense-tags")) {
                page.detailsDialog.known = Array.from({length: 14}, (_, i) => ({tag: "a very long tag filling its own row " + i}))
            }
            picture("details")
        },
        () => {
            check("Save stays within the details sheet", page.detailsDialog.actionsInBounds())
            Library.setNotes(own.id, "newer notes")
            page.detailsDialog.save()
            check("a stale details form preserves notes saved elsewhere", !page.detailsDialog.open && mine().notes === "newer notes")
            const snapshot = mine()
            Library.setNotes(own.id, "latest notes")
            const conflict = Library.setDetails(JSON.stringify(snapshot), "wrong", snapshot.tags.join(", "), "conflicting notes", true)
            check("conflicting notes block the file rename", !!conflict && mine().path === own.path && mine().notes === "latest notes")
            page.closeSheets()
            page.searchText = ""
            const problem = Library.renameWithFile(own.id, "Library test clip")
            own = mine()
            check("renaming renames the file " + problem, problem === "" && /Library test clip\.[a-z0-9]+$/.test(own.path) && own.title === "Library test clip")
            check("and the tags and notes stay", own.tags.length === 2 && own.notes !== "")
            const moved = Library.moveToGame(JSON.stringify([own.id]), "Library test moved")
            own = mine()
            check("moving takes it to another game " + moved, moved === "" && own.game === "Library test moved" && own.path.indexOf("Library test moved") > 0)
            page.refresh()
            page.move([own])
            if (Theme.editorOptIn) {
                page.moveDialog.pick(own.game + "...")
                check("an equivalent destination keeps Move open", page.moveDialog.open && !page.moveDialog.movingTo(own.game).length)
                check("a different destination still allows moving", page.moveDialog.movingTo("Other game").length === 1)
            }
            picture("move")
            if (args.includes("--recovery-test")) { console.log("librarytest: touch clip", own.path) }
        },
        () => {
            page.closeSheets()
            if (args.includes("--recovery-test")) {
                Library.rescan()
                const fresh = mine()
                check("a timestamp change offers recovery", fresh.previous === own.id && fresh.notes === "")
                const preceding = clipboard()
                page.copy([fresh])
                page.copyDialog.close()
                check("dismissing recovery keeps the clipboard unchanged", clipboard() === preceding)
                page.copy([fresh])
                check("copying the original requires review while recovery is pending", page.copyDialog.open && page.copyDialog.recovery?.id === fresh.id)
                if (page.copyDialog.recovery) {
                    page.copyDialog.reviewPrevious()
                    page.detailsDialog.toggle("unsaved")
                    page.detailsDialog.restore()
                    check("restore preserves a pending tag change", page.detailsDialog.open && mine().previous === own.id)
                    page.detailsDialog.toggle("unsaved")
                    page.detailsDialog.restore()
                    const restored = mine()
                    check("restoring from the copy warning restores the original ID and details", !page.detailsDialog.open
                          && restored.id === own.id && restored.notes === own.notes && !restored.previous)
                }
            }
            if (!sharing) { return }
            const stale = Object.assign({}, own, {path: args[args.indexOf("--sharing-tests") + 1]})
            preview.setSource("EditorPage.qml", {entry: stale})
            const editor = preview.item
            check("the player opens the live clip, not the file at the stale path", editor.previewSource === own.path && own.path !== stale.path)
            const rows = editor.audioRows
            const names = []
            for (let i = 0; i < rows.count; ++i) { names.push(rows.itemAt(i).muteButton.Accessible.name) }
            check("each imported track has a distinct mute action", names.length === 8 && new Set(names).size === 8)
            const a = rows.itemAt(0).volumeSlider
            const b = rows.itemAt(1).volumeSlider
            // The edit stays normalized at full precision. Only the range
            // exposed to the user and assistive technology is a percentage.
            const gainIs = normalized => editor.edit.gains[0].volume === normalized &&
                    Math.abs(a.value - normalized * 100) < 0.00001
            if (editor.forma && args.includes("--input-test")) {
                // QtTest belongs to the test machine only. Exercise the real
                // editor so a page shortcut cannot silently steal the next key.
                const input = Qt.createQmlObject("import QtTest; TestCase { when: false }", test)
                preview.z = 100
                preview.visible = true
                editor.focusEditor()
                editor.videoItem.paused = true
                if (Theme.moonrise) {
                    const panel = editor.inspector
                    const labels = panel.tabItems
                    const saved = Theme.reduceMotion
                    Theme.reduceMotion = true
                    check("saved reduced motion reaches every timeline channel",
                          names.every((_, i) => rows.itemAt(i).gainFace?.state.reduced === true))
                    const traceId = editor.formaTimeline.traceId
                    editor.formaTimeline.traceEdit([], [{start: 0, end: 1}])
                    check("reduced motion suppresses edit traces", editor.formaTimeline.traceId === traceId)
                    panel.selectTab(0)
                    for (const i of [1, 2, 0]) {
                        input.keyClick(Qt.Key_Right)
                        const label = labels.itemAt(i)
                        check("inspector keyboard selects " + label.text,
                              panel.tab === i && label.activeFocus && label.Accessible.selected &&
                              Qt.colorEqual(label.color, Theme.bg))
                    }
                    Theme.reduceMotion = saved
                    check("timeline follows motion preference changes", rows.itemAt(0).gainFace?.state.reduced === Theme.quiet)
                    for (const i of [1, 2, 0]) {
                        const label = labels.itemAt(i)
                        input.mouseClick(label, label.width / 2, label.height / 2)
                        check("inspector pointer selects " + label.text, panel.tab === i && label.Accessible.selected)
                    }
                    editor.focusEditor()
                }
                const position = editor.videoItem.position
                input.mouseClick(a, Math.round(a.width * 0.3), a.height / 2)
                const clicked = a.value
                input.keyClick(Qt.Key_Right)
                check("click then Right moves only the intended gain by one point",
                      a.activeFocus && clicked > 50 && clicked < 70 &&
                      gainIs((Math.round(clicked) + 1) / 100) &&
                      b.value === 100 && editor.edit.gains[1].volume === 1 && editor.videoItem.paused && editor.videoItem.position === position)
                editor.undoEdit()
                editor.undoEdit()
                editor.focusEditor()
                checkRemoval(editor, input)
                preview.visible = false
                input.destroy()
            }
            editor.volumeGrab(a)
            editor.volumeMove(0, 0.73456, a)
            editor.volumeRelease(a)
            check("gain keeps its precision", gainIs(0.73456))
            if (editor.forma) {
                const video = editor.videoItem
                const edit = editor.edit
                editor.formaTimeline.selected = 0
                const originalSize = editor.videoSize
                const tools = editor.inspector
                const savedBackground = Theme.ownBg
                Theme.ownBg = "#000000"
                check("custom black stays black across the window and video corners",
                      [0, 0.21, 0.56, 1].every(y => Qt.colorEqual(Theme.backdropAt(y), "#000000")))
                Theme.ownBg = savedBackground
                const details = tools.previewTools.details
                check("preview identifies the source and exact duration",
                      details.includes(own.game) && details.includes(Theme.clock(own.savedAt))
                      && details.includes(Theme.timecode(own.seconds)) && details.includes(Theme.size(own.bytes)))
                if (Theme.moonrise) {
                    const source = tools.previewTools.sourceLabelItem
                    check("Preview separates source and capture time without losing the accessible name",
                          source.hasStamp && source.game === own.game
                          && source.Accessible.name.includes(own.game) && source.Accessible.name.includes(Theme.clock(own.savedAt)))
                }
                const previousList = tools.clips
                tools.clips = [editor.recording]
                tools.selectTab(1)
                editor.rename("Distinctive filename test")
                tools.filterText = "distinctive"
                check("Files searches the committed title before a library refresh",
                      tools.files.length === 1 && editor.editorHeader.clipName.text === editor.title)
                editor.rename(own.title)
                tools.filterText = ""
                tools.clips = previousList
                for (const tab of [1,2,0]) {
                    editor.inspector.selectTab(tab)
                    editor.inspector.frameShape = "square"
                    check("guide preserves video bounds", editor.videoSize.width === originalSize.width &&
                          editor.videoSize.height === originalSize.height && editor.guidesVisible === (tab === 2))
                    tools.grid = true
                    tools.timecode = true
                    tools.previewTools.reset()
                    check("reset removes all monitor guides without editing the clip",
                          tools.frameShape === "fit" && !tools.grid && !tools.timecode && editor.edit === edit)
                }
                editor.audition(0)
                check("solo affects monitoring only", editor.solo === 0 && editor.gains()[1] === 0 && editor.edit === edit)
                preview.width = 2560
                preview.height = 1440
                editor.mix()
                check("full-screen Mixer expands waveforms and leaves room for video",
                      editor.formaTimeline.trackHeight > 60 && editor.videoSize.width >= 1200 &&
                      editor.videoSize.height >= 660 && editor.videoItem === video)
                const last = rows.itemAt(rows.count - 1).volumeSlider
                check("last mixer channel is reachable", editor.mixing && last.Accessible.name === "Audio 8 volume")
                editor.mix()
                editor.toggleCinema()
                check("cinema uses the mounted player", editor.cinema && editor.solo === -1 && video === editor.videoItem)
                editor.toggleCinema()
                check("return preserves selection and draft", !editor.cinema && editor.formaTimeline.selected === 0 &&
                      editor.edit === edit && gainIs(0.73456) && video === editor.videoItem)
                editor.formaTimeline.selected = -1
                for (const [w,h,vw,vh] of [[1280,720,750,422],[1280,840,964,542],[1920,1080,1390,782],[2560,1440,2030,1142],[992,700,715,402],[992,640,608,342]]) {
                    preview.width = w
                    preview.height = h
                    const third = rows.itemAt(2)
                    const bounds = third.mapToItem(editor, 0, third.height)
                    check("three lanes fit at " + w + "x" + h, bounds.y <= h && bounds.y > h - 20 && editor.inset <= 24)
                    if (Theme.moonrise && w >= 1280) {
                        const header = editor.editorHeader
                        check("Cinema shortcut is visible at " + w, header.cinemaAction.command &&
                              header.cinemaAction.shortcutLabel === "C" && header.showCinemaLabel)
                        check("only automatic titles separate the timestamp",
                              header.automaticTitle("Long game 2026-01-08 12-00-00", "Long game") &&
                              !header.automaticTitle("Long game highlight 2026-01-08 12-00-00", "Long game"))
                    }
                    check("Forma video at " + w + "x" + h, Math.round(editor.videoSize.width) === vw && Math.round(editor.videoSize.height) === vh)
                }
                preview.width = 900
                preview.height = 600
                check("compact player and export remain available", editor.compact && editor.videoSize.height >= 300 && editor.exportPanel)
                const exportPanel = editor.exportPanel
                editor.exportDock.requested()
                check("settings open without exporting", editor.exportDialog.open && !exportPanel.running && !Editor.exportBusy())
                exportPanel.choose("basic")
                exportPanel.choose("full")
                check("full quality remembers sharing target", exportPanel.full && exportPanel.lastShare === "basic")
                check("full quality saves to the library", exportPanel.actionIcon === "save")
                exportPanel.choose(exportPanel.lastShare)
                check("sharing exports a file", exportPanel.actionIcon === "export")
                if (Theme.moonrise) check("quick export identifies clipboard action",
                                         editor.exportDock.action === "Export & copy")
                check("Nitro Basic size", exportPanel.megabytes(exportPanel.chosen) === 50)
                exportPanel.choose("nitro")
                check("Nitro size", exportPanel.megabytes(exportPanel.chosen) === 500)
                exportPanel.choose("custom")
                for (const n of [0, 1, 4000, 4001, 100]) {
                    if (n >= 1 && n <= 4000) exportPanel.customMegabytes = n
                    exportPanel.sizeText = String(n)
                    check("custom export size " + n, exportPanel.validSize === (n >= 1 && n <= 4000))
                }
                exportPanel.choose("discord")
                editor.exportDialog.close()
                check("settings preserve the edit", !editor.exportDialog.open && exportPanel.megabytes(exportPanel.chosen) === 20 && editor.edit === edit)
                checkExportFailures(editor)
            }
            editor.undoEdit()
            for (let notch = 0; notch < 5; ++notch) { a.wheelBy(-1) }
            editor.finishHold()
            a.nudge(1)
            check("95 percent followed by a key saves without a false conflict",
                  !editor.edit.error && gainIs(0.96) && editor.flush())
            editor.undoEdit()
            editor.undoEdit()
            a.wheelBy(1)
            a.wheelBy(1)
            check("wheel crosses unity in single percentage points", a.wheelPending && editor.edit.gains[0].volume === 1.02)
            editor.undoEdit()
            check("wheel burst is one edit", editor.edit.gains[0].volume === 1 && !a.wheelPending)
            editor.redoEdit()
            check("redo restores the whole burst", editor.edit.gains[0].volume === 1.02)
            a.nudge(-1)
            check("keyboard nudge is one percentage point", Math.abs(editor.edit.gains[0].volume - 1.01) < 0.00001)
            a.pressKey({key: Qt.Key_Left})
            a.pressKey({key: Qt.Key_Left, isAutoRepeat: true})
            a.finishKey()
            check("held arrows move through unity without snapping", gainIs(0.99))
            editor.undoEdit()
            check("one undo restores the entire key press", !Editor.held() && gainIs(1.01))
            rows.itemAt(0).muteButton.clicked()
            rows.itemAt(0).muteButton.clicked()
            check("unmute restores gain", !editor.edit.gains[0].muted && Math.abs(editor.edit.gains[0].volume - 1.01) < 0.00001)
            for (let i = 0; i < 4; ++i) { editor.undoEdit() }
            a.pressed()
            a.moved(42)
            editor.undoEdit()
            a.moved(170)
            a.released()
            check("undo during capture ignores the stale move and release", !Editor.held() && editor.edit.gains[0].volume === 1)
            a.wheelBy(-1)
            editor.toggleMute(0)
            editor.undoEdit()
            check("mute is independent of the preceding wheel adjustment", !editor.edit.gains[0].muted && editor.edit.gains[0].volume === 0.99)
            editor.undoEdit()
            a.wheelBy(-1)
            editor.syncMove(100)
            editor.undoEdit()
            check("sync is independent of the preceding wheel adjustment", !editor.edit.audioOffsetMs && editor.edit.gains[0].volume === 0.99)
            editor.undoEdit()
            a.wheelBy(-1)
            editor.undoEdit()
            check("undo finishes a pending wheel group", !Editor.held() && !a.wheelPending && editor.edit.gains[0].volume === 1)
            a.wheelBy(-1)
            b.wheelBy(-1)
            a.released()
            check("a previous slider cannot release the current slider", Editor.held() && editor.volumeOwner === b)
            editor.finishHold()
            editor.apply(Editor.undo())
            check("separate wheel gestures undo independently", editor.edit.gains[0].volume === 0.99 && editor.edit.gains[1].volume === 1)
            editor.apply(Editor.undo())
            a.wheelBy(-1)
            editor.edgeGrab()
            editor.edgeMove(0, true, 0.5)
            a.released()
            if (Theme.moonrise) {
                preview.visible = true
                editor.exportDialog.show()
            }
        },
        () => {
            if (!sharing) { return }
            const editor = preview.item
            if (Theme.moonrise) checkExportFooter("settings")
            check("trim stays held past the wheel timeout", Editor.held() && editor.scrubbing && editor.exportPanel.blocked)
            editor.edgeMove(0, true, 0.9)
            editor.edgeRelease()
            editor.apply(Editor.undo())
            check("one undo restores the entire trim and clears scrubbing", !editor.scrubbing && !editor.holding
                  && editor.edit.segments[0].start === 0 && editor.edit.gains[0].volume === 0.99)
            editor.apply(Editor.undo())
            const version = Library.dataVersion()
            editor.toggleMute(0)
            check("mute name follows track and action", editor.audioRows.itemAt(0).muteButton.Accessible.name === "Unmute Audio 1")
            check("a separate editor write changes the data version and audio badge", Library.dataVersion() !== version && mine().audioEdited)
            lastCopy = clipboard()
            page.copy([own, page.clips.find(c => c.id !== own.id)])
            check("a stale unedited card in a group requires approval", !own.edited && page.copyDialog.open)
            const first = page.copyDialog.review
            editor.apply(Editor.setStart(0, 0.1))
            page.copyDialog.confirm()
            check("a trim during confirmation requires fresh approval", page.copyDialog.open && page.copyDialog.changed && first !== page.copyDialog.review)
            check("neither unapproved selection touched the clipboard", clipboard() === lastCopy)
            page.copyDialog.confirm()
            lastCopy = clipboard()
            check("accepting the current version copies both files", !page.copyDialog.open && lastCopy.includes(own.path) && lastCopy.split("\n").length === 2)
            checkCloseVeto()
            editor.exportPanel.start()
            check("live export requests close confirmation", !window.canClose(null, Editor) && window.exportClosePrompt.open)
            editor.volumeGrab()
            editor.volumeMove(1, 0.25)
        },
        () => {
            if (!sharing) { return }
            const editor = preview.item
            const panel = editor.exportPanel
            check("completion dismisses stop confirmation", !window.exportClosePrompt.open)
            check("an export that finished mid-drag stays on disk without auto-copy", !panel.result && panel.problem.includes("earlier edit") && clipboard() === lastCopy)
            check("flushing an open wheel gesture saves it before leaving", editor.flush() && !Editor.held() && !editor.holding && editor.edit.gains[1].volume === 0.25)
            editor.volumeRelease() // Late wheel timer after flush.
            if (Theme.moonrise) checkExportFooter("stale edit warning")
            editor.syncMove(80)
            panel.start()
        },
        () => {
            if (!sharing) { return }
            const editor = preview.item
            const panel = editor.exportPanel
            lastCopy = clipboard()
            check("an export started before sync debounce stays current after settlement", !!panel.result && lastCopy === panel.result.path)
            if (Theme.moonrise) {
                checkExportFooter("completion")
                check("the export receipt opens on success", panel.receipt)
                editor.exportDialog.close()
                preview.visible = false
            }
            if (panel.result) { console.log("librarytest: live export", panel.result.path) }
            page.copy([own])
            page.copyDialog.confirm()
            lastCopy = clipboard()
            check("after copying the original the result describes the saved file only", lastCopy === own.path && panel.resultMessage.startsWith("Export saved"))
            editor.edgeGrab()
            editor.edgeMove(0, true, 0.2)
            check("the first trim movement invalidates the displayed result", !panel.result)
            editor.edgeRelease()
            panel.start()
        },
        () => {
            if (!sharing) { return }
            const panel = preview.item.exportPanel
            check("a current numbered export can be copied again", panel.copyResult() && clipboard() === panel.result.path)
            page.copy([own])
            page.copyDialog.confirm()
            lastCopy = clipboard()
            console.log("librarytest: replace output", panel.result.path)
        },
        () => {
            if (!sharing) { return }
            const panel = preview.item.exportPanel
            check("a replaced export cannot be shared again", !panel.copyResult() && !panel.result
                  && panel.problem.includes("Export again") && lastCopy === own.path && clipboard() === lastCopy)
            if (Theme.editorOptIn) check("replaced output leaves a persistent warning", panel.problemSummary === "Check export")
            panel.start()
            check("retry clears the previous warning", !panel.problem && !panel.problemSummary)
            console.log("librarytest: external edit now")
        },
        () => {
            if (sharing) {
                const panel = preview.item.exportPanel
                check("a second window changing the stored edit blocks auto-copy", !panel.result && panel.problem.includes("earlier edit") && clipboard() === lastCopy)
                const editor = preview.item
                if (Theme.editorOptIn) check("stale export warns in the dock", editor.exportDock.action === "Check export")
                editor.volumeGrab()
                editor.volumeMove(1, 0.55)
                check("leaving during a stale wheel edit shows the unsaved dialog", !editor.flush() && editor.saveBlocked && !Editor.held() && !editor.holding)
                Editor.discard()
                preview.source = ""
            }
            page.trashNow([own])
            window.settleTrash()
        },
        () => {
            page.refresh()
            const still = mine()
            check(still ? "the trash refused the file, and the clip is back in the library" : "its file went to the trash, and the clip is gone", true)
            if (still) { console.log("librarytest: the clip left behind is", still.path) }
            check("everything else is as it was", page.clips.length === before + (still ? 1 : 0))
            console.log("librarytest:", failed === 0 ? "all well" : failed + " failed")
            Qt.exit(failed === 0 ? 0 : 1)
        }
    ]

    Timer {
        interval: 1500
        running: true
        repeat: true
        onTriggered: {
            if (preview.item && preview.item.exportPanel.running) { return }
            if (test.step < test.steps.length) { test.steps[test.step++]() }
        }
    }
}
