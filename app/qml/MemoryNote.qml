import QtQuick

// Said when the clip kept ready would take much of the computer's memory,
// with the length that would not.
Item {
    id: note
    property var estimate: ({})
    property string length: ""
    property string suggestion: ""
    // AV1 is there to be chosen in place of H.264.
    property bool smaller: false
    signal shorten()
    readonly property bool tight: (estimate.fits || 0) > 0
    visible: tight
    width: parent ? parent.width : 0
    implicitHeight: box.height + 16
    Rectangle {
        id: box
        x: 18
        width: parent.width - 36
        height: Math.max(words.implicitHeight + 28, 62)
        radius: Theme.radius
        color: Theme.warningSurface
        border.color: Theme.warningEdge
        BodyText {
            id: words
            anchors.left: parent.left
            anchors.leftMargin: 16
            anchors.right: action.left
            anchors.rightMargin: 16
            anchors.verticalCenter: parent.verticalCenter
            text: "Keeping " + note.length + " ready uses about " + Theme.size((note.estimate.megabytes || 0) * 1024 * 1024) + " of your "
                + Math.round((note.estimate.memory || 0) / 1024) + " GB of memory. Games that need a lot of it may stutter."
                + (note.smaller ? " AV1 would use a quarter less." : "")
            color: Theme.warningInk
        }
        Btn {
            id: action
            editorial: Theme.moonrise
            // Room for the arrow this face adds.
            width: implicitWidth + (editorial ? 48 : 0)
            primary: Theme.moonrise
            anchors.right: parent.right
            anchors.rightMargin: 14
            anchors.verticalCenter: parent.verticalCenter
            text: "Shorten clips to " + note.suggestion
            onClicked: note.shorten()
        }
    }
}
