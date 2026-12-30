import QtQuick
import Zenith

// What a clip is called and how it is found again: its name (and, when
// asked, its file's), its tags and its notes. Opened for several clips at
// once it only adds tags, to all of them.
Sheet {
    id: sheet
    // The clips it is for: one, or the ones picked.
    property var clips: []
    readonly property var one: clips.length === 1 ? clips[0] : null
    // The tags most used, to pick from instead of typing.
    property var known: []
    function actionsInBounds() {
        const pos = keep.mapToItem(sheet, 0, 0)
        return keep.visible && pos.x >= 0 && pos.x + keep.width <= sheet.width
            && pos.y >= 0 && pos.y + keep.height <= sheet.height
    }
    property bool withFile: false
    property string original: ""
    // Something was kept; `problem` is what went wrong, or empty.
    signal saved(string problem)

    cue: Theme.editorOptIn ? "" : "question"
    title: one ? "Name, tags and notes" : "Tag " + clips.length + " clips"

    function edit(list) {
        clips = list
        original = one ? JSON.stringify(one) : ""
        known = JSON.parse(Library.tags()).slice(0, 14)
        withFile = false
        name.put(one ? one.title : "")
        tags.put(one ? one.tags.join(", ") : "")
        notes.text = one ? one.notes : ""
        show()
        if (one) { name.edit() } else { tags.edit() }
    }

    // The tags in the field, tidied as the library will keep them.
    function typed() {
        return tags.text.split(/[,#\n]/).map(t => t.trim().replace(/\s+/g, " ").toLowerCase()).filter(t => t !== "")
    }
    function toggle(tag) {
        const now = typed()
        const at = now.indexOf(tag)
        if (at >= 0) { now.splice(at, 1) } else { now.push(tag) }
        tags.put(now.join(", "))
    }

    function restore() {
        if (!one?.previous || !restoreButton.enabled) { return }
        const problem = Library.restorePrevious(one.id, one.previous)
        if (!problem) { open = false }
        saved(problem)
    }

    readonly property bool canSave: !Theme.editorOptIn || !!one || typed().length > 0
    function save() {
        if (!canSave) return
        const problem = one
            ? Library.setDetails(original, name.text.trim(), tags.text, notes.text, withFile)
            : Library.addTags(JSON.stringify(clips.map(c => c.id)), tags.text)
        if (!problem) { open = false }
        saved(problem)
    }

    component Label: Text {
        color: Theme.editorOptIn ? Theme.textDim : Theme.textFaint
        font.family: Theme.monoFamily
        font.weight: Theme.editorOptIn ? Font.DemiBold : Font.Normal
        font.pixelSize: Theme.editorOptIn ? 13 : 11
        font.letterSpacing: Theme.editorOptIn ? 0 : 1.6
        font.capitalization: Theme.editorOptIn ? Font.MixedCase : Font.AllUppercase
    }
    component Line: Field {
        width: parent.width
        elideWhenIdle: Theme.editorOptIn
        // What is typed is what is kept, also once the field is left.
        function put(words) { value = words; text = words }
        onCommitted: words => value = words
        onEntered: sheet.save()
    }

    Column {
        visible: !!sheet.one?.previous
        width: parent.width
        spacing: 6
        BodyText {
            width: parent.width
            text: "The file date changed. Previous edits and details are available. Restore them only if this is the same recording. Check any cuts and muted tracks before sharing."
        }
        Btn {
            id: restoreButton
            text: "Restore previous edits and details"
            enabled: !!sheet.one && name.text === sheet.one.title && tags.text === sheet.one.tags.join(", ")
                     && notes.text === sheet.one.notes && !sheet.withFile
            onClicked: sheet.restore()
        }
    }

    Column {
        visible: sheet.one !== null
        width: parent.width
        spacing: 6
        Label { text: "Name" }
        Line { id: name; placeholder: "The file's name" }
        Item {
            width: parent.width
            height: Theme.editorOptIn ? 34 : 30
            Toggle {
                id: fileToggle
                visible: !Theme.editorOptIn
                anchors.verticalCenter: parent.verticalCenter
                on: sheet.withFile
                onToggled: on => sheet.withFile = on
                Accessible.name: "Rename the file too"
            }
            Item {
                id: rename
                visible: Theme.editorOptIn
                height: parent.height
                width: parent.width
                activeFocusOnTab: true
                Accessible.role: Accessible.CheckBox
                Accessible.name: "Rename the file too"
                Accessible.checkable: true
                Accessible.checked: sheet.withFile
                function toggle() { sheet.withFile = !sheet.withFile }
                Accessible.onToggleAction: toggle()
                Accessible.onPressAction: toggle()
                Keys.onPressed: event => {
                    if (event.key !== Qt.Key_Space && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter) return
                    event.accepted = true
                    if (!event.isAutoRepeat) toggle()
                }
                FormaCheck {
                    id: check
                    anchors.verticalCenter: parent.verticalCenter
                    checked: sheet.withFile
                    hovered: hover.containsMouse || rename.activeFocus
                    pressed: hover.pressed
                }
                Text {
                    anchors.left: check.right
                    anchors.leftMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Rename the file too"
                    color: hover.containsMouse || sheet.withFile ? Theme.text : Theme.textDim
                    font.family: Theme.family
                    font.pixelSize: Theme.body
                }
                MouseArea {
                    id: hover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: rename.toggle()
                }
                FocusRing { anchors.margins: 0 }
            }
            Text {
                visible: fileToggle.visible
                anchors.left: fileToggle.right
                anchors.leftMargin: 10
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                elide: Text.ElideRight
                text: sheet.withFile ? "The file in the clip folder gets this name" : "Rename the file too"
                color: sheet.withFile ? Theme.text : Theme.textDim
                font.family: Theme.family
                font.pixelSize: Theme.body
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: sheet.withFile = !sheet.withFile }
            }
        }
    }

    Column {
        width: parent.width
        spacing: 6
        Label { text: sheet.one ? "Tags" : "Tags to add" }
        Line { id: tags; placeholder: "ace, clutch, funny" }
        Flow {
            width: parent.width
            spacing: 6
            topPadding: 2
            visible: !Theme.editorOptIn || sheet.known.length > 0
            Repeater {
                model: sheet.known
                Rectangle {
                    id: chip
                    required property var modelData
                    readonly property bool on: sheet.typed().indexOf(modelData.tag) >= 0
                    width: Math.min(parent.width, chipText.implicitWidth + 16)
                    height: Theme.editorOptIn ? 28 : 24
                    radius: Theme.editorOptIn ? 8 : 2
                    color: Theme.moonrise ? Theme.raised : on ? Theme.accent : chipArea.containsMouse ? Theme.hover : Theme.raised
                    border.color: Theme.editorOptIn && !Theme.moonrise && !on ? Theme.line : "transparent"
                    activeFocusOnTab: true
                    Keys.onPressed: event => {
                        if (event.key === Qt.Key_Space || (Theme.editorOptIn && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter))) { if (!event.isAutoRepeat) sheet.toggle(modelData.tag); event.accepted = true }
                    }
                    Accessible.role: Accessible.CheckBox
                    Accessible.name: modelData.tag
                    Accessible.checkable: true
                    Accessible.checked: on
                    Accessible.onToggleAction: sheet.toggle(modelData.tag)
                    Accessible.onPressAction: sheet.toggle(modelData.tag)
                    MoonriseSelection {
                        id: selection
                        anchors.fill: parent
                        visible: Theme.moonrise
                        selected: chip.on
                        hovered: chipArea.containsMouse
                        reducedMotion: Theme.quiet
                        ink: Theme.text
                        paper: Theme.bg
                        accent: Theme.accent
                    }
                    Text {
                        id: chipText
                        width: parent.width - 16
                        elide: Text.ElideRight
                        anchors.centerIn: parent
                        textFormat: Text.PlainText
                        horizontalAlignment: Text.AlignHCenter
                        text: "#" + chip.modelData.tag
                        color: Theme.moonrise && chip.on ? selection.labelColor : chip.on ? Theme.accentInk : Theme.textDim
                        font.family: Theme.monoFamily
                        font.pixelSize: Theme.editorOptIn ? 13 : 11
                        font.letterSpacing: Theme.editorOptIn ? 0 : 0.6
                    }
                    MouseArea {
                        id: chipArea
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: sheet.toggle(chip.modelData.tag)
                    }
                    FocusRing {}
                }
            }
        }
    }

    Column {
        visible: sheet.one !== null
        width: parent.width
        spacing: 6
        Label { text: "Notes" }
        Rectangle {
            width: parent.width
            height: 92
            radius: Theme.radius
            color: well.painted ? "transparent" : Theme.surface
            FormaSkin {
                id: well
                active: Theme.editorOptIn && sheet.open
                kind: "field"
                model: ({ focus: notes.activeFocus })
            }
            border.color: well.painted ? "transparent" : notes.activeFocus ? Theme.action : Theme.line
            Behavior on border.color { ColorAnimation { duration: Theme.quick } }
            Flickable {
                id: notesView
                anchors.fill: parent
                anchors.margins: 10
                contentHeight: notes.implicitHeight
                clip: true
                TextEdit {
                    id: notes
                    width: notesView.width
                    height: Math.max(notesView.height, implicitHeight)
                    wrapMode: TextEdit.Wrap
                    color: Theme.text
                    selectionColor: Theme.action
                    selectedTextColor: Theme.actionInk
                    selectByMouse: true
                    activeFocusOnTab: true
                    // Tab moves on to the buttons; it is not written.
                    KeyNavigation.priority: KeyNavigation.BeforeItem
                    KeyNavigation.tab: keep
                    font.family: Theme.family
                    font.pixelSize: Theme.body
                    Accessible.name: "Notes"
                    onCursorRectangleChanged: {
                        if (cursorRectangle.y < notesView.contentY) { notesView.contentY = cursorRectangle.y }
                        else if (cursorRectangle.y + cursorRectangle.height > notesView.contentY + notesView.height) {
                            notesView.contentY = cursorRectangle.y + cursorRectangle.height - notesView.height
                        }
                    }
                    Text {
                        visible: notes.text === "" && !notes.activeFocus
                        text: "What happened, who was there"
                        color: Theme.textFaint
                        font: notes.font
                    }
                }
            }
        }
    }

    actions: Row {
        anchors.right: parent.right
        spacing: 10
        Btn { text: "Cancel"; onClicked: sheet.close() }
        Btn { id: keep; enabled: sheet.canSave; primary: true; text: sheet.one ? "Save" : "Add tags"; onClicked: sheet.save() }
    }
}
