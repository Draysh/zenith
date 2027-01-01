import QtQuick

// A page's one fact in large letters, with the moon beside it.
Item {
    id: hero
    property string figure: ""
    property string words: ""
    // How much the page's news is good: the moon goes out when it is not.
    property real glow: 1
    implicitHeight: 236
    Column {
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - 250
        Text {
            x: -4
            width: parent.width
            text: hero.figure
            rightPadding: 16
            leftPadding: 4
            color: Theme.text
            font.family: Theme.editorial
            font.italic: true
            font.pixelSize: text.length > 11 ? 72 : 104
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: 40
            height: implicitHeight
            lineHeight: 0.92
            renderType: Text.NativeRendering
        }
        Text { width: parent.width; topPadding: 6; wrapMode: Text.WordWrap; text: hero.words; color: Theme.text; font.family: Theme.family; font.pixelSize: 18 }
    }
    MoonriseArt {
        kind: "moon"
        width: 380
        height: 380
        anchors.verticalCenter: parent.verticalCenter
        x: parent.width - 372
        opacity: 0.25 + 0.75 * hero.glow
        Behavior on opacity { NumberAnimation { duration: Theme.quiet ? 0 : 600 } }
    }
}
