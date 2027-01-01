import QtQuick
import Zenith

// The window in the colours being chosen, and whole themes to begin from.
// Any of them can be changed colour by colour in the rows below.
Item {
    id: hero
    // The colours kept now: { accent, action, background, line }, "" for
    // Zenith's own.
    property var palette: ({})
    signal chosen(var palette)
    // One of the four colours is to be mixed by hand.
    signal mix(string key)

    readonly property var themes: [
        { name: "Moonrise", accent: "", background: "" },
        { name: "Ice", accent: "#22BFFF", background: "#04080D" },
        { name: "Iris", accent: "#9683FF", background: "#08060F" },
        { name: "Mint", accent: "#00E597", background: "#040A08" },
        { name: "Peach", accent: "#FF812E", background: "#0C0705" },
        { name: "Rose", accent: "#FF4595", background: "#0D060A" },
        { name: "Lime", accent: "#BCF424", background: "#080A04" },
        { name: "Silver", accent: "#F4F4F4", background: "#0B0B0D" },
        { name: "Linen", accent: "#CE0036", background: "#F5F1E8" },
        { name: "Daylight", accent: "#006CB0", background: "#F5F5FA" }
    ]
    function wears(theme) {
        return (palette.accent || "") === theme.accent && (palette.background || "") === theme.background && !palette.action && !palette.line
    }
    function shuffle() {
        const hue = Math.random()
        const hex = c => c.toString().slice(-6).toUpperCase()
        const light = Math.random() < 0.2
        chosen({
            accent: "#" + hex(Qt.hsva(hue, 0.7 + Math.random() * 0.3, light ? 0.72 : 1, 1)),
            background: "#" + hex(light ? Qt.hsva(hue, 0.05, 0.97, 1) : Qt.hsva((hue + 0.04) % 1, 0.5, 0.05, 1)),
            action: "", line: ""
        })
    }
    implicitHeight: preview.height + 14 + mixes.height + 34 + picks.implicitHeight

    // ---- The window, small -----------------------------------------------------
    Rectangle {
        id: preview
        width: parent.width
        height: Math.round(Math.min(380, width * 0.44))
        color: Theme.bg
        border.color: Theme.line
        clip: true
        Accessible.role: Accessible.Graphic
        Accessible.name: "Preview of your colours"
        MoonriseArt { kind: "moon"; width: parent.height * 1.16; height: width; x: parent.width * 0.58; y: -height * 0.17 }
        MoonriseArt { kind: "satin"; anchors.fill: parent; anchors.margins: 1 }
        Row {
            x: 22; y: 16
            spacing: 9
            Logo { size: 18; anchors.verticalCenter: parent.verticalCenter }
            Text { text: "Zenith"; color: Theme.text; font.family: Theme.titleFamily; font.pixelSize: 15; font.weight: Font.DemiBold }
        }
        Column {
            x: 22
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 22
            spacing: 4
            Text { text: "Last session"; color: Theme.accentWords; font.family: Theme.family; font.pixelSize: 13; font.weight: Font.DemiBold }
            Text {
                x: -6
                text: "Tonight"
                rightPadding: 12
                color: Theme.text
                font.family: Theme.editorial
                font.italic: true
                font.pixelSize: Math.round(preview.height * 0.27)
                lineHeight: 0.86
                renderType: Text.NativeRendering
            }
            Item { width: 1; height: 6 }
            Row {
                spacing: 14
                Rectangle { width: 96; height: 36; color: Theme.text; Text { anchors.centerIn: parent; text: "Recap"; color: Theme.bg; font.family: Theme.family; font.pixelSize: 15; font.weight: Font.DemiBold } }
                // A switch and a slider: what the controls' own colour is for.
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 46; height: 26; radius: 13; color: Theme.action
                    Rectangle { x: 23; y: 3; width: 20; height: 20; radius: 10; color: Theme.text }
                }
                Item {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 110; height: 16
                    Rectangle { y: 7; width: parent.width; height: 2; color: Theme.line }
                    Rectangle { y: 7; width: 66; height: 2; color: Theme.text }
                    Rectangle { x: 58; width: 16; height: 16; radius: 8; color: Theme.text }
                }
            }
        }
    }

    // ---- The four colours it is made of --------------------------------------------
    Row {
        id: mixes
        anchors.top: preview.bottom
        anchors.topMargin: 14
        width: parent.width
        spacing: 14
        Repeater {
            model: [
                { key: "accent", label: "Highlight", colour: Theme.accent },
                { key: "action", label: "Controls", colour: Theme.action },
                { key: "background", label: "Background", colour: Theme.bg },
                { key: "line", label: "Lines", colour: Theme.line }
            ]
            KeyButton {
                id: pot
                required property var modelData
                width: (mixes.width - 42) / 4
                height: 92
                radius: 0
                color: modelData.colour
                border.color: Theme.step(0.24)
                // Dark words on a light colour, and light ones on a dark.
                readonly property color ink: 0.2126 * color.r ** 2.2 + 0.7152 * color.g ** 2.2 + 0.0722 * color.b ** 2.2 > 0.18 ? "#050506" : "#FFFAF3"
                onKeyActivated: hero.mix(modelData.key)
                Accessible.role: Accessible.Button
                Accessible.name: "Mix the " + modelData.label.toLowerCase() + " colour"
                Accessible.onPressAction: hero.mix(modelData.key)
                Text { x: 16; y: 14; width: parent.width - 52; elide: Text.ElideRight; text: pot.modelData.label; color: pot.ink; font.family: Theme.family; font.pixelSize: 16; font.weight: Font.DemiBold }
                Text { x: 16; anchors.bottom: parent.bottom; anchors.bottomMargin: 13; text: pot.color.toString().slice(-6).toUpperCase(); color: pot.ink; font.family: Theme.family; font.pixelSize: 15; font.features: { "tnum": 1 } }
                Icon { anchors.right: parent.right; anchors.rightMargin: 14; y: 14; name: "edit"; size: 18; color: pot.ink; opacity: over.containsMouse || pot.activeFocus ? 1 : 0.6 }
                MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: hero.mix(pot.modelData.key) }
                FocusRing {}
            }
        }
    }

    // ---- Themes ------------------------------------------------------------------
    Flow {
        id: picks
        anchors.top: mixes.bottom
        anchors.topMargin: 34
        width: parent.width
        spacing: 14
        readonly property int across: Math.max(3, Math.min(6, Math.floor((width + 14) / 170)))
        readonly property real cardWidth: Math.floor((width - 14 * (across - 1)) / across)
        Repeater {
            model: hero.themes.concat([{ name: "Surprise me", shuffle: true, accent: "", background: "" }])
            KeyButton {
                id: pick
                required property var modelData
                readonly property bool on: !modelData.shuffle && hero.wears(modelData)
                readonly property color paper: modelData.background || Theme.bgDefault
                width: picks.cardWidth
                height: Math.round(width * 0.62) + 32
                color: "transparent"
                radius: 0
                function press() { if (modelData.shuffle) { hero.shuffle() } else { hero.chosen({ accent: modelData.accent, background: modelData.background, action: "", line: "" }) } }
                onKeyActivated: press()
                Accessible.role: modelData.shuffle ? Accessible.Button : Accessible.RadioButton
                Accessible.name: modelData.name
                Accessible.checkable: !modelData.shuffle
                Accessible.checked: on
                Accessible.onPressAction: press()
                Rectangle {
                    id: face
                    width: parent.width
                    height: parent.height - 32
                    color: pick.modelData.shuffle ? Theme.surface : pick.paper
                    clip: true
                    MoonriseArt {
                        visible: !pick.modelData.shuffle
                        kind: "moon"; tint: pick.modelData.accent || Theme.accentDefault; ground: pick.paper
                        width: parent.height * 1.25; height: width
                        x: parent.width * 0.44; y: -height * 0.16
                    }
                    MoonriseArt {
                        visible: !pick.modelData.shuffle
                        kind: "satin"; tint: pick.modelData.accent || Theme.accentDefault; ground: pick.paper
                        width: parent.width * 1.3; height: parent.height
                        x: parent.width - width
                    }
                    Row {
                        visible: !!pick.modelData.shuffle
                        anchors.centerIn: parent
                        spacing: 7
                        Repeater {
                            model: ["#FF1744", "#FF812E", "#BCF424", "#22BFFF", "#9683FF"]
                            Rectangle { required property string modelData; width: 16; height: 16; radius: 8; color: modelData }
                        }
                    }
                    Rectangle {
                        anchors.fill: parent
                        color: "transparent"
                        border.width: pick.on ? 3 : 1
                        border.color: pick.on ? Theme.text : touch.containsMouse ? Theme.textDim : Theme.step(0.16)
                    }
                }
                Text {
                    anchors.bottom: parent.bottom
                    text: pick.modelData.name
                    color: Theme.text
                    font.family: Theme.family
                    font.pixelSize: 15
                    font.weight: pick.on ? Font.DemiBold : Font.Normal
                }
                MouseArea { id: touch; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: pick.press() }
                FocusRing {}
            }
        }
    }
}
