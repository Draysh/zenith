import QtQuick

// The clip key, as the keys to press.
Item {
    id: hero
    property string combination: "Alt+F9"
    readonly property var keys: combination.split("+").filter(k => k !== "")
    readonly property real unit: Math.min(148, (width - (keys.length - 1) * 40) / Math.max(1.6, keys.length * 1.25))
    implicitHeight: unit + 34
    Row {
        spacing: 14
        Repeater {
            model: hero.keys
            Row {
                id: one
                required property string modelData
                required property int index
                spacing: 14
                Text { visible: one.index > 0; anchors.verticalCenter: parent.verticalCenter; text: "+"; color: Theme.textDim; font.family: Theme.family; font.pixelSize: 30 }
                Item {
                    id: cap
                    readonly property bool main: one.index === hero.keys.length - 1
                    width: Math.max(hero.unit, legend.implicitWidth + 44)
                    height: hero.unit + 10
                    // The side of the key, then its top, which goes down
                    // under the pointer.
                    Rectangle { y: 10; width: parent.width; height: hero.unit; radius: 16; color: cap.main ? Qt.darker(Theme.accent, 2.2) : Theme.step(0.07) }
                    Rectangle {
                        y: touch.hovered && !Theme.quiet ? 7 : 0
                        Behavior on y { NumberAnimation { duration: touch.hovered ? 90 : 220; easing.type: Easing.OutCubic } }
                        width: parent.width
                        height: hero.unit
                        radius: 16
                        color: cap.main ? Theme.accent : Theme.raised
                        Text {
                            id: legend
                            anchors.centerIn: parent
                            text: one.modelData
                            color: cap.main ? Theme.accentInk : Theme.text
                            font.family: Theme.family
                            font.pixelSize: Math.round(hero.unit * (one.modelData.length > 5 ? 0.2 : 0.3))
                            font.weight: Font.DemiBold
                        }
                    }
                    HoverHandler { id: touch }
                }
            }
        }
    }
}
