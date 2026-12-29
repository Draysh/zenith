import QtQuick

// A line of text to type in. `value` is what is kept; `committed` when
// Enter is pressed or the field is left. While it is being typed in, a
// change to `value` (the settings being saved and read back) does not
// replace what is there.
Rectangle {
    id: field
    property bool forma: Theme.liquid
    property string value: ""
    property alias text: input.text
    property string fieldName: placeholder
    property string placeholder: ""
    property bool elideWhenIdle: false
    readonly property bool editing: input.activeFocus
    readonly property bool truncated: input.contentWidth > input.width
    signal committed(string text)
    // Enter was pressed in it (after `committed`).
    signal entered()

    implicitWidth: 300
    implicitHeight: 36
    radius: Theme.radius
    color: paint.painted ? "transparent" : Theme.surface
    border.color: paint.painted ? "transparent" : input.activeFocus ? Theme.action : Theme.line
    Behavior on border.color { ColorAnimation { duration: Theme.quick } }

    // Put the keyboard in it, with what is there picked out to type over.
    function edit() { input.forceActiveFocus(); input.selectAll() }

    onValueChanged: if (!input.activeFocus) { input.text = value }
    Component.onCompleted: input.text = value

    FormaSkin {
        id: paint
        active: field.forma
        kind: "field"
        action: true
        model: ({focus: input.activeFocus})
    }
    Text {
        anchors.fill: input
        visible: field.elideWhenIdle && !field.editing && field.truncated
        text: input.text
        font: input.font
        textFormat: Text.PlainText
        color: Theme.text
        elide: Text.ElideMiddle
        verticalAlignment: Text.AlignVCenter
        Accessible.ignored: true
    }

    TextInput {
        id: input
        activeFocusOnTab: field.forma
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        verticalAlignment: TextInput.AlignVCenter
        color: field.elideWhenIdle && !activeFocus && field.truncated ? "transparent" : Theme.text
        selectionColor: Theme.action
        selectedTextColor: Theme.actionInk
        selectByMouse: true
        clip: true
        font.family: Theme.family
        font.pixelSize: Theme.body
        Accessible.name: field.fieldName
        onAccepted: field.entered()
        onEditingFinished: {
            field.committed(text)
            // Left the field: show what was kept (a refused value goes back).
            if (!activeFocus) { text = field.value }
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            visible: input.text === "" && !input.activeFocus
            text: field.placeholder
            color: Theme.textFaint
            font: input.font
        }
    }
}
