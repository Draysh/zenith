import QtQuick
import Zenith

// One snapshot per page. A changed value is saved only against the
// configuration this page started with or last successfully saved.
Sheet {
    id: draft
    signal say(string message)
    signal leave()
    property string reviewed: Settings.load()
    property var cfg: JSON.parse(reviewed)
    property bool conflict: false
    property bool saveFailed: false

    function set(section, key, value) {
        // Showing a conflict steals focus from the previous text field.
        // Its editingFinished must not resubmit stale text against the new snapshot.
        if (conflict) return
        const next = JSON.parse(JSON.stringify(cfg))
        next[section][key] = value
        cfg = next
        saver.restart()
    }
    function replace(saved) {
        reviewed = JSON.stringify(saved)
        cfg = saved
        saveFailed = false
    }
    function discard() {
        saver.stop()
        replace(JSON.parse(Settings.load()))
        close()
    }
    function accept(result) {
        if (result.conflict) {
            saver.stop()
            conflict = true
            replace(result.conflict)
            show()
            return false
        }
        if (result.error) {
            say(result.error)
            return false
        }
        replace(result)
        return true
    }
    function save() {
        saver.stop()
        const result = JSON.parse(Settings.save(reviewed, JSON.stringify(cfg)))
        saveFailed = !!result.error
        return accept(result)
    }
    function flush() {
        if (conflict) { return false }
        if ((saver.running || saveFailed) && !save()) {
            if (saveFailed) { show() }
            return false
        }
        return true
    }
    function allowRecording() {
        return flush() && accept(JSON.parse(Settings.welcomeDone(reviewed)))
    }
    Timer { id: saver; interval: 500; onTriggered: draft.save() }
    onClosed: conflict = false
    title: conflict ? "Settings changed elsewhere" : "Unsaved settings"
    Text {
        width: parent.width
        wrapMode: Text.Wrap
        color: Theme.text
        text: draft.conflict
            ? "The latest settings have been loaded. Review the recording and microphone choices, then repeat any changes you still want."
            : "The last changes could not be saved. Stay to correct them, or leave with your last saved settings."
    }
    actions: Row {
        spacing: 12
        Btn { text: draft.conflict ? "Review settings" : "Stay"; primary: true; onClicked: draft.close() }
        Btn {
            visible: !draft.conflict
            text: "Discard and leave"
            onClicked: { draft.discard(); draft.leave() }
        }
    }
}
