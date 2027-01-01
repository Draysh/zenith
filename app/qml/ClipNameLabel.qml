import QtQuick

// A read-only presentation of an idle field. The TextInput always keeps
// the full filename for editing, accessibility, and export.
Item {
    id: label
    required property string title
    required property string game
    required property real savedAt
    required property font font
    property int elide: Text.ElideMiddle
    // Preview describes a recording source directly, without a filename suffix.
    property bool sourceOnly: false
    readonly property bool hasStamp: Theme.moonrise && savedAt > 0 &&
        (sourceOnly || automaticTitle(title, game)) && width > stamp.implicitWidth + 48

    // How wide the name and its date are side by side, where there is a date.
    function automaticTitle(title, game) {
        return game !== "" && title.startsWith(game + " ") &&
            /^\d{4}-\d{2}-\d{2} \d{2}-\d{2}-\d{2}( \(\d+\))?$/.test(title.slice(game.length + 1))
    }

    Text {
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(0, parent.width - (label.hasStamp ? stamp.width + 10 : 0))
        text: label.hasStamp ? label.game : label.title
        textFormat: Text.PlainText
        font: label.font
        rightPadding: label.font.italic ? Math.ceil(label.font.pixelSize * 0.15) : 0
        elide: label.hasStamp ? Text.ElideRight : label.elide
        color: Theme.text
        Accessible.ignored: true
    }
    Text {
        id: stamp
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        visible: label.hasStamp
        text: new Date(label.savedAt * 1000).toLocaleString(Theme.tongue, "d MMM · HH:mm")
        font.family: Theme.family
        font.pixelSize: 13
        color: Theme.textDim
        Accessible.ignored: true
    }
}
