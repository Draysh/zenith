import QtQuick
import Zenith

// Only the visible, editable snapshot is ever sent to the clipboard.
Sheet {
    id: report
    title: "Diagnostic report"
    cue: ""
    panelWidth: 790
    property bool loading: false
    signal copied()

    function review() {
        if (loading) return
        loading = true
        show()
        Settings.prepareReport()
    }
    Connections {
        target: Settings
        function onReportReady(text) {
            if (!report.loading) return
            report.loading = false
            if (!report.open) return
            reportText.text = text
            reportText.cursorPosition = 0
            viewport.contentY = 0
            reportText.forceActiveFocus()
        }
    }
    onClosed: reportText.clear()
    Text {
        width: parent.width
        text: report.loading ? "Preparing the report on this device…" :
            "Logs can include file paths, game names and clip titles. Remove any details you prefer to keep private before copying. No clips are attached."
        wrapMode: Text.Wrap
        color: Theme.textDim
        font.family: Theme.family
        font.pixelSize: Theme.body
    }
    Rectangle {
        width: parent.width
        visible: !report.loading
        height: Math.max(140, Math.min(500, report.height - 270))
        color: Theme.surface
        border.color: reportText.activeFocus ? Theme.action : Theme.line
        radius: Theme.radius
        Flickable {
            id: viewport
            anchors.fill: parent
            anchors.margins: 12
            contentWidth: width
            contentHeight: reportText.height
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            TextEdit {
                id: reportText
                width: viewport.width - 6
                textFormat: TextEdit.PlainText
                wrapMode: TextEdit.Wrap
                font.family: Theme.monoFamily
                font.pixelSize: 13
                color: Theme.text
                selectionColor: Theme.action
                selectedTextColor: Theme.actionInk
                activeFocusOnTab: true
                selectByMouse: true
                Accessible.name: "Edit diagnostic report before copying"
                onCursorRectangleChanged: {
                    if (!activeFocus) return
                    const box = cursorRectangle
                    if (box.y < viewport.contentY) viewport.contentY = box.y
                    else if (box.y + box.height > viewport.contentY + viewport.height)
                        viewport.contentY = box.y + box.height - viewport.height
                }
            }
        }
        Rectangle {
            visible: viewport.contentHeight > viewport.height
            width: 4
            height: Math.max(16, viewport.visibleArea.heightRatio * viewport.height)
            x: parent.width - 10
            y: 12 + viewport.contentY / Math.max(1, viewport.contentHeight - viewport.height) * (viewport.height - height)
            radius: 2
            color: Theme.textDim
        }
    }
    actions: Row {
        anchors.right: parent.right
        spacing: 8
        Btn { text: "Cancel"; onClicked: report.close() }
        Btn {
            text: "Copy report"
            icon: "copy"
            primary: true
            enabled: !report.loading && reportText.text.trim().length > 0
            onClicked: {
                Settings.copyText(reportText.text)
                report.close()
                report.copied()
            }
        }
    }
}
