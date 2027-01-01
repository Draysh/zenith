import QtQuick
import Zenith

// `--forma-demo --recaptest`: goes through a session the way a person does,
// in a test's own folder (tests/recap.sh makes its three short clips), and
// says on the terminal what it found.
Item {
    id: test
    property var window: null
    property var pages: null
    property var library: null
    property int step: 0
    property int waited: 0
    property int shownMost: 0
    property bool insideCut: false
    property var session: null
    readonly property var page: pages && pages.item && pages.item.immersive ? pages.item : null

    function check(what, good) {
        console.log("recaptest: " + (good ? "ok   " : "FAIL ") + what)
        if (!good) { Qt.exit(1) }
    }
    function player() { return page.children.find(c => c.canDraw !== undefined) }
    function next() { step += 1; waited = 0 }
    Timer {
        interval: 25
        repeat: true
        running: true
        onTriggered: {
            test.waited += 1
            if (test.waited > 1400) { test.check("step " + test.step + " ends", false); stop(); return }
            test.run()
        }
    }
    function run() {
        if (step === 0) {
            if (library.loading || !library.sessions.length) { if (waited === 20) { Library.rescan(); library.refresh() } return }
            session = library.sessions[0]
            check("three clips of one game are one session", library.sessions.length === 1 && session.clips.length === 3)
            check("its oldest clip is first", session.clips[0].savedAt < session.clips[2].savedAt)
            // The first clip loses its middle; the second one's file goes.
            Editor.open(session.clips[0].id)
            Editor.split(1.0)
            Editor.split(2.4)
            Editor.remove(1)
            Editor.settle()
            check("the test's own clip is taken away", Library.trash(JSON.stringify([session.clips[1].id])) === 1)
            library.recapWanted(session)
            next()
        } else if (step === 1) {
            if (!page) { return }
            if (page.stage === "open") { return }
            check("the title gives way to the first clip", page.stage === "play" && page.at === 0)
            next()
        } else if (step === 2) {
            const at = player().position
            if (page.at === 0 && !page.covered && at > 1.12 && at < 2.3) { insideCut = true }
            if (page.at === 0) { return }
            check("what was cut out of a clip is not played", !insideCut)
            next()
        } else if (step === 3) {
            if (page.at !== 2 || page.covered) { return }
            check("a clip that is gone is passed over", page.missing === 1)
            const was = page.starred
            page.star()
            check("a clip is made a favourite", page.starred !== was)
            // On and back at once: neither clip may play under the other's name.
            page.play(0); page.play(2)
            step = 8
            waited = 0
        } else if (step === 8) {
            if (page.covered) { return }
            check("changing one's mind ends at the clip that was asked for", page.at === 2 && page.edit.clip.id === page.clip.id && !player().paused)
            player().paused = true
            step = 4
            waited = 0
        } else if (step === 4) {
            if (waited < 20) { return }
            page.seekTo(1.5)
            check("a paused clip stays", page.stage === "play" && page.at === 2)
            page.togglePlay()
            next()
        } else if (step === 5) {
            if (page.stage !== "end") { return }
            check("the last clip is followed by the end", page.at === 2)
            page.back()
            next()
        } else if (step === 6) {
            if (page.stage !== "play" || page.covered) { return }
            check("back from the end is the last clip", page.at === 2)
            page.leave(page.closed)
            next()
        } else if (step === 7) {
            if (pages.item || !library.pictured && waited < 400) { return }
            check("leaving shows the library", library.visible)
            check("the last session has its picture", library.pictured)
            console.log("recaptest: done")
            Qt.exit(0)
        }
    }
}
