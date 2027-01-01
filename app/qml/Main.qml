import QtQuick
import QtQuick.Window
import Zenith

Window {
    id: window
    width: 1360
    height: 860
    minimumWidth: 900
    minimumHeight: 600
    visible: true
    title: "Zenith"
    color: Theme.bg

    // The window has no frame from the system: the bar at the top is the
    // app's own, with the buttons to minimise, fill the screen and close
    // in it, and the window is moved by that bar and sized by its edges.
    // (`--system-frame` keeps the system's.) On Windows the window still
    // is one of the system's own kind underneath (see `ownFrame` in
    // cpp/helpers.h), which is what snapping, its shadow and its rounded
    // corners hang on.
    readonly property bool ownFrame: (Qt.platform.os === "linux" || Qt.platform.os === "windows") && Qt.application.arguments.indexOf("--system-frame") < 0
    readonly property bool filled: visibility === Window.Maximized || visibility === Window.FullScreen
    flags: ownFrame ? Qt.Window | Qt.FramelessWindowHint : Qt.Window
    function toggleFilled() { if (filled) { showNormal() } else { showMaximized() } }
    // On Windows the button that fills the screen is Windows' to hear the
    // pointer and clicks on (which is what offers Windows 11's places to
    // snap to): where the button is, for Windows to know it by, and what
    // Windows says of the pointer on it. See `FrameFilter` in cpp/helpers.h.
    readonly property rect maxButton: ownFrame ? Qt.rect(frameButtons.x + 46, 0, 46, frameButtons.height) : Qt.rect(0, 0, 0, 0)
    property bool maxHovered: false
    property bool maxPressed: false

    // New versions: looked for a little after the window opens and a few
    // times a day after that, unless the settings say not to.
    property var updates: JSON.parse(Updates.status())
    Connections {
        target: Updates
        function onChanged() {
            const was = window.updates.state
            window.updates = JSON.parse(Updates.status())
            if (window.updates.state === "failed" && was === "downloading") { window.say("The update did not go in: " + window.updates.error) }
        }
    }
    // `--update`: look for a new version now, put it in place, say how it
    // went and quit. For updating from a terminal or a script.
    readonly property bool updateAndQuit: Qt.application.arguments.indexOf("--update") >= 0
    // Leaving waits a moment: work begun as the window opened (reading the
    // clip folder, asking the recorder) is not cut off half way.
    Timer { id: leaving; property int code: 0; interval: 600; onTriggered: Qt.exit(code) }
    function leave(words, code) { console.log("zenith-clips: " + words); leaving.code = code; leaving.start() }
    // On Windows Ready only means downloaded. Launch the verified offer
    // while this process still owns it and report exactly what completed.
    function finishCommandUpdate(windows, version, launch) {
        if (!windows) { return { message: "version " + version + " is in place", code: 0 } }
        const error = launch()
        return error ? { message: error, code: 1 }
                     : { message: "started installer for version " + version, code: 0 }
    }
    onUpdatesChanged: {
        if (!updateAndQuit || leaving.running) { return }
        if (updates.state === "available") {
            if (updates.here === "portable") { Updates.install() } else { leave("version " + updates.latest + " is out; this copy does not update itself", 0) }
        } else if (updates.state === "ready") {
            const result = finishCommandUpdate(Qt.platform.os === "windows", updates.latest, () => Updates.restart())
            leave(result.message, result.code)
        }
        else if (updates.state === "current") { leave("this is the newest version", 0) }
        else if (updates.state === "failed") { leave(updates.error, 1) }
    }
    Timer { interval: 20 * 1000; running: true; onTriggered: Updates.check(false) }
    Timer { interval: 6 * 60 * 60 * 1000; running: true; repeat: true; onTriggered: Updates.check(false) }
    // Ten seconds of running is a good start: a version on trial is kept.
    // Only a working window that has drawn and opened its library can
    // retire a trial backup. The recorder may intentionally be stopped.
    function confirmStart() {
        if (firstFrame && !library.loading && !library.readProblem) { Updates.startedWell() }
    }
    Timer { interval: 10 * 1000; running: true; onTriggered: window.confirmStart() }

    // Start the new version in this one's place. Zenith only closes when
    // that was begun; when it could not be, it stays and says why.
    // The title bar and Settings share the same exit checks. Losing focus
    // commits text still in a field before flush inspects pending changes.
    function restartToFinish(launch) {
        if (Editor.exportBusy()) { say("Finish or cancel the export before restarting."); return }
        if (window.activeFocusItem) { window.activeFocusItem.focus = false }
        if (editor.item && editor.item.flush && !editor.item.flush()) { return }
        const why = launch ? launch() : Updates.restart()
        if (why === "") { Library.handoffTrash(); Qt.quit() } else { say(why) }
    }

    Connections {
        target: Settings
        function onRecorderStarted(problem) {
            if (problem) { window.say(problem) }
            Recorder.poll()
        }
        function onReloadFailed(message) { window.say("Saved locally. Recorder could not apply settings. " + message) }
    }
    function say(message) {
        if (toast.undo) {
            toast.text = message + "\n" + toast.deletion
            return
        }
        toast.text = message
        toast.shown = true
        toastTimer.interval = 3200
        toastTimer.restart()
    }
    // As `say`, with "Undo" beside the words for as long as they show:
    // clips that went to the trash can be brought back until then.
    function offerUndo(message) {
        toast.text = message
        toast.deletion = message
        toast.undo = true
        toast.shown = true
        toastTimer.interval = 7000
        toast.scheduleUndo()
        toast.Accessible.announce(message + " Undo available.")
    }
    function undo() {
        if (!toast.undo) { return }
        toast.undo = false
        library.undoTrash()
    }
    // The moment to take it back has passed: the files go to the trash.
    function settleTrash() {
        if (!toast.undo) { return }
        toast.undo = false
        library.finishTrash()
    }
    // Flush pending settings and edits before leaving. A closing window
    // hands off a persisted Undo batch without waiting for OS Trash.
    // A recap left to edit one of its clips: where it goes on.
    property var recapAfter: null
    function leaveEditor(clip) {
        if (Editor.exportBusy()) {
            say("Export in progress. Finish or cancel it before leaving.")
            return
        }
        if (editor.item && editor.item.flush && editor.item.flush() === false) { return }
        Qt.callLater(() => {
            editor.source = ""
            const back = window.recapAfter
            window.recapAfter = null
            if (clip) { editor.setSource("EditorPage.qml", { entry: clip }) }
            else if (back) { editor.setSource("RecapPage.qml", back); library.refresh() }
            else { library.refresh() }
        })
    }
    readonly property alias exportClosePrompt: closeSheet
    Connections {
        target: Editor
        function onExportFinished() {
            if (closeSheet.open && !Editor.exportBusy()) closeSheet.close()
        }
    }
    function canClose(page, job) {
        const stopping = closeSheet.open && closeSheet.stopping
        if (!stopping && job.exportBusy()) {
            closeSheet.show()
            return false
        }
        // Release the modal focus before flush can present an unsaved edit.
        // A veto must keep both the window and its export alive.
        if (closeSheet.open) closeSheet.close()
        if (page && page.flush && page.flush() === false) return false
        if (stopping) {
            // The worker clears its busy flag before Qt delivers completion.
            // A late Stop click should leave the receipt or error in view.
            if (!job.exportBusy()) return false
            job.exportCancel()
        }
        return true
    }
    onClosing: close => {
        if (!window.canClose(editor.item, Editor)) {
            close.accepted = false
            return
        }
        toast.undo = false
        Library.handoffTrash()
        Editor.settle()
        // Closed by its user is a start that went well, however short: a
        // version on trial is not taken back for being closed quickly.
        confirmStart()
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.bg
        Image {
            anchors.fill: parent
            // Preserve the one-level dither when stretching the cached strip.
            fillMode: Image.TileHorizontally
            smooth: false
            source: Theme.liquid && !Theme.moonrise && !Theme.customBackground
                    ? "image://backdrop/" + Theme.bg.toString().slice(1) + "/"
                      + Theme.backdropGlow.toString().slice(1) + "/" + Theme.backdropShade.toString().slice(1)
                    : ""
        }
    }

    Item {
        id: top
        visible: editor.immersive ? window.ownFrame && editor.item.barShown : window.ownFrame || editor.item === null
        // Everything under the question about closing waits for its answer.
        enabled: !closeSheet.open
        height: window.ownFrame ? 44 : 56
        anchors.left: parent.left
        anchors.right: parent.right

        // A custom frame and the editor can share one caption. Keep the
        // native buttons in window coordinates, including the Snap target.
        readonly property Item toolbar: window.ownFrame && editor.item && "editorHeader" in editor.item
            && editor.item.forma && !editor.item.cinema ? editor.item.editorHeader : null
        z: toolbar || (Theme.moonrise && editor.item === null) || editor.immersive ? 1 : 0

        // Never start a window gesture on the rename field, slider or buttons.
        Item {
            id: moveArea
            enabled: window.ownFrame
            x: top.toolbar ? top.toolbar.x + top.toolbar.dragStart : editor.immersive ? 140 : 0
            width: top.toolbar ? top.toolbar.dragWidth : frameButtons.x - x
            height: parent.height
            DragHandler {
                target: null
                onActiveChanged: if (active) { window.startSystemMove() }
            }
            MouseArea {
                anchors.fill: parent
                onDoubleClicked: window.toggleFilled()
            }
        }

        Row {
            visible: !top.toolbar && !editor.immersive
            anchors.left: parent.left
            anchors.leftMargin: 24
            anchors.verticalCenter: parent.verticalCenter
            spacing: 10
            Logo { visible: !Theme.liquid; size: 24; anchors.verticalCenter: parent.verticalCenter }
            Item {
                visible: Theme.liquid
                width: 24; height: 36; anchors.verticalCenter: parent.verticalCenter
                FormaSkin { kind: "brand"; active: parent.visible }
            }
            Text {
                text: "Zenith"
                color: Theme.text
                font.family: Theme.titleFamily
                font.pixelSize: 20
                font.capitalization: Theme.liquid ? Font.MixedCase : Font.AllUppercase
                font.weight: Theme.liquid ? Font.DemiBold : Font.Normal
                font.letterSpacing: 0.4
                anchors.verticalCenter: parent.verticalCenter
            }
        }
        Row {
            // The library's own: the editor and the settings have theirs.
            visible: editor.item === null
            anchors.right: frameButtons.left
            anchors.rightMargin: window.ownFrame ? 10 : 20
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8
            // A new version: one press fetches it and puts it in place,
            // another starts it.
            Btn {
                anchors.verticalCenter: parent.verticalCenter
                // A version that did not start here is not pressed on anyone
                // again; the settings still offer it.
                visible: ["available", "downloading", "ready"].indexOf(window.updates.state) >= 0 && window.updates.rolledBack !== window.updates.latest
                implicitHeight: 30
                primary: true
                enabled: window.updates.state !== "downloading"
                text: window.updates.state === "ready" ? "Restart to finish"
                    : window.updates.state === "downloading" ? "Updating  " + Math.round(window.updates.progress * 100) + "%"
                    : "Update to " + window.updates.latest
                onClicked: {
                    if (window.updates.state === "ready") { window.restartToFinish() }
                    else if (window.updates.here === "portable") { Updates.install() }
                    else { editor.setSource("SettingsPage.qml", {}) }
                }
            }
            StatusPill { anchors.verticalCenter: parent.verticalCenter }
            IconButton { shell: Theme.liquid; icon: "settings"; tip: "Settings"; onClicked: editor.setSource("SettingsPage.qml", {}) }
        }
        Row {
            id: frameButtons
            visible: window.ownFrame
            width: visible ? implicitWidth : 0
            anchors.right: parent.right
            height: parent.height
            Repeater {
                // Three, by count: what the middle one shows changes with
                // the window, and the buttons must outlive that. (Made
                // again from a new list, the one being clicked would go
                // while its click is still being heard.)
                model: 3
                Rectangle {
                    id: frameButton
                    required property int index
                    readonly property var modelData: [
                        { icon: "minus", name: "Minimise" },
                        { icon: window.filled ? "squares" : "square", name: window.filled ? "Restore" : "Maximise" },
                        { icon: "x", name: "Close" }
                    ][index]
                    function press() {
                        if (index === 0) { window.showMinimized() }
                        else if (index === 1) { window.toggleFilled() }
                        else { window.close() }
                    }
                    width: 46
                    height: frameButtons.height
                    // The pointer is on it: as the app sees it, or, for
                    // the button that fills the screen, as Windows says.
                    readonly property bool over: frameArea.containsMouse || (index === 1 && window.maxHovered)
                    readonly property bool down: frameArea.pressed || (index === 1 && window.maxPressed)
                    color: !over ? "transparent" : index === 2 ? Theme.record : down ? Theme.hover : Theme.raised
                    Behavior on color { ColorAnimation { duration: Theme.quick } }
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.name
                    Accessible.onPressAction: press()
                    Icon {
                        anchors.centerIn: parent
                        name: frameButton.modelData.icon
                        size: 15
                        color: frameButton.over ? (frameButton.index === 2 ? "#FFFFFF" : Theme.text) : Theme.textDim
                    }
                    MouseArea { id: frameArea; anchors.fill: parent; hoverEnabled: true; onClicked: frameButton.press() }
                }
            }
        }
        Rectangle { visible: !top.toolbar && !Theme.moonrise; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line; opacity: 0.6 }
    }

    LibraryPage {
        id: library
        enabled: !closeSheet.open
        visible: editor.item === null
        // The last session's picture goes up under the window's bar.
        anchors.top: Theme.moonrise ? parent.top : top.bottom
        topInset: Theme.moonrise ? top.height : 0
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        onSay: message => window.say(message)
        onOfferUndo: message => window.offerUndo(message)
        onUndoAsked: window.undo()
        onSettingsWanted: editor.setSource("SettingsPage.qml", {})
        onGameSettingsWanted: editor.setSource("SettingsPage.qml", { openGames: true })
        onOpenClip: clip => editor.setSource("EditorPage.qml", { entry: clip })
        onRecapWanted: session => editor.setSource("RecapPage.qml", { session: session })
    }

    // The editor and the settings take the whole window, over the library.
    Rectangle { anchors.fill: editor; color: Theme.bg; visible: !Theme.liquid && editor.item !== null }
    Loader {
        id: editor
        enabled: !closeSheet.open
        anchors.fill: parent
        // A page that fills the window has its own say over the bar.
        readonly property bool immersive: !!(item && item.immersive)
        anchors.topMargin: window.ownFrame && !top.toolbar && !immersive ? top.height : 0
        readonly property real captionWidth: top.toolbar ? frameButtons.width : 0
        focus: true
        onLoaded: item.forceActiveFocus()
        onSourceChanged: window.pendingClip = ""
    }
    Connections {
        target: editor.item
        // Not every page has every one of these to say.
        ignoreUnknownSignals: true
        function onClosed() { window.leaveEditor(null) }
        function onRestartRequested() { window.restartToFinish() }
        // From one clip to another: once the page that asked is done with
        // asking, it goes and the other clip's comes.
        function onOpenClip(clip) { window.leaveEditor(clip) }
        function onEditing(clip, index) {
            const after = { session: editor.item.session, startAt: index }
            Qt.callLater(() => { window.recapAfter = after; editor.setSource("EditorPage.qml", { entry: clip }) })
        }
        function onSay(message) { window.say(message) }
        // From the settings: the first steps once more.
        function onWelcome() { Qt.callLater(() => { editor.source = ""; editor.setSource("WelcomePage.qml", {}) }) }
    }

    property string pendingClip: ""
    Timer {
        interval: 200
        running: window.pendingClip !== ""
        onTriggered: {
            if (!toast.shown && window.pendingClip) {
                toast.text = qsTr("Opening clip…")
                toast.shown = true
            }
        }
    }
    onPendingClipChanged: {
        if (!pendingClip && toast.text === qsTr("Opening clip…")) { toast.shown = false }
    }
    Connections {
        target: Library
        function onClipOpened(path, entry, problem) {
            if (path !== window.pendingClip) { return }
            window.pendingClip = ""
            if (problem) { window.say(problem); return }
            editor.setSource("EditorPage.qml", { entry: JSON.parse(entry) })
        }
    }

    // `--edit` opens the newest clip in the editor at once; `--size
    // 2560x1400` opens the window that big, for a look at a large screen.
    Component.onCompleted: {
        if (window.updates.recoveryError) { window.say(window.updates.recoveryError) }
        const size = Qt.application.arguments.indexOf("--size")
        if (size >= 0) {
            const wanted = (Qt.application.arguments[size + 1] || "").split("x").map(n => parseInt(n))
            if (wanted[0] > 0 && wanted[1] > 0) { width = wanted[0]; height = wanted[1] }
        }
        // `--wear "#22BFFF,#04080D"`: another highlight and background, for a
        // look at them. Nothing is kept.
        const wear = Qt.application.arguments.indexOf("--wear")
        if (wear >= 0 && Qt.application.arguments.includes("--forma-demo")) {
            const colours = (Qt.application.arguments[wear + 1] || "").split(",")
            Theme.ownAccent = colours[0] || ""
            Theme.ownBg = colours[1] || ""
        }
        if (updateAndQuit) { Updates.check(true) }
        if (Settings.firstRun() || Qt.application.arguments.indexOf("--welcome") >= 0) {
            editor.setSource("WelcomePage.qml", {})
        }
        if (Qt.application.arguments.indexOf("--settings") >= 0) {
            editor.setSource("SettingsPage.qml", {})
        }
        const open = Qt.application.arguments.indexOf("--open")
        if (open >= 0) {
            pendingClip = Qt.application.arguments[open + 1] || ""
            if (pendingClip) { Library.openClip(pendingClip) }
            else { window.say("Choose a clip to open.") }
        }
        if (Qt.application.arguments.indexOf("--recap") >= 0) {
            Library.rescan()
            const sessions = JSON.parse(Library.sessions())
            if (sessions.length) { editor.setSource("RecapPage.qml", { session: sessions[0] }) }
        }
        if (Qt.application.arguments.indexOf("--edit") >= 0) {
            // A library not read yet (a test's fresh one) has its clips first.
            Library.rescan()
            const clips = JSON.parse(Library.clips("{}"))
            if (clips.error) { window.say(clips.error); return }
            const pick = clips.find(c => c.game !== "Desktop") || clips[0]
            if (pick) { editor.setSource("EditorPage.qml", { entry: pick }) }
        }
    }

    Rectangle {
        id: toast
        property string deletion: ""
        property bool shown: false
        property alias text: toastText.text
        // "Undo" is offered beside the words.
        property bool undo: false
        // Give a fresh Undo window after leaving the toast. Hovering the
        // message should protect the action just like tabbing to the button.
        HoverHandler { id: toastHover; enabled: toast.undo }
        readonly property bool holdUndo: undoButton.activeFocus || toastHover.hovered
        function scheduleUndo() {
            if (!undo) return
            if (holdUndo) toastTimer.stop()
            else toastTimer.restart()
        }
        onHoldUndoChanged: scheduleUndo()
        readonly property int extra: undo ? undoButton.width + 12 : 0
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        // Over the library's selection bar, when that is there.
        anchors.bottomMargin: (shown ? 28 : 8) + (library.visible ? library.lift : editor.item?.toastLift ?? 0)
        opacity: shown ? 1 : 0
        visible: shown || opacity > 0
        // As wide as its words, up to the window: longer ones wrap.
        width: Math.min(parent.width - 48, toastText.implicitWidth + 32 + extra)
        height: Math.max(40, toastText.implicitHeight + 20)
        radius: Theme.radius
        // A box of the window's own, a step lighter than what it lies
        // on, with the highlight down its side to catch the eye.
        color: Theme.hover
        border.color: Theme.line
        clip: true
        Rectangle { width: 3; height: parent.height; color: Theme.accent }
        Behavior on opacity { NumberAnimation { duration: Theme.smooth } }
        Behavior on anchors.bottomMargin { NumberAnimation { duration: Theme.smooth; easing.type: Easing.OutCubic } }
        Text {
            id: toastText
            textFormat: Text.PlainText
            anchors.verticalCenter: parent.verticalCenter
            x: 16
            width: parent.width - 32 - toast.extra
            horizontalAlignment: toast.undo ? Text.AlignLeft : Text.AlignHCenter
            wrapMode: Text.Wrap
            color: Theme.text
            font.family: Theme.family
            font.pixelSize: Theme.body
            font.weight: Font.Medium
        }
        Rectangle {
            id: undoButton
            visible: toast.undo
            anchors.right: parent.right
            anchors.rightMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            width: undoWords.implicitWidth + 24
            height: 28
            radius: 2
            color: undoArea.containsMouse ? Theme.actionHover : Theme.action
            activeFocusOnTab: true
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { if (!event.isAutoRepeat) window.undo(); event.accepted = true }
            }
            Accessible.role: Accessible.Button
            Accessible.name: "Undo"
            Accessible.description: toast.deletion
            Accessible.onPressAction: window.undo()
            Text {
                id: undoWords
                anchors.centerIn: parent
                text: "Undo"
                color: Theme.actionInk
                font.family: Theme.family
                font.pixelSize: Theme.body
                font.weight: Font.DemiBold
            }
            MouseArea {
                id: undoArea
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: window.undo()
            }
            FocusRing {}
        }
        Timer { id: toastTimer; interval: 3200; onTriggered: { window.settleTrash(); toast.shown = false } }
    }

    // Closing with an export running: it is the user's to say that the
    // export is to be stopped.
    Sheet {
        id: closeSheet
        // QWindow.close() sends its close event synchronously. Consent lives
        // only for that call, including when a failed save prevents closing.
        property bool stopping: false
        function stopAndClose(requestClose) {
            if (!open || stopping) return
            stopping = true
            try { requestClose() } finally { stopping = false }
        }
        title: "Stop the export and close?"
        onClosed: (editor.item || library).forceActiveFocus()
        Text {
            width: parent.width
            wrapMode: Text.Wrap
            text: "An export is still running. Closing Zenith now stops it, and nothing of it is kept."
            color: Theme.textDim
            font.family: Theme.family
            font.pixelSize: Theme.body
            lineHeight: 1.3
        }
        Row {
            anchors.right: parent.right
            spacing: 10
            Btn { text: "Keep exporting"; onClicked: closeSheet.close() }
            Btn {
                primary: true
                text: "Stop and close"
                onClicked: closeSheet.stopAndClose(() => window.close())
            }
        }
    }

    // The window's own edges and corners, to size it by. Nothing is drawn
    // there, and they are not for sizing when the window fills the screen.
    Item {
        anchors.fill: parent
        visible: window.ownFrame
        z: 100
        Repeater {
            model: [
                { edges: Qt.TopEdge, cursor: Qt.SizeVerCursor }, { edges: Qt.BottomEdge, cursor: Qt.SizeVerCursor },
                { edges: Qt.LeftEdge, cursor: Qt.SizeHorCursor }, { edges: Qt.RightEdge, cursor: Qt.SizeHorCursor },
                { edges: Qt.TopEdge | Qt.LeftEdge, cursor: Qt.SizeFDiagCursor }, { edges: Qt.BottomEdge | Qt.RightEdge, cursor: Qt.SizeFDiagCursor },
                { edges: Qt.TopEdge | Qt.RightEdge, cursor: Qt.SizeBDiagCursor }, { edges: Qt.BottomEdge | Qt.LeftEdge, cursor: Qt.SizeBDiagCursor }
            ]
            MouseArea {
                required property var modelData
                readonly property bool corner: (modelData.edges & (Qt.TopEdge | Qt.BottomEdge)) && (modelData.edges & (Qt.LeftEdge | Qt.RightEdge))
                readonly property int reach: corner ? 10 : 4
                x: modelData.edges & Qt.RightEdge ? parent.width - width : 0
                y: modelData.edges & Qt.BottomEdge ? parent.height - height : 0
                width: modelData.edges & (Qt.LeftEdge | Qt.RightEdge) ? reach : parent.width
                height: modelData.edges & (Qt.TopEdge | Qt.BottomEdge) ? reach : parent.height
                enabled: !window.filled
                cursorShape: modelData.cursor
                onPressed: window.startSystemResize(modelData.edges)
            }
        }
    }

    // The test modes below (`--selftest`, `--scrolltest`, `--librarytest`,
    // `--resizetest`) never work on the user's own settings, library or
    // clips: `main.rs` gives them a folder of their own before anything is
    // read, with copies of the video named by `--test-clip` (or after
    // `--librarytest`) as its clips.
    //
    // `--edit --selftest`: edit the newest clip the way a person would (two
    // cuts, the middle removed, a track muted), export it for Discord, say
    // how that went on the terminal, and quit. Leaves the clip as it was.
    // `--settings --selftest`: change three settings and keep them.
    Timer {
        id: selfTest
        property int waiting: 0
        interval: waiting === 0 ? 1500 : 200
        running: Qt.application.arguments.indexOf("--selftest") >= 0
        onTriggered: {
            if (Qt.application.arguments.includes("--close-on-undo")) {
                if (library.clips.length !== 8) { Qt.exit(1); return }
                library.trashNow([library.clips[0]])
                if (!toast.undo) { Qt.exit(1); return }
                undoButton.forceActiveFocus(Qt.TabFocusReason)
                if (!toast.holdUndo || toastTimer.running) {
                    console.error("selftest: Undo expired while focused"); Qt.exit(1); return
                }
                library.forceActiveFocus()
                if (!toastHover.hovered && !toastTimer.running) {
                    console.error("selftest: Undo did not resume"); Qt.exit(1); return
                }
                window.close()
                return
            }
            const page = editor.item
            if (!page) { console.log("selftest: no clip to edit"); Qt.quit(); return }
            // Write a different window's choice through the same bridge,
            // leaving this page and its baseline untouched.
            function setOtherMic(enabled) {
                const seen = Settings.load()
                const other = JSON.parse(seen)
                other.audio.microphone = enabled
                const kept = JSON.parse(Settings.save(seen, JSON.stringify(other)))
                return !!kept.audio && kept.audio.microphone === enabled
            }
            if (Qt.application.arguments.includes("--welcome")) {
                // Probing Windows capture devices can outlast the initial timer.
                // Wait for the same decision and layout the user sees, including
                // the six-second fallback when hardware does not answer.
                // On Windows the probe can finish in the timer's frame.
                // The record step is then visible before the column has
                // laid out its rows. Wait for the compact review control.
                if ((page.step === "checking" || (page.step === "record" && !page.reviewAvailable))
                        && selfTest.waiting < 40) {
                    selfTest.waiting++
                    selfTest.restart()
                    return
                }
                console.log("selftest: welcome step", page.step, "needs consent", page.needsConsent,
                            "audio visible", page.audioInView, "waits", selfTest.waiting)
                if (page.step !== "record" || !page.needsConsent || !page.reviewAvailable || page.audioInView) {
                    console.error("selftest: expected compact recording consent"); Qt.exit(1); return
                }
                page.reviewOptions()
                if (!page.audioInView || Settings.recordingAllowed()) { console.error("selftest: reviewing audio must not enable recording"); Qt.exit(1); return }
                if (page.cfg.audio.microphone || !setOtherMic(true)) { console.error("selftest: second window could not change microphone"); Qt.exit(1); return }
                page.next()
                if (!page.saveBlocked || !page.cfg.audio.microphone || Settings.recordingAllowed()) { console.error("selftest: stale consent was not blocked"); Qt.exit(1); return }
                page.discardSettings()
                page.set("audio", "microphone", false)
                if (!page.flush() || JSON.parse(Settings.load()).audio.microphone) { console.error("selftest: microphone choice did not persist"); Qt.exit(1); return }
                console.log("selftest: stale untouched setup blocked and choices reviewed")
                if (!Qt.application.arguments.includes("--defer-consent")) {
                    // Opposite order. Another setup window queued a change
                    // just before this one approved the unchanged config.
                    const seen = Settings.load()
                    const queued = JSON.parse(seen)
                    queued.audio.microphone = true
                    page.next()
                    const late = JSON.parse(Settings.save(seen, JSON.stringify(queued)))
                    if (!late.conflict || JSON.parse(Settings.load()).audio.microphone) { Qt.exit(1); return }
                    console.log("selftest: consent invalidates a queued microphone change")
                }
                console.log("selftest: compact setup reviewed, recording allowed", Settings.recordingAllowed())
                Qt.quit()
                return
            }
            if (page.cfg) {
                // Exercise the real restart guard with an uncommitted invalid
                // path. The fake launcher must not be reached on save failure.
                if (page.folderField) {
                    const oldFolder = page.cfg.library.dir
                    if (Qt.application.arguments.includes("--close-settings")) {
                        page.folderField.edit()
                        page.folderField.text = oldFolder + "/Before close"
                        window.close()
                        return
                    }
                    let launches = 0
                    const install = () => { launches++; return "" }
                    if (finishCommandUpdate(false, "2", install).code || launches
                        || finishCommandUpdate(true, "2", install).message !== "started installer for version 2"
                        || launches !== 1 || finishCommandUpdate(true, "2", () => "failed").code !== 1) {
                        console.error("selftest: command update handoff"); Qt.exit(1); return
                    }
                    console.log("selftest: command update handoff passed")
                    page.folderField.edit()
                    page.folderField.text = oldFolder + "/Typed"
                    if (!page.flush() || JSON.parse(Settings.load()).library.dir !== oldFolder + "/Typed") {
                        console.error("selftest: lost a focused folder"); Qt.exit(1); return
                    }
                    page.folderField.edit()
                    page.folderField.text = oldFolder
                    if (!page.flush() || JSON.parse(Settings.load()).library.dir !== oldFolder) { Qt.exit(1); return }
                    page.folderField.edit()
                    page.folderField.text = "invalid-relative"
                    page.leave()
                    if (!page.saveBlocked || JSON.parse(Settings.load()).library.dir !== oldFolder) { Qt.exit(1); return }
                    page.discardSettings()
                    console.log("selftest: focused settings exit passed")
                    page.folderField.edit()
                    page.folderField.text = "relative-folder"
                    let calls = 0
                    const launch = () => { calls++; return "Test launch" }
                    window.restartToFinish(launch)
                    if (calls || !page.saveBlocked) { console.error("selftest: restart bypassed settings"); Qt.exit(1); return }
                    page.discardSettings()
                    if (page.cfg.library.dir !== oldFolder || page.saveBlocked) { Qt.exit(1); return }
                    window.restartToFinish(launch)
                    const mics = page.withChosen([], "USB", true)
                    if (calls !== 1 || mics[0].name !== "default_input" || !mics[1].label.includes("Paused")) { Qt.exit(1); return }
                    console.log("selftest: restart guard and missing input passed")
                    page.set("audio", "microphone", true)
                    if (!page.flush() || !setOtherMic(false)) { Qt.exit(1); return }
                    page.set("capture", "fps", 30)
                    if (page.flush() || !page.saveBlocked || page.cfg.audio.microphone
                        || JSON.parse(Settings.load()).audio.microphone) { Qt.exit(1); return }
                    page.discardSettings()
                    console.log("selftest: stale settings cannot re-enable the microphone")
                }
                if (page.folderField) {
                    if (Theme.timecode(9.999) !== "0:10.00" || Theme.timecode(59.999) !== "1:00.00"
                        || Theme.timecode(75.432) !== "1:15.43") { Qt.exit(1); return }
                    const preference = page.cfg.appearance.reduce_motion
                    page.set("appearance", "reduce_motion", true)
                    if (!Theme.quiet || Theme.quick || Theme.smooth || !page.flush()
                        || !JSON.parse(Settings.load()).appearance.reduce_motion) {
                        console.error("selftest: reduced motion failed"); Qt.exit(1); return
                    }
                    page.set("appearance", "reduce_motion", preference)
                    if (!page.flush() || Theme.reduceMotion !== preference) { Qt.exit(1); return }
                    console.log("selftest: motion preference and timecode carry passed")
                }
                if (Theme.editorOptIn && page.folderField) {
                    const original = page.cfg[Theme.paletteKey]
                    if (Theme.moonrise) {
                        for (const bg of ["", "#0A1024", "#787878", "#F5F5FA"]) {
                            page.set(Theme.paletteKey, "background", bg)
                            if (Theme.warningSurface.a !== 1 || Theme.contrast(Theme.warningInk, Theme.warningSurface) < 4.5
                                || Theme.contrast(Theme.warningEdge, Theme.warningSurface) < 3) {
                                console.error("selftest: warning contrast", bg); Qt.exit(1); return
                            }
                        }
                        console.log("selftest: warning contrast passed")
                    }
                    const swatches = {accent: "#6FE08A", action: "#FFB454", background: "#0A1024", line: "#5E6E78"}
                    for (const key of Object.keys(swatches)) page.set(Theme.paletteKey, key, swatches[key])
                    const matches = () => Qt.colorEqual(Theme.bg, swatches.background)
                        && Qt.colorEqual(Theme.accent, swatches.accent)
                        && Qt.colorEqual(Theme.action, swatches.action)
                        && Qt.colorEqual(Theme.line, swatches.line)
                    if (!matches() || !page.flush()) { console.error("selftest: live palette"); Qt.exit(1); return }
                    const saved = JSON.parse(Settings.load())[Theme.paletteKey]
                    if (!Object.keys(swatches).every(key => Qt.colorEqual(saved[key], swatches[key]))) {
                        console.error("selftest: saved palette"); Qt.exit(1); return
                    }
                    page.set(Theme.paletteKey, "background", "#F5F5FA")
                    if (!Theme.light || Theme.contrast(Theme.text, Theme.bg) < 4.5) { Qt.exit(1); return }
                    for (const key of Object.keys(swatches)) page.set(Theme.paletteKey, key, original[key])
                    if (!page.flush() || !Qt.colorEqual(Theme.bg, original.background || Theme.bgDefault)
                        || !Qt.colorEqual(Theme.chosenAccent, original.accent || Theme.accentDefault)) {
                        console.error("selftest: reset palette"); Qt.exit(1); return
                    }
                    console.log("selftest: live, saved and restored palette")
                }
                // The settings page: change three things and keep them.
                page.set("capture", "fps", 30)
                page.set("capture", "buffer_secs", 90)
                page.set("capture", "resolution", "1920x1080")
                if (!page.flush()) { Qt.exit(1); return }
                console.log("selftest: settings", JSON.stringify(page.cfg.capture), JSON.stringify(page.estimate))
                Qt.quit()
                return
            }
            if (page.forma && window.ownFrame && !page.cinema) {
                const bar = page.editorHeader
                const picture = page.videoItem
                if (editor.y !== 0 || top.toolbar !== bar || moveArea.width < 64 ||
                    bar.x + bar.width > frameButtons.x || window.maxButton.x !== window.width - 92) {
                    console.error("selftest: shared caption geometry"); Qt.exit(1); return
                }
                page.toggleCinema()
                if (!page.cinema || top.toolbar || editor.y !== top.height) {
                    console.error("selftest: cinema caption"); Qt.exit(1); return
                }
                page.toggleCinema()
                if (page.videoItem !== picture || top.toolbar !== bar || editor.y !== 0) {
                    console.error("selftest: editor remounted"); Qt.exit(1); return
                }
                console.log("selftest: shared caption and continuous video passed")
            }
            const d = page.edit.duration
            page.apply(Editor.split(d * 0.3))
            page.apply(Editor.split(d * 0.6))
            page.apply(Editor.remove(1))
            page.apply(Editor.setMuted(page.edit.gains.length - 1, true))
            console.log("selftest: kept", page.edit.kept.toFixed(2), "of", d.toFixed(2), "in", page.edit.segments.length, "parts; undo", page.edit.canUndo)
            console.log("selftest: plan", Editor.plan(20))
            const panel = page.exportPanel
            panel.choice = "custom"
            panel.sizeText = ""
            if (panel.validSize || page.previewHeight < 155) { console.error("selftest: invalid bounds or size"); Qt.exit(1); return }
            panel.sizeText = "100"
            panel.choice = "discord"
            panel.start()
        }
    }
    Connections {
        target: Editor
        enabled: Qt.application.arguments.indexOf("--selftest") >= 0
        function onExportFinished(clip, path, bytes, error) {
            console.log("selftest: exported", path, bytes, "bytes", error === "" ? "ok" : error)
            // Every step taken back, one at a time: the clip as it was.
            const page = editor.item
            Qt.callLater(() => {
                if (!page.exportPanel.result) { console.error("selftest: missing current export"); Qt.exit(1); return }
                const feed = page.clipFeed
                if (feed.height < 50 || feed.count < 2 || feed.here < 0) {
                    console.error("selftest: missing library after export", feed.height, feed.count, feed.here)
                    Qt.exit(1); return
                }
                feed.positionViewAtIndex(feed.here, ListView.Contain)
                feed.forceLayout()
                const row = feed.itemAtIndex(feed.here)
                page.rename("New highlight")
                if (!row || row.displayTitle !== "New highlight" || !row.Accessible.name.startsWith("New highlight,")) {
                    console.error("selftest: stale open row after rename"); Qt.exit(1); return
                }
                const plan = () => page.exportPanel.plan.text
                if (!plan().includes("mixed audio")) { Qt.exit(1); return }
                for (let i = 0; i < page.edit.gains.length; i++) { page.apply(Editor.setMuted(i, true)) }
                if (!plan().includes("video only")) { console.error("selftest: muted plan"); Qt.exit(1); return }
                page.apply(Editor.setVolume(0, 0))
                page.apply(Editor.setMuted(0, false))
                if (!plan().includes("video only")) { console.error("selftest: zero gain plan"); Qt.exit(1); return }
                page.apply(Editor.setVolume(0, 1))
                if (!plan().includes("mixed audio")) { Qt.exit(1); return }
                console.log("selftest: post-export feed, rename and audio labels passed")
                for (let steps = 0; page.edit.canUndo && steps < 50; steps++) { page.apply(Editor.undo()) }
                if (page.exportPanel.result || page.edit.changed) { console.error("selftest: stale export or edit"); Qt.exit(1); return }
                console.log("selftest: undone; the clip is as it was")
                Qt.quit()
            })
        }
    }

    // `--scrolltest`: for checking a large library without a person. Runs
    // the library from top to bottom in four seconds, says on the terminal
    // how long it took to open, how many cards were made and how the
    // frames came, and quits.
    readonly property real born: Date.now()
    property real firstFrame: 0
    onFrameSwapped: {
        const now = Date.now()
        if (firstFrame === 0) { firstFrame = now - born }
        if (library.awaitingPaint) {
            library.readyMs = now - library.listStarted
            library.awaitingPaint = false
        }
        if (scrollRun.running) {
            scrollTest.frames += 1
            if (scrollTest.last > 0) { scrollTest.worst = Math.max(scrollTest.worst, now - scrollTest.last) }
            scrollTest.last = now
        }
    }
    Timer {
        id: scrollTest
        property int frames: 0
        property real worst: 0
        property real last: 0
        property int cardsAtOpen: 0
        interval: 3000
        running: Qt.application.arguments.indexOf("--scrolltest") >= 0
        onTriggered: {
            if (library.loading || library.awaitingPaint) { restart(); return }
            cardsAtOpen = library.cardsMade
            scrollRun.start()
        }
    }
    NumberAnimation {
        id: scrollRun
        target: library.scroller
        property: "contentY"
        from: 0
        to: Math.max(0, library.scroller.contentHeight - library.scroller.height)
        duration: 4000
        onFinished: {
            console.log("scrolltest:", library.clips.length, "clips; first frame after", window.firstFrame, "ms; listed in", library.listMs, "ms, laid out in", library.drawMs, "ms, painted in", library.readyMs, "ms;",
                scrollTest.cardsAtOpen, "cards made at open,", library.cardsMade - scrollTest.cardsAtOpen, "more while scrolling;",
                scrollTest.frames, "frames in 4 s, the longest wait between two", scrollTest.worst, "ms")
            Qt.quit()
        }
    }

    // `--librarytest`: see LibraryTest.qml.
    Loader {
        active: Qt.application.arguments.indexOf("--librarytest") >= 0
        source: "LibraryTest.qml"
        onLoaded: { item.page = library; item.window = window }
    }
    Loader {
        active: Qt.application.arguments.indexOf("--recaptest") >= 0 && Qt.application.arguments.includes("--forma-demo")
        source: "RecapTest.qml"
        onLoaded: { item.window = window; item.pages = editor; item.library = library }
    }

    // `--resizetest`: the window is sized back and forth quickly for a few
    // seconds, as by a hand at its edge, and the program quits. The log
    // then says how drawing went meanwhile (see `watchSizing`).
    SequentialAnimation {
        running: Qt.application.arguments.indexOf("--resizetest") >= 0
        PauseAnimation { duration: 3000 }
        SequentialAnimation {
            loops: 3
            ParallelAnimation {
                NumberAnimation { target: window; property: "width"; to: 2300; duration: 500; easing.type: Easing.InOutQuad }
                NumberAnimation { target: window; property: "height"; to: 1340; duration: 500; easing.type: Easing.InOutQuad }
            }
            ParallelAnimation {
                NumberAnimation { target: window; property: "width"; to: 1100; duration: 500; easing.type: Easing.InOutQuad }
                NumberAnimation { target: window; property: "height"; to: 700; duration: 500; easing.type: Easing.InOutQuad }
            }
        }
        PauseAnimation { duration: 1500 }
        ScriptAction { script: Qt.quit() }
    }

    // For checking a screen without a person looking: `--shot file.png`
    // saves a picture of the window there and quits.
    Timer {
        readonly property int at: Qt.application.arguments.indexOf("--shot")
        readonly property int late: Qt.application.arguments.indexOf("--shot-after")
        interval: late >= 0 ? parseInt(Qt.application.arguments[late + 1]) || 2500 : 2500
        running: at >= 0
        onTriggered: window.contentItem.grabToImage(function (result) {
            result.saveToFile(Qt.application.arguments[at + 1])
            Qt.quit()
        })
    }
}
