import QtQuick
import Zenith

// Exporting the edit, in the corner of the editor: pick where it has to
// fit from a list that opens, see what that will look like, and get a
// file that is ready to paste. As tall as what it holds.
Item {
    id: panel
    readonly property bool forma: Theme.editorOptIn || Qt.application.arguments.includes("--forma-export")
    readonly property bool full: choice === "full"
    property string lastShare: "discord"
    function choose(key) {
        if (key === choice || running) { return }
        if (!full) { lastShare = choice }
        sizes.open = false
        choice = key
        result = null
        problem = ""
    }
    readonly property bool painted: (Theme.editorOptIn || heading.painted) && modeFace.painted
    readonly property bool exportEnabled: !running && !blocked && validSize && !plan.bad
    function focusOptions() {
        if (!visible) return
        const action = running ? cancel : result ? copy : full ? quality : validSize ? sizes : amount
        action.forceActiveFocus(Qt.TabFocusReason)
    }
    // Deterministic view states for offscreen review, limited to disposable profiles.
    Timer {
        interval: 450
        running: panel.forma && Qt.application.arguments.includes("--forma-demo")
        onTriggered: {
            const args = Qt.application.arguments
            if (args.includes("--forma-light")) { Theme.ownBg = "#f4f4f6" }
            if (args.includes("--forma-full")) { panel.choose("full") }
            if (args.includes("--forma-custom") || args.includes("--forma-invalid")) {
                panel.choose("custom")
                if (args.includes("--forma-invalid")) { amount.text = ""; amount.forceActiveFocus() }
            }
        }
    }
    // Bumped by the editor whenever the edit changes, so the plans are worked out again.
    property int revision: 0
    // The clip this panel exports: progress and results of another clip's
    // export are not this panel's.
    property var clipId: -1
    // The clip's name, which the exported file gets too.
    property string title: ""
    signal renamed(string name)
    // Enter was pressed in the name: the keyboard is the editor's again.
    signal entered()
    property string choice: "discord"
    property alias sizeText: amount.text
    property int customMegabytes: 100
    property bool running: false
    property real progress: 0
    property var result: null
    readonly property bool progressPainted: workingMark.painted
    readonly property bool successPainted: savedMark.painted
    readonly property bool warningPainted: failedMark.painted
    readonly property alias resultMessage: resultLabel.text
    // Revision drives plan refresh only. The visible draft changes during
    // drags and sync nudges, independently of undo grouping and saving.
    property var edit: null
    property bool blocked: false
    function draft() { return edit ? JSON.stringify([edit.segments, edit.gains, edit.audioOffsetMs]) : "" }
    property string startedWith: ""
    readonly property bool validSize: choice !== "custom" || (amount.acceptableInput && Number(amount.text) === customMegabytes)
    function invalidate() {
        if (result !== null) {
            problem = result.full ? "Edit changed. Save a new version." : "Edit changed. The clipboard may still contain the previous export."
            result = null
        }
    }
    // Both clipboard and drag carry file URLs. A name alone can refer to
    // different footage by the time the user returns to the result card.
    function checkOutput() {
        if (!result) { return false }
        if (Editor.exportCurrent(result.path)) { return true }
        result = null
        problem = "The export or clip changed or is unavailable. Export again before sharing. Check your clipboard before pasting."
        return false
    }
    function copyResult() {
        if (!checkOutput()) { return false }
        Library.copyToClipboard(result.path)
        return true
    }
    onEditChanged: if (result !== null && startedWith !== draft()) { invalidate() }
    onCustomMegabytesChanged: invalidate()
    property string problem: ""
    signal say(string message)

    readonly property var presets: [
        { key: "discord", label: "Discord", note: "Free accounts", megabytes: 20 },
        { key: "basic", label: "Nitro Basic", note: "", megabytes: 50 },
        { key: "nitro", label: "Nitro", note: "", megabytes: 500 },
        { key: "custom", label: "Custom size", note: "", megabytes: -1 },
        { key: "full", label: "Full quality", note: "A new clip in your library", megabytes: 0 }
    ]
    // The sizes as the list shows them: what each is for, and how the
    // clip would come out at it.
    readonly property var choices: presets.map(p => {
        const plan = describe(p)
        return { key: p.key, label: p.label, note: plan.text !== "" ? plan.text : p.note, bad: plan.bad, side: p.megabytes > 0 ? p.megabytes + " MB" : "" }
    })
    readonly property var plan: describe(chosen)
    function megabytes(preset) { return preset.megabytes < 0 ? customMegabytes : preset.megabytes }
    readonly property var chosen: presets.find(p => p.key === choice)

    function sizeLabel(bytes) { return (bytes / 1000000).toFixed(2) + " MB" }
    function describe(preset) {
        revision
        const plan = JSON.parse(Editor.plan(megabytes(preset)))
        if (plan.error) { return { bad: true, text: plan.error } }
        if (plan.width === undefined) { return { bad: false, text: "" } }
        const shape = (Theme.editorOptIn ? plan.width + " × " + plan.height : plan.height + "p") +
            " · " + Math.round(plan.fps) + " fps"
        if (plan.full) {
            const audio = panel.edit && panel.edit.gains.length ? "every audio track" : "video only"
            return { bad: false, text: shape + " · " + audio, audio: audio }
        }
        // Use the encoder plan, including zero-volume and silent sources.
        const audio = plan.audioKbps > 0 ? "mixed audio" : "video only"
        return { bad: false, text: shape + " · ~" + panel.sizeLabel(plan.bytes) + " · " + audio, audio: audio }
    }

    function start() {
        if (!exportEnabled) { return }
        startedWith = draft()
        result = null
        problem = ""
        progress = 0
        if (Editor.exportBusy()) {
            problem = "The last export is still stopping. Try again in a moment."
            return
        }
        // A name still being typed is the clip's name first.
        panel.renamed(name.text)
        running = true
        if (Theme.editorOptIn && visible) focusOptions()
        Editor.exportStart(megabytes(chosen))
    }

    Connections {
        target: Editor
        function onExportProgress(clip, fraction) { if (clip === panel.clipId) { panel.progress = fraction } }
        function onExportFinished(clip, path, bytes, error) {
            if (!panel.running || (clip !== panel.clipId && clip >= 0)) { return }
            panel.running = false
            if (Theme.editorOptIn && panel.visible) Qt.callLater(panel.focusOptions)
            if (error === "cancelled") { return }
            if (error !== "") { panel.problem = error; return }
            if (panel.startedWith !== panel.draft()) {
                panel.problem = "Saved an earlier edit. Export again to copy your latest changes."
                return
            }
            panel.result = { path: path, bytes: bytes, full: panel.choice === "full" }
            if (panel.choice !== "full") {
                if (panel.copyResult()) { panel.say("Exported and copied. Paste it into Discord.") }
            } else if (panel.checkOutput()) {
                panel.say("Saved as a new clip.")
            }
        }
    }

    // `--sizes` opens the list of sizes at once, for checking its look.
    Timer { interval: 600; running: panel.visible && Qt.application.arguments.indexOf("--sizes") >= 0; onTriggered: sizes.show() }

    // The editor is closing: an export nobody is waiting for is stopped.
    Component.onDestruction: if (running) { Editor.exportCancel() }

    readonly property int contentInset: Theme.editorOptIn ? 3 : 14
    implicitHeight: head.height + column.implicitHeight + 22

    PanelTitle { id: head; text: "Export"; implicitHeight: Theme.editorOptIn ? 0 : panel.forma ? 42 : 48; visible: !Theme.editorOptIn && !heading.painted }
    FormaSkin {
        id: heading
        anchors.leftMargin: 14
        anchors.rightMargin: 14
        anchors.topMargin: 10
        anchors.bottomMargin: panel.height - head.height
        active: panel.forma && !Theme.editorOptIn
        kind: "title"
    }

    Column {
        id: column
        x: panel.contentInset
        y: head.height + 10
        width: parent.width - 2*x
        spacing: Theme.editorOptIn ? 12 : 8

        Text {
            visible: Theme.editorOptIn
            text: "Clip name"
            color: Theme.textDim
            font.family: Theme.family
            font.pixelSize: 13
        }

        // The clip's name, here as well as over the picture: the exported
        // file is called this and nothing more.
        Field {
            id: name
            elideWhenIdle: Theme.editorOptIn
            forma: panel.forma
            width: parent.width
            height: panel.forma ? 34 : 30
            value: panel.title
            placeholder: "Name of the clip"
            enabled: !panel.running
            opacity: enabled ? 1 : 0.5
            onCommitted: text => panel.renamed(text)
            // Enter gives the keyboard back to the editor's shortcuts.
            onEntered: panel.entered()
        }

        Item {
            visible: panel.forma && !panel.running
            width: parent.width
            height: 36
            FormaSkin {
                id: modeFace
                active: panel.forma
                kind: "segment"
                model: ({index: panel.full ? 1 : 0})
                over: share.containsMouse ? 1 : quality.containsMouse ? 2 : 0
                down: share.pressed ? 1 : quality.pressed ? 2 : 0
            }
            component Mode: MouseArea {
                required property bool full
                function selectMode() { panel.choose(full ? "full" : panel.lastShare) }
                activeFocusOnTab: true
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                x: 5 + (full ? width : 0)
                y: 2
                width: (parent.width - 10) / 2
                height: parent.height - 4
                Accessible.role: Accessible.RadioButton
                Accessible.name: full ? "Full quality" : "Share file"
                Accessible.checkable: true
                Accessible.checked: panel.full === full
                Accessible.onPressAction: selectMode()
                onClicked: selectMode()
                Keys.onSpacePressed: selectMode()
                Keys.onReturnPressed: selectMode()
                Keys.onEnterPressed: selectMode()
                Keys.onLeftPressed: { share.forceActiveFocus(); share.selectMode() }
                Keys.onRightPressed: { quality.forceActiveFocus(); quality.selectMode() }
                FocusRing {}
            }
            Mode { id: share; full: false }
            Mode { id: quality; full: true }
        }

        Text {
            visible: Theme.editorOptIn && !panel.running && !panel.full
            text: "File size limit"
            color: Theme.textDim
            font.family: Theme.family
            font.pixelSize: 13
        }

        // Where it has to fit (and the size of one's own beside it), and
        // the button that does it, on one line.
        Row {
            visible: !panel.running
            width: parent.width
            spacing: 6
            Dropdown {
                id: sizes
                forma: panel.forma
                visible: !panel.forma || !panel.full
                width: parent.width - (Theme.editorOptIn ? 0 : go.width + 6) - (amountBox.visible ? amountBox.width + 6 : 0)
                height: panel.forma ? 34 : 30
                // The list is as wide as the panel, whatever is beside its line.
                listWidth: column.width
                options: panel.forma ? panel.choices.filter(o => o.key !== "full") : panel.choices
                value: panel.choice
                onChosen: key => panel.choose(key)
            }
            Item {
                visible: !Theme.editorOptIn && panel.forma && panel.full
                width: parent.width - go.width - 6
                height: 34
                FormaSkin {
                    active: parent.visible
                    kind: "summary"
                    model: ({label: "New library clip"})
                }
                Accessible.role: Accessible.StaticText
                Accessible.name: "New library clip"
            }
            Rectangle {
                id: amountBox
                visible: panel.choice === "custom"
                width: Theme.editorOptIn ? 94 : 64
                height: panel.forma ? 34 : 30
                radius: Theme.radius
                color: panel.forma ? "transparent" : Theme.surface
                border.width: panel.forma ? 0 : 1
                border.color: amount.activeFocus ? Theme.action : Theme.line
                FormaSkin {
                    active: panel.forma && amountBox.visible
                    kind: "field"
                    action: true
                    model: ({focus: amount.activeFocus, bad: !panel.validSize})
                }
                TextInput {
                    id: amount
                    activeFocusOnTab: true
                    onAccepted: if (Theme.editorOptIn) submit.forceActiveFocus(Qt.TabFocusReason)
                    Accessible.description: panel.validSize ? "1 to 4000 MB" : "Enter 1 to 4000 MB."
                    anchors.left: parent.left
                    anchors.leftMargin: 8
                    anchors.right: unit.left
                    anchors.verticalCenter: parent.verticalCenter
                    text: panel.customMegabytes
                    color: Theme.text
                    selectionColor: Theme.action
                    selectedTextColor: Theme.actionInk
                    selectByMouse: true
                    validator: RegularExpressionValidator { regularExpression: /[1-9][0-9]{0,2}|[1-3][0-9]{3}|4000/ }
                    font.family: Theme.family
                    font.pixelSize: Theme.small
                    Accessible.name: "Size in megabytes"
                    onTextEdited: {
                        const n = parseInt(text)
                        panel.invalidate()
                        if (acceptableInput) { panel.customMegabytes = n }
                    }
                }
                Text {
                    id: unit
                    anchors.right: parent.right
                    anchors.rightMargin: 7
                    anchors.verticalCenter: parent.verticalCenter
                    text: "MB"
                    color: Theme.textFaint
                    font.family: Theme.family
                    font.pixelSize: 11
                }
            }
            Btn {
                id: go
                visible: !Theme.editorOptIn
                forma: panel.forma
                implicitHeight: panel.forma ? 34 : 30
                primary: true
                icon: "export"
                text: panel.choice === "full" ? "Save" : "Export"
                tip: panel.choice === "full" ? "Save as a new clip in your library" : "Export and copy, ready to paste"
                enabled: panel.exportEnabled
                onClicked: panel.start()
            }
        }
        Text {
            visible: Theme.editorOptIn && !panel.running
            width: parent.width
            text: panel.full ? "Save a new MP4 in your library at the source resolution. Each audio track stays separate."
                : "Save the MP4 in Clip Exports and copy it to the clipboard."
            font.family: Theme.family
            font.pixelSize: 14
            color: Theme.text
            wrapMode: Text.WordWrap
        }
        // How the clip comes out at that size.
        Text {
            width: parent.width
            visible: text !== "" && !panel.running
            text: !panel.validSize ? "Enter 1 to 4000 MB."
                : panel.plan.text
            wrapMode: Text.WordWrap
            color: panel.plan.bad || !panel.validSize ? (panel.forma ? Theme.onWindow(Theme.record) : Theme.record) : panel.forma ? Theme.textDim : Theme.textFaint
            font.family: Theme.family
            font.pixelSize: Theme.small
        }

        Btn {
            id: submit
            objectName: "submitExport"
            visible: Theme.editorOptIn && !panel.running
            width: parent.width
            height: 38
            forma: visible
            primary: true
            icon: "export"
            text: panel.full ? "Save to library" : "Export and copy MP4"
            enabled: panel.exportEnabled
            onClicked: panel.start()
        }
        // Under way: how far it is, and the way out, on that same line.
        Item {
            visible: panel.running
            width: parent.width
            height: 30
            Rectangle {
                anchors.left: parent.left
                anchors.right: percent.left
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                height: panel.forma ? 7 : 4
                radius: 2
                FormaSkin {
                    active: (panel.forma || Theme.feedback) && panel.running
                    id: workingMark
                    kind: Theme.feedback ? "taskProgress" : "progress"
                    action: true
                    model: ({fraction: panel.progress})
                }
                color: Theme.line
                Rectangle {
                    visible: !workingMark.painted
                    width: parent.width * panel.progress
                    height: parent.height
                    radius: 2
                    color: Theme.action
                    Behavior on width { NumberAnimation { duration: 150 } }
                }
            }
            Text {
                id: percent
                anchors.right: cancel.left
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                width: 36
                horizontalAlignment: Text.AlignRight
                text: Math.round(panel.progress * 100) + "%"
                color: Theme.textDim
                font.family: Theme.monoFamily
                font.pixelSize: Theme.small
                font.features: { "tnum": 1 }
            }
            Btn { id: cancel; forma: panel.forma; destructive: panel.forma; anchors.right: parent.right; implicitHeight: 30; text: "Cancel"; onClicked: Editor.exportCancel() }
        }

        Text {
            visible: panel.problem !== ""
            leftPadding: Theme.feedback ? 32 : 0
            FormaSkin {
                anchors.fill: undefined
                width: 26
                height: 26
                id: failedMark
                active: Theme.feedback && panel.problem !== ""
                kind: "feedback"
                model: ({cue: "warning"})
            }
            width: parent.width
            wrapMode: Text.WordWrap
            text: panel.problem
            textFormat: Text.PlainText
            color: panel.forma ? Theme.onWindow(Theme.record) : Theme.record
            font.family: Theme.family
            font.pixelSize: Theme.small
        }

        Rectangle {
            visible: panel.result !== null
            width: parent.width
            height: done.implicitHeight + 28
            // The visitor has its own tiny canvas in the padding. Unload
            // on invalidation so a second successful export gets a fresh cue.
            Item {
                anchors.right: parent.right
                anchors.rightMargin: 20
                y: -12
                width: 36
                height: 22
                FormaSkin {
                    active: Theme.feedback && !Theme.quiet && panel.result !== null
                    kind: "saved"
                }
            }
            radius: panel.forma ? 14 : Theme.radius
            color: panel.forma ? Theme.step(0.045) : Theme.surface
            border.color: panel.forma ? "transparent" : Theme.line
            Column {
                id: done
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                anchors.margins: 14
                spacing: 10
                Row {
                    spacing: 8
                    Item {
                        visible: Theme.feedback
                        width: 26
                        height: 26
                        FormaSkin {
                            id: savedMark
                            active: Theme.feedback && panel.result !== null
                            kind: "feedback"
                            model: ({cue: "success"})
                        }
                    }
                    Icon { visible: !Theme.feedback; name: "check"; color: panel.forma ? Theme.goodWords : Theme.good; size: 18 }
                    Text {
                        id: resultLabel
                        anchors.verticalCenter: parent.verticalCenter
                        // The file stays here even when the clipboard changes.
                        text: panel.result ? (panel.result.full ? "Saved to your library" : "Export saved") + "  ·  " + panel.sizeLabel(panel.result.bytes) : ""
                        color: Theme.text
                        font.family: Theme.family
                        font.pixelSize: Theme.body
                        font.weight: Font.DemiBold
                    }
                }
                // The file itself, to drag into a chat or a folder.
                Rectangle {
                    id: chip
                    Accessible.name: "Drag exported file"
                    Accessible.role: Accessible.StaticText
                    width: parent.width
                    height: 40
                    radius: panel.forma ? 9 : Theme.radius
                    color: grab.containsMouse ? Theme.hover : Theme.raised
                    border.color: Theme.line
                    readonly property bool dragging: grab.drag.active
                    onDraggingChanged: chip.Drag.active = dragging && panel.checkOutput()
                    Drag.dragType: Drag.Automatic
                    Drag.supportedActions: Qt.CopyAction
                    Drag.mimeData: ({ "text/uri-list": panel.result ? Library.fileUrl(panel.result.path) + "\r\n" : "" })
                    Icon { id: chipIcon; x: 10; anchors.verticalCenter: parent.verticalCenter; name: "film"; pixel: panel.forma; size: 16 }
                    Text {
                        anchors.left: chipIcon.right
                        anchors.leftMargin: 8
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        // Either slash: Windows writes its paths with the other one.
                        text: panel.result ? panel.result.path.replace(/^.*[\\/]/, "") : ""
                        textFormat: Text.PlainText
                        elide: Text.ElideMiddle
                        color: Theme.textDim
                        font.family: Theme.family
                        font.pixelSize: Theme.small
                    }
                    MouseArea {
                        id: grab
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.OpenHandCursor
                        drag.target: dragGhost
                    }
                    Item { id: dragGhost }
                    Tip { shown: grab.containsMouse && !grab.pressed; text: "Drag this into Discord or a folder" }
                }
                Row {
                    spacing: 8
                    Btn {
                        id: copy
                        forma: panel.forma
                        implicitHeight: 32
                        icon: "copy"
                        text: panel.result?.full ? "Copy file" : "Copy again"
                        onClicked: if (panel.copyResult()) { panel.say("Copied.") }
                    }
                    Btn {
                        forma: panel.forma
                        implicitHeight: 32
                        icon: "folder"
                        text: "Show"
                        onClicked: if (panel.checkOutput()) Qt.openUrlExternally(Library.fileUrl(panel.result.path.replace(/[\\/][^\\/]*$/, "")))
                    }
                }
            }
        }
    }
}
