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
        signal run()
        onClicked: { commands.close(); run() }
    }
    Pair {
        Action { icon: "left"; text: "Frame back   ←"; onRun: { editor.videoItem.paused = true; editor.videoItem.step(-1) } }
        Action { icon: "right"; text: "Frame ahead   →"; onRun: { editor.videoItem.paused = true; editor.videoItem.step(1) } }
    }
    Pair {
        Action { icon: "first"; text: "Beginning   Home"; onRun: editor.go(editor.edit.segments[0].start, true) }
        Action {
            icon: "last"; text: "Last frame   End"
            onRun: {
                const cuts = editor.edit.segments
                editor.videoItem.paused = true
                editor.go(Math.max(0, cuts[cuts.length - 1].end - editor.frame), true)
            }
        }
    }
    Pair {
        Action { icon: "startHere"; text: "Trim start   Q"; onRun: editor.trimHere(true) }
        Action { icon: "endHere"; text: "Trim end   W"; onRun: editor.trimHere(false) }
    }
    Pair {
        Action { icon: "split"; text: "Split   S"; onRun: editor.splitHere() }
        Action { icon: "trash"; text: "Remove part   Del"; enabled: editor.edit.segments.length > 1; onRun: editor.removeSelected() }
    }
    Pair {
        Action { icon: "tracks"; text: editor.mixing ? "Return to editor   M" : "Mixer   M"; onRun: editor.mix() }
        Action { icon: "cinema"; text: "Cinema   C"; onRun: editor.toggleCinema() }
    }
    Pair {
        Action { icon: "camera"; text: "Save frame"; enabled: !editor.unavailable; onRun: editor.saveFrame() }
        Action { icon: "settings"; text: "Export settings   Ctrl+E"; onRun: editor.showExport() }
    }
    Pair {
        Action { icon: "restart"; text: "Play edit   Enter"; onRun: editor.playResult() }
        Action { icon: "grid"; text: "Preview tools   V"; onRun: { if (editor.mixing) editor.mix(); editor.inspector.selectTab(2) } }
    }
    actions: Btn { text: "Close"; forma: commands.open; onClicked: commands.close() }
}
