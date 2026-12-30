import QtQuick

// Keep the full set of editing actions available even when the transport
// is too narrow for the additional frame and trim controls.
Sheet {
    id: commands
    required property var editor
    title: "Editor commands"
    cue: ""
    panelWidth: 492

    component Pair: Row { width: parent.width; spacing: 8 }
    component Action: Btn {
        width: (parent.width - 8)/2
        forma: commands.open
        command: true
        required property string label
        text: !Theme.moonrise && shortcutLabel ? label + "   " + shortcutLabel : label
        signal run()
        onClicked: { commands.close(); run() }
    }
    Pair {
        Action { icon: "prevFrame"; label: "Frame back"; shortcutLabel: "←"; onRun: { editor.stepFrame(-1) } }
        Action { icon: "nextFrame"; label: "Frame ahead"; shortcutLabel: "→"; onRun: { editor.stepFrame(1) } }
    }
    Pair {
        Action { icon: "first"; label: "Beginning"; shortcutLabel: "Home"; onRun: editor.go(editor.edit.segments[0].start, true) }
        Action {
            icon: "last"; label: "Last frame"; shortcutLabel: "End"
            onRun: {
                const cuts = editor.edit.segments
                editor.videoItem.paused = true
                editor.go(Math.max(0, cuts[cuts.length - 1].end - editor.frame), true)
            }
        }
    }
    Pair {
        Action { icon: "startHere"; label: "Trim start"; shortcutLabel: "Q"; onRun: editor.trimHere(true) }
        Action { icon: "endHere"; label: "Trim end"; shortcutLabel: "W"; onRun: editor.trimHere(false) }
    }
    Pair {
        Action { icon: "split"; label: "Split"; shortcutLabel: "S"; onRun: editor.splitHere() }
        Action { icon: "trash"; label: editor.removeLabel; shortcutLabel: "Del"; enabled: editor.edit.segments.length > 1 && editor.removalIndex >= 0; onRun: editor.removeSelected() }
    }
    Pair {
        Action { icon: "tracks"; label: editor.mixing ? "Return to editor" : "Mixer"; shortcutLabel: "M"; onRun: editor.mix() }
        Action { icon: "cinema"; label: "Cinema"; shortcutLabel: "C"; onRun: editor.toggleCinema() }
    }
    Pair {
        Action { icon: "camera"; label: "Save frame"; enabled: !editor.unavailable; onRun: editor.saveFrame() }
        Action { icon: "settings"; label: "Export settings"; shortcutLabel: "Ctrl+E"; onRun: editor.showExport() }
    }
    Pair {
        Action { icon: "restart"; label: "Play edit"; shortcutLabel: "Enter"; onRun: editor.playResult() }
        Action { icon: "grid"; label: "Preview tools"; shortcutLabel: "V"; onRun: { if (editor.mixing) editor.mix(); editor.inspector.selectTab(2) } }
    }
    actions: Btn { text: "Close"; forma: commands.open; onClicked: commands.close() }
}
