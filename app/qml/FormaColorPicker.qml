import QtQuick

// Preview changes only the theme. Apply sends one colour to SettingsDraft.
Sheet {
    id: picker
    panelWidth: 432
    title: source ? source.what : ""
    cue: ""
    property ColorChoice source: null
    property real hue: 0
    property real saturation: 0
    property real brightness: 1
    readonly property color sample: Qt.hsva(hue, saturation, brightness, 1)
    readonly property string hex: String(sample).toUpperCase()
    function normalize(value) { return value.trim().replace(/^#?/, "#").toUpperCase() }
    readonly property string typed: normalize(code.text)
    readonly property bool valid: /^#[0-9A-F]{6}$/.test(typed)

    function setSample(colour: color) {
        if (colour.hsvHue >= 0) hue = colour.hsvHue
        saturation = colour.hsvSaturation
        brightness = colour.hsvValue
    }
    function choose(choice) {
        source = choice
        hue = 0
        setSample(choice.shown)
        code.text = choice.shown
        show()
        plane.forceActiveFocus()
    }
    function previewSample() {
        code.text = hex
        source.preview(hex)
    }
    function apply() {
        if (!valid) { code.forceActiveFocus(); return }
        const target = source
        const colour = typed
        close()
        target.pick(colour)
    }
    onClosed: {
        source.preview(source.value)
        source.focusCustom()
        source = null
    }
    function adjust(component, delta) {
        picker[component] = unit(picker[component] + delta)
        previewSample()
    }
    function unit(value) { return Math.min(1, Math.max(0, value)) }

    component Handle: Rectangle {
        width: 18
        height: 18
        radius: 9
        color: "transparent"
        border.color: "#90000000"
        Rectangle {
            anchors.fill: parent
            anchors.margins: 1
            color: "transparent"
            radius: width / 2
            border.width: 2
            border.color: "white"
        }
    }

    Item {
        width: parent.width
        height: plane.height + 20
        Rectangle {
            id: plane
            x: 10
            y: 10
            width: parent.width - 20
            height: Math.max(128, Math.min(208, picker.height - 360))
            radius: 12
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: "white" }
                GradientStop { position: 1; color: Qt.hsva(picker.hue, 1, 1, 1) }
            }
            Rectangle {
                anchors.fill: parent
                radius: parent.radius
                gradient: Gradient {
                    GradientStop { position: 0; color: "transparent" }
                    GradientStop { position: 1; color: "black" }
                }
            }
            Handle {
                // Expose the vertical axis separately to assistive technology.
                readonly property int value: Math.round(picker.brightness * 100)
                readonly property int minimumValue: 0
                readonly property int maximumValue: 100
                readonly property int stepSize: 1
                Accessible.role: Accessible.Slider
                Accessible.name: "Brightness"
                Accessible.description: value + "%"
                Accessible.onIncreaseAction: picker.adjust("brightness", 0.01)
                Accessible.onDecreaseAction: picker.adjust("brightness", -0.01)
                x: picker.saturation * plane.width - width / 2
                y: (1 - picker.brightness) * plane.height - height / 2
                color: picker.sample
            }
            activeFocusOnTab: true
            Accessible.role: Accessible.Slider
            readonly property int value: Math.round(picker.saturation * 100)
            readonly property int minimumValue: 0
            readonly property int maximumValue: 100
            readonly property int stepSize: 1
            Accessible.name: "Saturation and brightness"
            Accessible.description: "Saturation " + value + "%, brightness " + Math.round(picker.brightness * 100) +
                "%. Left and right adjust saturation, up and down adjust brightness."
            Accessible.onIncreaseAction: picker.adjust("saturation", 0.01)
            Accessible.onDecreaseAction: picker.adjust("saturation", -0.01)
            FocusRing {}
            Keys.onPressed: event => {
                const step = event.modifiers & Qt.ShiftModifier ? 0.1 : 0.01
                if (event.key === Qt.Key_Left || event.key === Qt.Key_Right)
                    picker.saturation = picker.unit(picker.saturation + (event.key === Qt.Key_Right ? step : -step))
                else if (event.key === Qt.Key_Down || event.key === Qt.Key_Up)
                    picker.brightness = picker.unit(picker.brightness + (event.key === Qt.Key_Up ? step : -step))
                else return
                picker.previewSample()
                event.accepted = true
            }
            MouseArea {
                anchors.fill: parent
                preventStealing: true
                cursorShape: Qt.CrossCursor
                function move(mouse) {
                    picker.saturation = picker.unit(mouse.x / width)
                    picker.brightness = 1 - picker.unit(mouse.y / height)
                    picker.previewSample()
                }
                onPressed: mouse => { plane.forceActiveFocus(); move(mouse) }
                onPositionChanged: mouse => { if (pressed) move(mouse) }
            }
        }
    }
    Item {
        width: parent.width
        height: 26
        Rectangle {
            id: spectrum
            anchors.centerIn: parent
            width: parent.width - 20
            height: 14
            radius: 7
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: "#ff0000" }
                GradientStop { position: 1/6; color: "#ffff00" }
                GradientStop { position: 2/6; color: "#00ff00" }
                GradientStop { position: 3/6; color: "#00ffff" }
                GradientStop { position: 4/6; color: "#0000ff" }
                GradientStop { position: 5/6; color: "#ff00ff" }
                GradientStop { position: 1; color: "#ff0000" }
            }
            Handle {
                anchors.verticalCenter: parent.verticalCenter
                x: picker.hue * spectrum.width - width / 2
                color: Qt.hsva(picker.hue, 1, 1, 1)
            }
            activeFocusOnTab: true
            Accessible.role: Accessible.Slider
            readonly property int value: Math.round(picker.hue * 360)
            readonly property int minimumValue: 0
            readonly property int maximumValue: 360
            readonly property int stepSize: 1
            Accessible.name: "Hue"
            Accessible.description: value + " degrees"
            Accessible.onIncreaseAction: picker.adjust("hue", 1 / 360)
            Accessible.onDecreaseAction: picker.adjust("hue", -1 / 360)
            FocusRing {}
            Keys.onPressed: event => {
                const step = (event.modifiers & Qt.ShiftModifier ? 10 : 1) / 360
                if (event.key === Qt.Key_Left || event.key === Qt.Key_Down)
                    picker.hue = picker.unit(picker.hue - step)
                else if (event.key === Qt.Key_Right || event.key === Qt.Key_Up)
                    picker.hue = picker.unit(picker.hue + step)
                else return
                picker.previewSample()
                event.accepted = true
            }
            MouseArea {
                anchors.fill: parent
                anchors.margins: -6
                cursorShape: Qt.PointingHandCursor
                preventStealing: true
                function move(mouse) {
                    picker.hue = picker.unit((mouse.x - 6) / spectrum.width)
                    picker.previewSample()
                }
                onPressed: mouse => { spectrum.forceActiveFocus(); move(mouse) }
                onPositionChanged: mouse => { if (pressed) move(mouse) }
            }
        }
    }
    Row {
        x: 10
        width: parent.width - 20
        spacing: 12
        Repeater {
            model: ["Original", "Preview"]
            Column {
                required property int index
                required property string modelData
                spacing: 6
                width: (parent.width - 140) / 2
                Text {
                    text: parent.modelData
                    color: Theme.textDim
                    font.family: Theme.family
                    font.pixelSize: 13
                }
                Rectangle {
                    width: parent.width
                    height: 36
                    radius: 10
                    color: parent.index === 0 && picker.source ? picker.source.shown : picker.sample
                    border.color: Theme.step(0.24)
                }
            }
        }
        Column {
            spacing: 6
            width: 116
            Text {
                text: picker.valid ? "Hex" : "Use #RRGGBB"
                color: picker.valid ? Theme.textDim : Theme.warnWords
                font.family: Theme.family
                font.pixelSize: 13
            }
            Item {
                width: parent.width
                height: 36
                FormaSkin {
                    kind: "field"
                    action: true
                    model: ({focus: code.activeFocus})
                }
                TextInput {
                    id: code
                    anchors.fill: parent
                    anchors.margins: 6
                    activeFocusOnTab: true
                    horizontalAlignment: TextInput.AlignHCenter
                    verticalAlignment: TextInput.AlignVCenter
                    selectByMouse: true
                    clip: true
                    font.family: Theme.monoFamily
                    font.pixelSize: Theme.body
                    color: Theme.text
                    selectionColor: Theme.action
                    selectedTextColor: Theme.actionInk
                    Accessible.name: "Colour as #RRGGBB"
                    onTextEdited: {
                        const colour = picker.normalize(text)
                        if (!/^#[0-9A-F]{6}$/.test(colour)) return
                        picker.setSample(colour)
                        picker.source.preview(colour)
                    }
                    onAccepted: picker.apply()
                }
            }
        }
    }
    actions: Row {
        anchors.right: parent.right
        spacing: 8
        Btn { text: "Cancel"; onClicked: picker.close() }
        Btn { text: "Apply"; icon: "check"; primary: true; enabled: picker.valid; onClicked: picker.apply() }
    }
}
