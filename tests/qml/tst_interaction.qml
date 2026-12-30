import QtQuick
import QtTest

TestCase {
    id: test
    name: "Interaction"
    width: 440
    height: 300
    visible: true
    when: windowShown
    property int actions
    property int shortcuts
    property int starts
    property int finishes

    Item {
        id: editor
        anchors.fill: parent
        Keys.onPressed: event => {
            if ([Qt.Key_Left, Qt.Key_Right, Qt.Key_Home, Qt.Key_End, Qt.Key_Space,
                 Qt.Key_Up, Qt.Key_Down, Qt.Key_PageUp, Qt.Key_PageDown,
                 Qt.Key_Enter, Qt.Key_Return].includes(event.key)) {
                test.shortcuts++
                event.accepted = true
            }
        }
        TextInput { id: title; x: 40; y: 8; width: 180; height: 36 }
        Slider {
            id: gain
            x: 40; y: 72; width: 200; height: 32
            to: 2
            modelValue: 1
            decimals: 2
            wheelStep: 0.01
            onPressed: test.starts++
            onReleased: test.finishes++
            onMoved: v => modelValue = !fine && Math.abs(v - 1) < 0.06 ? 1 : v
        }
        Slider {
            id: mixer
            x: 40; y: 212; width: 200; height: 32
            modelValue: 83
            to: 200
            wheelStep: 1
            unit: "%"
            onPressed: test.starts++
            onReleased: test.finishes++
            onMoved: v => modelValue = !fine && Math.abs(v - 100) < 6 ? 100 : v
        }
        Btn { id: secondary; x: 32; y: 150; text: "Save"; onClicked: test.actions++ }
        IconButton { id: play; x: 160; y: 150; icon: "play"; onClicked: test.actions++ }
        Toggle { id: toggle; x: 240; y: 150; onToggled: value => { toggle.on = value; test.actions++ } }
    }

    Component {
        id: field
        Dropdown {
            fieldLabel: "File size limit"
            forma: true
            options: [{key: "discord", label: "Discord", side: "20 MB", note: "Free accounts"},
                      {key: "custom", label: "Custom size"}]
            value: "discord"
            onChosen: key => value = key
        }
    }

    function test_dropdownFieldContext() {
        const drop = createTemporaryObject(field, editor)
        verify(drop)
        drop.forceActiveFocus()
        compare(drop.Accessible.role, Accessible.ComboBox)
        compare(drop.Accessible.name, "File size limit, Discord")
        compare(drop.Accessible.description, "20 MB, Free accounts")
        keyClick(Qt.Key_Space)
        verify(drop.open)
        keyClick(Qt.Key_Down)
        compare(drop.Accessible.name, "File size limit, Custom size")
        compare(drop.Accessible.description, "")
        keyClick(Qt.Key_Escape)
        verify(!drop.open)
        drop.fieldLabel = "Monitor"
        drop.options = [{key: "screen", label: "Largest"}]
        compare(drop.Accessible.name, "Monitor, Largest")
    }

    function init() {
        editor.forceActiveFocus()
        gain.modelValue = 1
        mixer.modelValue = 83
        actions = shortcuts = starts = finishes = 0
    }
    function cleanup() {
        Theme.moonrise = false
        compare(shortcuts, 0)
        compare(starts, finishes)
    }

    Icon { id: fallback; visible: false }
    Component {
        id: exportMode
        Segmented {
            x: 10; y: 112; width: 320
            shell: true
            options: [{key: "basic", label: "Share"}, {key: "full", label: "Full"}]
            value: "basic"
            onChosen: key => {
                value = key
                // Simulate a refreshed settings snapshot after a change.
                options = options.slice()
                test.actions++
            }
        }
    }

    Sheet {
        id: modal
        title: "Export"
        cue: ""
        onClosed: editor.forceActiveFocus()
        TextInput { id: name; width: 120; activeFocusOnTab: true }
        Btn { id: confirm; text: "Save"; onClicked: test.actions++ }
        actions: Btn { id: dismiss; text: "Close"; onClicked: modal.close() }
    }
    Btn { id: background; text: "Next cut"; onClicked: test.shortcuts++ }

    function test_modal_data() { return test_segmented_data() }
    function test_modal(data) {
        Theme.moonrise = data.moonrise
        modal.show()
        verify(name.activeFocus)
        for (let i = 0; i < 4; ++i) {
            keyClick(Qt.Key_Tab)
            verify(confirm.activeFocus)
            keyClick(Qt.Key_Tab)
            verify(dismiss.activeFocus)
            keyClick(Qt.Key_Tab)
            verify(name.activeFocus)
        }
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        verify(dismiss.activeFocus)
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        verify(confirm.activeFocus)
        keyClick(Qt.Key_Return)
        compare(actions, 1)
        dismiss.forceActiveFocus()
        name.enabled = false
        confirm.visible = false
        keyClick(Qt.Key_Tab)
        verify(dismiss.activeFocus)
        keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
        verify(dismiss.activeFocus)
        keyClick(Qt.Key_Escape)
        verify(!modal.open && editor.activeFocus)
        name.enabled = true
        confirm.visible = true
    }

    function test_segmented_data() {
        return [{tag: "classic", moonrise: false}, {tag: "moonrise", moonrise: true}]
    }

    function test_segmented(data) {
        Theme.moonrise = data.moonrise
        const modes = createTemporaryObject(exportMode, editor)
        verify(modes)
        wait(0)
        const row = modes.childAt(80, 18)
        verify(row)
        const first = row.childAt(row.width / 4, row.height / 2)
        const last = row.childAt(3 * row.width / 4, row.height / 2)
        verify(first && last && first !== last)
        compare(first.Accessible.checked, true)
        compare(last.Accessible.checked, false)
        first.forceActiveFocus()
        keyClick(Qt.Key_Left)
        compare(actions, 1)
        compare(modes.value, "full")
        verify(last.activeFocus && last.Accessible.checked && !first.Accessible.checked)
        const face = last.children.find(c => c instanceof MoonriseSelection)
        verify(face)
        compare(face.visible, data.moonrise)
        if (data.moonrise) {
            compare(face.color, Theme.text)
            compare(face.labelColor, Theme.bg)
        }
        modes.width = 224
        wait(0)
        verify(last.activeFocus)
        const bounds = last.mapToItem(modes, last.width, last.height)
        verify(bounds.x <= modes.width && bounds.y <= modes.height)
        keyClick(Qt.Key_Right)
        compare(actions, 2)
        verify(first.activeFocus && first.Accessible.checked)
        mouseClick(modes, 3 * modes.width / 4, modes.height / 2)
        compare(actions, 3)
        compare(modes.value, "full")
    }


    function test_actionIcons() {
        compare(fallback.directionalName("back", true), "next")
        compare(fallback.directionalName("next", true), "back")
        compare(fallback.directionalName("returnArrow", true), "arrowRight")
        compare(fallback.directionalName("back", false), "back")
        compare(fallback.directionalName("forward", true), "back")
        compare(fallback.directionalName("forward", false), "next")
        compare(fallback.directionalName("return", true), "arrowRight")
        compare(fallback.directionalName("return", false), "arrowLeft")
        const paths = []
        for (const action of ["restart", "repeat", "prevFrame", "nextFrame", "prevCut", "nextCut",
                              "first", "last", "prevTrack", "nextTrack", "save", "export"]) {
            compare(fallback.directionalName(action, true), action)
            fallback.name = action
            verify(fallback.fallbackPath !== "" && fallback.fallbackPath !== fallback.paths.question)
            verify(!paths.includes(fallback.fallbackPath))
            paths.push(fallback.fallbackPath)
        }
        fallback.name = "unknown"
        compare(fallback.fallbackPath, fallback.paths.question)
        fallback.name = ""
        compare(fallback.fallbackPath, "")
    }

    function test_sharedIconIds() {
        for (const [id, nativeName] of [
            ["previous-frame", "prevFrame"], ["next-frame", "nextFrame"],
            ["previous-cut", "prevCut"], ["next-cut", "nextCut"],
            ["first-frame", "first"], ["last-frame", "last"],
            ["previous", "prevTrack"], ["trim-start", "startHere"], ["trim-end", "endHere"],
            ["arrow-left", "arrowLeft"], ["arrow-right", "arrowRight"]
        ]) {
            compare(fallback.directionalName(id, true), id)
            fallback.name = id
            compare(fallback.fallbackPath, fallback.paths[nativeName])
        }
        fallback.name = ""
    }

    function test_pointerToKeys() {
        title.forceActiveFocus()
        title.text = ""
        keyClick(Qt.Key_A)
        keyClick(Qt.Key_Space)
        keyClick(Qt.Key_B)
        compare(title.text.toLowerCase(), "a b")
        mouseClick(gain, 60, 16)
        verify(gain.activeFocus)
        fuzzyCompare(gain.value, 0.6, 0.00001)
        keyClick(Qt.Key_Right)
        fuzzyCompare(gain.value, 0.61, 0.00001)
        compare(title.text.toLowerCase(), "a b")
        keyClick(Qt.Key_Home)
        compare(gain.value, 0)
        keyClick(Qt.Key_End)
        compare(gain.value, 2)
        keyClick(Qt.Key_Right)
        compare(gain.value, 2)
    }

    function test_releasePosition() {
        mousePress(gain, 0, 16)
        compare(gain.value, 0)
        mouseMove(gain, 100, 16)
        compare(gain.value, 1)
        mouseRelease(gain, 230, 16)
        compare(gain.value, 2)
        compare(finishes, 1)
        keyClick(Qt.Key_Left)
        fuzzyCompare(gain.value, 1.99, 0.00001)
    }

    function test_canceledDrag() {
        mousePress(gain, 60, 16)
        gain.enabled = false
        mouseRelease(gain, 200, 16)
        gain.enabled = true
        fuzzyCompare(gain.value, 0.6, 0.00001)
        compare(finishes, 1)
        mouseClick(gain, 100, 16)
        compare(gain.value, 1)
        compare(finishes, 2)
    }

    function test_heldArrow() {
        gain.forceActiveFocus()
        keyPress(Qt.Key_Right)
        gain.pressKey({key: Qt.Key_Right, isAutoRepeat: true})
        gain.pressKey({key: Qt.Key_Right, isAutoRepeat: true})
        fuzzyCompare(gain.value, 1.03, 0.00001)
        compare(starts, 1)
        compare(finishes, 0)
        keyRelease(Qt.Key_Right)
        compare(finishes, 1)
        keyPress(Qt.Key_Left)
        editor.forceActiveFocus()
        compare(finishes, 2)
        keyRelease(Qt.Key_Left)
        gain.forceActiveFocus()
        gain.pressKey({key: Qt.Key_Left, isAutoRepeat: true})
        compare(starts, 2)
    }

    function test_wheelThenKeys() {
        gain.forceActiveFocus()
        gain.wheelBy(-1)
        verify(gain.wheelPending)
        keyClick(Qt.Key_Left)
        verify(!gain.wheelPending)
        compare(finishes, 2)
        fuzzyCompare(gain.value, 0.98, 0.00001)
        gain.nudge(1)
        fuzzyCompare(gain.value, 0.99, 0.00001)
    }

    function test_rangeOwnership() {
        title.forceActiveFocus()
        mouseWheel(mixer, 80, 16, 0, 120)
        verify(mixer.activeFocus)
        compare(mixer.value, 84)
        keyClick(Qt.Key_PageUp)
        compare(mixer.value, 94)
        keyClick(Qt.Key_Up)
        compare(mixer.value, 95)
        keyClick(Qt.Key_Down)
        compare(mixer.value, 94)
        keyClick(Qt.Key_PageDown)
        compare(mixer.value, 84)
        mixer.modelValue = 100
        keyPress(Qt.Key_PageUp)
        mixer.pressKey({key: Qt.Key_PageUp, isAutoRepeat: true})
        keyRelease(Qt.Key_PageUp)
        compare(mixer.value, 120)
        compare(starts, 6)
        mixer.modelValue = 195
        keyClick(Qt.Key_PageUp)
        compare(mixer.value, 200)
        mixer.modelValue = 2
        keyClick(Qt.Key_PageDown)
        compare(mixer.value, 0)
    }

    function test_accessibleValues() {
        compare(mixer.minimumValue, 0)
        compare(mixer.maximumValue, 200)
        compare(mixer.stepSize, 1)
        compare(mixer.Accessible.description, "83% (range 0% to 200%)")
        mixer.nudge(1)
        compare(mixer.value, 84)
        mixer.modelValue = 100
        mixer.value = 101
        compare(mixer.modelValue, 101)
        compare(mixer.Accessible.description, "101% (range 0% to 200%)")
        mixer.value = 210
        compare(mixer.modelValue, 200)
        compare(mixer.value, 200)
        mixer.enabled = false
        mixer.value = 80
        compare(mixer.value, 200)
        mixer.enabled = true
        mixer.modelValue = 72
        compare(mixer.value, 72)
        compare(starts, 3)
        gain.value = 1.01
        compare(gain.modelValue, 1.01)
        compare(gain.stepSize, 0.01)
        gain.value = NaN
        compare(gain.value, 1.01)
        compare(starts, 4)
    }

    function test_discreteActions() {
        for (const button of [play, toggle, secondary]) {
            for (const key of [Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter]) {
                actions = 0
                button.forceActiveFocus()
                keyPress(key)
                verify(button.keyDown)
                button.releaseKey({key: key, isAutoRepeat: true})
                button.pressKey({key: key, isAutoRepeat: true})
                verify(button.keyDown)
                keyRelease(key)
                verify(!button.keyDown)
                compare(actions, 1)
            }
        }
    }

    function test_interruptedPress() {
        for (const change of ["focus", "hide", "disable"]) {
            secondary.forceActiveFocus()
            keyPress(Qt.Key_Space)
            if (change === "focus") editor.forceActiveFocus()
            if (change === "hide") secondary.visible = false
            if (change === "disable") secondary.enabled = false
            keyRelease(Qt.Key_Space)
            secondary.visible = true
            secondary.enabled = true
            verify(!secondary.keyDown)
        }
        compare(actions, 3)
    }
}
