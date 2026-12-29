import QtQuick

// A horizontal slider from `from` to `to`.
Item {
    id: slider
    property real value: 0
    property real from: 0
    property real to: 1
    property color fill: Theme.action
    signal moved(real value)
    signal pressed()
    signal released()
    // How much one notch of the wheel moves it, for fine tuning; at 0 the
    // wheel is left to whatever scrolls under the slider.
    property real wheelStep: 0
    // The step being made is a fine one (the wheel's): what listens does
    // not round it to a resting place.
    property bool fine: false

    // Use the setting's actual increment where one is specified. The
    // decrement can differ at a boundary such as a one-minute clip.
    property real keyStep: 0
    property real decrementStep: keyStep
    activeFocusOnTab: true
    function nudge(steps) {
        if (wheelEnd.running) { wheelEnd.stop(); slider.released() }
        slider.pressed()
        const step = steps < 0 ? decrementStep : keyStep
        fine = step > 0
        slider.moved(Math.max(from, Math.min(to, value + steps * (fine ? step : (to - from) / 20))))
        fine = false
        slider.released()
    }
    // A different control can take over the editor's undo group before
    // this wheel's debounce ends. The next notch must then start anew.
    readonly property bool wheelPending: wheelEnd.running
    function cancelWheelTimer() { wheelEnd.stop() }
    function wheelBy(direction) {
        if (!wheelEnd.running) { slider.pressed() }
        wheelEnd.restart()
        const next = Math.round((value + direction * wheelStep) / wheelStep) * wheelStep
        fine = true
        moved(Math.max(from, Math.min(to, next)))
        fine = false
    }
    Keys.onLeftPressed: nudge(-1)
    Keys.onRightPressed: nudge(1)
    Accessible.role: Accessible.Slider
    Accessible.description: Math.round(value * 100) / 100 + " (range " + from + " to " + to + ")"
    Accessible.onIncreaseAction: nudge(1)
    Accessible.onDecreaseAction: nudge(-1)

    implicitWidth: 120
    implicitHeight: 20
    readonly property real fraction: Math.max(0, Math.min(1, (value - from) / (to - from)))

    Rectangle {
        id: groove
        visible: !slider.externalPaint
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        height: 4
        radius: 2
        color: Theme.line
        Rectangle { width: parent.width * slider.fraction; height: parent.height; radius: 2; color: slider.fill }
    }
    Rectangle {
        visible: !slider.externalPaint
        x: slider.fraction * (slider.width - width)
        anchors.verticalCenter: parent.verticalCenter
        // A bar across the groove, like the mark on a fader.
        width: 4
        height: area.pressed || area.containsMouse ? 18 : 14
        radius: 1
        color: Theme.text
        Behavior on height { NumberAnimation { duration: Theme.quick } }
    }
    property bool shell: false
    property bool externalPaint: sliderFace.painted
    FormaSkin {
        id: sliderFace
        anchors.leftMargin: -5
        anchors.rightMargin: -5
        kind: "shellSlider"
        active: slider.shell
        model: ({value: slider.fraction})
        over: area.containsMouse ? 1 : 0
        down: area.pressed ? 1 : 0
    }
    readonly property bool formaHover: area.containsMouse
    readonly property bool formaPressed: area.pressed
    MouseArea {
        id: area
        anchors.fill: parent
        anchors.margins: -6
        hoverEnabled: true
        function at(x) {
            const f = Math.max(0, Math.min(1, (x - 6) / slider.width))
            slider.moved(slider.from + f * (slider.to - slider.from))
        }
        onPressed: mouse => {
            // Taken hold of while the wheel's turn is still open: one hold.
            if (wheelEnd.running) { wheelEnd.stop() } else { slider.pressed() }
            at(mouse.x)
        }
        // A turn of the wheel is one hold from its first notch until it
        // rests, so it is one step to undo however many notches it was.
        onWheel: wheel => {
            const turn = wheel.angleDelta.y !== 0 ? wheel.angleDelta.y : -wheel.angleDelta.x
            if (slider.wheelStep <= 0 || turn === 0) { wheel.accepted = false; return }
            if (pressed) { return }
            slider.wheelBy(turn > 0 ? 1 : -1)
        }
        onPositionChanged: mouse => { if (pressed) { at(mouse.x) } }
        onReleased: slider.released()
        // The press was taken away (the window lost the pointer): it still ends.
        onCanceled: slider.released()
    }
    Timer { id: wheelEnd; interval: 350; onTriggered: slider.released() }
    Rectangle {
        anchors.fill: parent
        anchors.margins: -4
        radius: Theme.radius
        color: "transparent"
        border.width: 2
        border.color: Theme.action
        visible: slider.activeFocus
    }
}
