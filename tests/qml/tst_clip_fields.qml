import QtQuick
import QtTest

TestCase {
    id: suite
    name: "ClipFields"
    visible: true
    when: windowShown
    width: 900
    height: 600
    readonly property string game: "Night Drive Beyond the Neon Horizon and the Last Sun"
    readonly property string filename: game + " 2026-01-09 22-49-00 (2)"
    Field {
        id: field
        width: 334
        clipGame: suite.game
        clipSavedAt: 1767998940
        value: suite.filename
        elideWhenIdle: true
    }
    KeyPicker { id: picker; y: 80; value: "Alt+F9" }

    function test_stamp() {
        const idle = field.children.find(child => child instanceof ClipNameLabel)
        verify(field.truncated && idle.visible && idle.hasStamp)
        compare(idle.children[0].text, game)
        verify(idle.children[0].width + idle.children[1].width <= idle.width)
        verify(!idle.automaticTitle(game + " highlight 2026-01-09 22-49-00", game))
        verify(!idle.automaticTitle(filename, "Other"))
        field.edit()
        verify(!idle.visible && field.editing)
        compare(field.text, filename)
        picker.forceActiveFocus()
        compare(field.text, filename)
        field.width = 108
        verify(!idle.hasStamp)
        field.width = 334
        Theme.moonrise = false
        verify(!idle.hasStamp)
        Theme.moonrise = true
    }

    function test_captureFallback() {
        picker.forceActiveFocus()
        keyClick(Qt.Key_Return)
        verify(picker.listening)
        compare(picker.border.width, 2)
        compare(picker.border.color, Theme.action)
        compare(picker.color, Theme.raised)
        const skin = picker.children.find(child => child instanceof FormaSkin)
        skin.painted = true
        compare(picker.border.width, 0)
        skin.painted = false
        compare(picker.border.width, 2)
        keyClick(Qt.Key_Escape)
        verify(!picker.listening)
        compare(picker.value, "Alt+F9")
    }
}
