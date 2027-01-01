import QtQuick
import Zenith

// What is seen and heard as a clip is saved, over the game it was saved in.
Item {
    id: hero
    property bool sound: true
    property bool notification: true
    property string lengthWords: ""
    implicitHeight: Math.min(330, width * 0.42)
    property string picture: ""
    property var clip: null
    Component.onCompleted: look()
    // The library may still be read as the settings open.
    Connections { target: Library; function onRescanFinished() { if (!hero.clip) { hero.look() } } }
    function look() {
        const sessions = JSON.parse(Library.sessions())
        if (!sessions.length) { return }
        clip = sessions[0].clips[sessions[0].clips.length - 1]
        picture = Media.still(clip.path, clip.seconds)
    }
    Connections {
        target: Media
        function onStillReady(path, file) { if (hero.clip && hero.clip.path === path) { hero.picture = file } }
    }
    onSoundChanged: if (sound && !Theme.quiet) { ring.restart() }
    Rectangle {
        anchors.fill: parent
        color: Theme.surface
        clip: true
        MoonriseArt { visible: !hero.picture; anchors.fill: parent; kind: "satin"; ground: Theme.surface }
        Image { anchors.fill: parent; source: hero.picture ? Library.fileUrl(hero.picture) : ""; asynchronous: true; fillMode: Image.PreserveAspectCrop; sourceSize.width: 1400 }
        Rectangle { anchors.fill: parent; color: "#40000000" }
        Rectangle {
            id: note
            width: 340
            height: 86
            radius: 12
            color: "#F0131213"
            anchors.right: parent.right
            anchors.rightMargin: hero.notification ? 22 : -width - 10
            y: 22
            Behavior on anchors.rightMargin { NumberAnimation { duration: Theme.quiet ? 0 : 420; easing.type: Easing.OutCubic } }
            Logo { x: 20; size: 34; anchors.verticalCenter: parent.verticalCenter }
            Column {
                x: 72
                anchors.verticalCenter: parent.verticalCenter
                spacing: 3
                Text { text: "Clip saved"; color: "#FFFAF3"; font.family: Theme.family; font.pixelSize: 17; font.weight: Font.DemiBold }
                Text { width: 250; elide: Text.ElideRight; text: (hero.clip ? hero.clip.game + ", " : "") + hero.lengthWords; color: "#C9C5C0"; font.family: Theme.family; font.pixelSize: 15 }
            }
        }
        // The sound, going out from the corner it is heard from.
        Item {
            id: bell
            x: 56
            y: parent.height - 56
            property real t: 1
            NumberAnimation { id: ring; target: bell; property: "t"; from: 0; to: 1; duration: 900; easing.type: Easing.OutCubic }
            Repeater {
                model: 3
                Rectangle {
                    required property int index
                    readonly property real r: 30 + (index + 1) * 20 * bell.t
                    visible: hero.sound
                    x: -r; y: -r; width: 2 * r; height: 2 * r; radius: r
                    color: "transparent"
                    border.width: 2
                    border.color: Qt.alpha("#FFFAF3", 0.6 - index * 0.17)
                }
            }
            Rectangle { x: -28; y: -28; width: 56; height: 56; radius: 28; color: hero.sound ? "#FFFAF3" : "#F0131213" }
            Icon { anchors.centerIn: parent; name: hero.sound ? "volume" : "mute"; size: 24; color: hero.sound ? "#050506" : "#C9C5C0" }
        }
    }
}
