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
    function clipboard() { pasteTarget.clear(); pasteTarget.paste(); return pasteTarget.text }
    property string lastCopy: ""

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
            page.go(0, false)
            check("a visible keyboard cursor has a target", page.keyboardTargets()[0]?.id === page.clips[0].id)
            page.press(1, Qt.ControlModifier)
            page.press(4, Qt.ShiftModifier)
            check("Ctrl and Shift clicks pick a range of 4", page.pickedCount === 4)
            page.press(2, 0)
            check("a plain click while picking leaves one out", page.pickedCount === 3)
            check("keyboard shortcuts still target the three selected clips", page.keyboardTargets().length === 3)
            page.press(2, 0)
            picture("selection")
        },
        () => {
            const were = page.pickedClips.map(c => c.favorite)
            page.favorite(page.pickedClips)
            check("one press favourites all 4", page.pickedCount === 4 && page.pickedClips.every(c => c.favorite))
            page.favorite(page.pickedClips)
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
            picture("move")
            if (args.includes("--recovery-test")) { console.log("librarytest: touch clip", own.path) }
        },
        () => {
            page.closeSheets()
            if (args.includes("--recovery-test")) {
                Library.rescan()
                const fresh = mine()
                check("a timestamp change offers recovery", fresh.previous === own.id && fresh.notes === "")
                page.copy([fresh])
                check("copying the original requires review while recovery is pending", page.copyDialog.open && page.copyDialog.recovery?.id === fresh.id)
                if (page.copyDialog.recovery) {
                    page.copyDialog.reviewPrevious()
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
            editor.volumeGrab(a)
            editor.volumeMove(0, 0.73456, a)
            editor.volumeRelease(a)
            check("gain keeps its precision", a.value === 0.73456)
            editor.undoEdit()
            for (let notch = 0; notch < 5; ++notch) { a.wheelBy(-1) }
            editor.finishHold()
            a.nudge(1)
            check("95 percent followed by a key saves without a false conflict",
                  !editor.edit.error && a.value === 1 && editor.flush())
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
            check("keyboard nudge is ten points", Math.abs(editor.edit.gains[0].volume - 0.92) < 0.00001)
            rows.itemAt(0).muteButton.clicked()
            rows.itemAt(0).muteButton.clicked()
            check("unmute restores gain", !editor.edit.gains[0].muted && Math.abs(editor.edit.gains[0].volume - 0.92) < 0.00001)
            for (let i = 0; i < 4; ++i) { editor.undoEdit() }
            a.pressed()
            a.moved(0.42)
            editor.undoEdit()
            a.moved(1.7)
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
        },
        () => {
            if (!sharing) { return }
            const editor = preview.item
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
            editor.exportPanel.start()
            editor.volumeGrab()
            editor.volumeMove(1, 0.25)
        },
        () => {
            if (!sharing) { return }
            const editor = preview.item
            const panel = editor.exportPanel
            check("an export that finished mid-drag stays on disk without auto-copy", !panel.result && panel.problem.includes("earlier edit") && clipboard() === lastCopy)
            check("flushing an open wheel gesture saves it before leaving", editor.flush() && !Editor.held() && !editor.holding && editor.edit.gains[1].volume === 0.25)
            editor.volumeRelease() // Late wheel timer after flush.
            editor.syncMove(80)
            panel.start()
        },
        () => {
            if (!sharing) { return }
            const editor = preview.item
            const panel = editor.exportPanel
            lastCopy = clipboard()
            check("an export started before sync debounce stays current after settlement", !!panel.result && lastCopy === panel.result.path)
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
            panel.start()
            console.log("librarytest: external edit now")
        },
        () => {
            if (sharing) {
                const panel = preview.item.exportPanel
                check("a second window changing the stored edit blocks auto-copy", !panel.result && panel.problem.includes("earlier edit") && clipboard() === lastCopy)
                const editor = preview.item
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
