import QtQuick
import QtTest

TestCase {
    id: test
    name: "VirtualRows"
    width: 900
    height: 900
    visible: true
    when: windowShown
    property int made: 0
    property int destroyedRows: 0

    VirtualRows {
        id: grid
        width: 800
        height: 200
        smallest: 100
        base: 100
        ahead: 0
        rows: Array.from({ length: 1000 }, (_, i) => ({ h: 0, number: i }))
        delegate: Item {
            Component.onCompleted: test.made++
            Component.onDestruction: test.destroyedRows++
        }
    }

    function test_resizeAndScroll() {
        tryCompare(test, "made", 3)
        grid.visible = false
        grid.height = 800
        wait(30)
        compare(made, 3)
        grid.visible = true
        tryCompare(test, "made", 9)
        grid.height = 200
        wait(30)
        grid.height = 800
        grid.contentY = 50000
        wait(30)
        compare(made, 9)
        compare(destroyedRows, 0)
        const shown = []
        for (const child of grid.contentItem.children) {
            if (child.visible && child.row) shown.push(child.row.number)
        }
        compare(shown.sort(), [500, 501, 502, 503, 504, 505, 506, 507])
    }
}
