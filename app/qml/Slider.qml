import QtQuick

// A horizontal slider from `from` to `to`.
Item {
    id: slider
    // Keep application bindings separate from the writable value exposed
    // through QAccessibleValueInterface. All fields use the displayed units.
    required property real modelValue
    property string unit: ""
    property int decimals: 0
    property real value: 0
    readonly property real minimumValue: from
    readonly property real maximumValue: to
    readonly property real stepSize: keyStep > 0 ? keyStep : (to - from) / 20
    property real pageStep: stepSize * 10
    function format(v) { return v.toFixed(decimals) + unit }
    onModelValueChanged: value = modelValue
    // A direct accessibility write is one edit. Reflect what the model
    // accepted, even when it clamps, snaps or rejects a requested value.
    onValueChanged: {
        if (value === modelValue) return
        if (visible && enabled && !area.pressed && Number.isFinite(value)) {
            const target = Math.max(from, Math.min(to, value))
            finishWheel()
            finishKey()
            slider.pressed()
            fine = true
            slider.moved(target)
            fine = false
            slider.released()
        }
        value = modelValue
    }
    property real from: 0
    property real to: 1
    property color fill: Theme.action
    signal moved(real value)
    signal pressed()
    signal released()
    // How much one notch of the wheel moves it, for fine tuning; at 0 the
    // wheel is left to whatever scrolls under the slider.
    property real wheelStep: 0
    // Fine changes pass through unity without the drag's resting snap.
    property bool fine: false
    property real keyStep: wheelStep
    property real decrementStep: keyStep
    activeFocusOnTab: true

    // A drag, a wheel burst or one held key is one undo step. Keep the
    // synchronous nudge used by accessibility as a complete step too.
    property int heldKey: 0
    readonly property bool wheelPending: wheelEnd.running
    function cancelWheelTimer() { wheelEnd.stop() }
    function finishWheel() {
        if (!wheelEnd.running) return
        wheelEnd.stop()
        slider.released()
    }
    function finishKey() {
        if (!heldKey) return
        heldKey = 0
        slider.released()
    }
    function stepBy(steps, step) {
        fine = step > 0
        const delta = fine ? step : (to - from) / 20
        let next = modelValue + steps * delta
        if (wheelStep > 0) next = from + Math.round((next - from) / wheelStep) * wheelStep
        slider.moved(Math.max(from, Math.min(to, next)))
        fine = false
    }
    function nudge(steps) {
        if (!enabled || area.pressed) return
        finishWheel()
        finishKey()
        slider.pressed()
        stepBy(steps, steps < 0 ? decrementStep : keyStep)
        slider.released()
    }
    function wheelBy(direction) {
        if (!enabled || area.pressed || wheelStep <= 0) return
        if (visible) forceActiveFocus(Qt.MouseFocusReason)
        finishKey()
        if (!wheelEnd.running) slider.pressed()
        wheelEnd.restart()
        stepBy(direction, wheelStep)
    }
    function pressKey(event) {
        const key = event.key
        const less = key === Qt.Key_Left || key === Qt.Key_Down
        const more = key === Qt.Key_Right || key === Qt.Key_Up
        const page = key === Qt.Key_PageUp || key === Qt.Key_PageDown
        if (!less && !more && !page && key !== Qt.Key_Home && key !== Qt.Key_End) return
        event.accepted = true
        if (area.pressed || (event.isAutoRepeat && heldKey !== key)) return
        if (heldKey !== key) {
            finishWheel()
            finishKey()
            heldKey = key
            slider.pressed()
        }
        if (less) stepBy(-1, decrementStep)
        else if (more) stepBy(1, keyStep)
        else if (page) stepBy(key === Qt.Key_PageUp ? 1 : -1, pageStep)
        else if (!event.isAutoRepeat) slider.moved(key === Qt.Key_Home ? from : to)
    }
    Keys.onPressed: event => pressKey(event)
    Keys.onReleased: event => {
        if (heldKey !== event.key) return
        event.accepted = true
        if (!event.isAutoRepeat) finishKey()
    }
    onActiveFocusChanged: if (!activeFocus) { finishKey(); finishWheel() }
    onVisibleChanged: if (!visible) { finishKey(); finishWheel() }
    onEnabledChanged: if (!enabled) { finishKey(); finishWheel() }
    Accessible.role: Accessible.Slider
    Accessible.focusable: true
    Accessible.description: format(modelValue) + " (range " + format(from) + " to " + format(to) + ")"
    Accessible.onIncreaseAction: if (visible) nudge(1)
    Accessible.onDecreaseAction: if (visible) nudge(-1)

    implicitWidth: 120
    implicitHeight: 20
    readonly property real fraction: to > from ? Math.max(0, Math.min(1, (modelValue - from) / (to - from))) : 0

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
        property real lastX: 0
        function at(x) {
            lastX = x
            const f = Math.max(0, Math.min(1, (x - 6) / slider.width))
            slider.moved(slider.from + f * (slider.to - slider.from))
        }
        onPressed: mouse => {
            slider.forceActiveFocus(Qt.MouseFocusReason)
            slider.finishKey()
            // Taken hold of while the wheel's turn is still open: one hold.
            if (wheelEnd.running) { wheelEnd.stop() } else { slider.pressed() }
            at(mouse.x)
        }
        // A turn of the wheel is one hold from its first notch until it
        // rests, so it is one step to undo however many notches it was.
        onWheel: wheel => {
            const turn = wheel.angleDelta.y !== 0 ? wheel.angleDelta.y : -wheel.angleDelta.x
            if (slider.wheelStep <= 0 || turn === 0) { wheel.accepted = false; return }
            wheel.accepted = true
            if (pressed) return
            slider.wheelBy(Math.sign(turn) * Math.max(1, Math.round(Math.abs(turn) / 120)))
        }
        onPositionChanged: mouse => { if (pressed) { at(mouse.x) } }
        onReleased: mouse => {
            // A fast release can arrive beyond the last move.
            if (mouse.x !== lastX) at(mouse.x)
            slider.released()
        }
        // Keep the last live value on grab loss, without sampling a stale pointer.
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
