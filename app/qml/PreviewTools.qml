import QtQuick

// These guides affect the monitor only. Neither the edit nor export changes.
Flickable {
    id: view
    required property var entry
    required property bool unavailable
    required property real peak
    property string frameShape: "fit"
    readonly property bool compact: height < 300
    property bool grid: false
    property bool timecode: false
    readonly property string source: !entry || unavailable ? "" :
        entry.game + "   ·   " + Theme.day(entry.savedAt) + " " + Theme.clock(entry.savedAt)
    readonly property string details: sourceLabel.hasStamp && !view.unavailable ? source + "\n" + metadata.text : metadata.text
    readonly property alias sourceLabelItem: sourceLabel
    signal frameWanted()
    signal copyOriginal()
    signal showFolder()

    function reset() {
        frameShape = "fit"
        grid = false
        timecode = false
    }

    clip: true
    boundsBehavior: Flickable.StopAtBounds
    contentWidth: width
    contentHeight: tools.height + 5
    // Follow Tab and Shift+Tab even at the 900 x 600 minimum.
    Connections {
        target: view.Window.window
        function onActiveFocusItemChanged() {
            if (!view.visible) return
            const item = view.Window.window.activeFocusItem
            for (let p = item; p; p = p.parent) {
                if (p !== tools) continue
                const y = item.mapToItem(tools, 0, 0).y
                const next = Math.min(y - 4, Math.max(view.contentY, y + item.height + 4 - view.height))
                view.contentY = Math.max(0, Math.min(next, view.contentHeight - view.height))
                return
            }
        }
    }

    // Keep Forma skins and their implicit sizes stable while this tab is hidden.
    Column {
        id: tools
        x: 4
        width: Math.max(1, view.width - 8)
        spacing: view.compact ? 3 : view.height < 380 ? 5 : view.height < 420 ? 7 : 10

        Item {
            width: parent.width
            height: 32
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: "Frame guides"
                color: Theme.text
                font.family: Theme.family
                font.pixelSize: 15
            }
            IconButton {
                anchors.right: parent.right
                shell: Theme.editorOptIn
                icon: "refresh"
                tip: "Reset preview guides"
                enabled: view.frameShape !== "fit" || view.grid || view.timecode
                onClicked: view.reset()
            }
        }
        Segmented {
            shell: Theme.editorOptIn
            width: parent.width
            options: [{ key: "fit", label: "Fit" }, { key: "wide", label: "16:9" }, { key: "square", label: "1:1" }]
            value: view.frameShape
            onChosen: key => view.frameShape = key
        }
        Repeater {
            model: ["Grid lines", "Timecode"]
            Item {
                required property string modelData
                required property int index
                width: tools.width
                height: view.compact ? 31 : 34
                Text {
                    text: parent.modelData
                    color: Theme.text
                    font.family: Theme.family
                    font.pixelSize: 15
                    anchors.verticalCenter: parent.verticalCenter
                }
                Toggle {
                    shell: Theme.editorOptIn
                    anchors.right: parent.right
                    Accessible.name: parent.modelData
                    on: parent.index ? view.timecode : view.grid
                    onToggled: value => { if (parent.index) view.timecode = value; else view.grid = value }
                }
            }
        }
        Text {
            visible: !view.compact
            width: parent.width
            height: Math.ceil(implicitHeight)
            wrapMode: Text.Wrap
            text: "Guides stay out of exports."
            font.family: Theme.family
            font.pixelSize: 12
            color: Theme.textDim
        }
        Item {
            width: parent.width
            height: view.compact ? 16 : 40
            Text {
                id: peakTitle
                visible: view.compact
                text: "Track peak"
                font.family: Theme.family
                font.pixelSize: 12
                color: Theme.textDim
                anchors.verticalCenter: parent.verticalCenter
            }
            FormaPeaks {
                anchors.left: parent.left
                anchors.leftMargin: view.compact ? peakTitle.width + 10 : 0
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                height: compact ? 6 : 40
                level: view.peak
                compact: view.compact
                label: "Highest track peak"
            }
        }
        Grid {
            id: actions
            readonly property bool iconsOnly: width < 426 && view.height < 405
            columns: width >= 426 || iconsOnly ? 3 : 1
            width: parent.width
            spacing: 6
            component Action: Btn {
                required property string label
                Accessible.name: label
                text: actions.iconsOnly ? "" : label
                width: (actions.width - (actions.columns - 1) * actions.spacing) / actions.columns
                forma: Theme.editorOptIn
            }
            Action {
                label: "Save frame"
                icon: "camera"
                tip: "Save the current source frame as a PNG and copy it"
                enabled: !view.unavailable
                onClicked: view.frameWanted()
            }
            Action {
                label: "Copy original"
                icon: "copy"
                tip: "Copy original including removed footage and original audio"
                enabled: !view.unavailable
                onClicked: view.copyOriginal()
            }
            Action {
                label: "Show folder"
                icon: "folder"
                tip: "Show folder"
                enabled: !!view.entry?.path
                onClicked: view.showFolder()
            }
        }
        Text {
            visible: view.compact
            topPadding: 5
            width: parent.width
            text: "Guides stay out of exports."
            font.family: Theme.family
            font.pixelSize: 12
            color: Theme.textDim
        }
        ClipNameLabel {
            id: sourceLabel
            sourceOnly: true
            visible: !view.unavailable && hasStamp
            width: parent.width
            height: Math.ceil(metadata.font.pixelSize * 1.5)
            title: game
            game: view.entry?.game || ""
            savedAt: view.entry?.savedAt || 0
            font: metadata.font
            Accessible.role: Accessible.StaticText
            Accessible.name: view.source
            HoverHandler { id: sourceHover }
            Tip { shown: sourceHover.hovered; text: view.source }
        }
        Text {
            id: metadata
            width: parent.width
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            text: view.unavailable ? "Recording unavailable" : view.entry ?
                (sourceLabel.hasStamp && !view.unavailable ? "" : view.source + (view.height < 330 && view.width >= 426 ? "   ·   " : "\n")) +
                view.entry.width + " × " + view.entry.height + "   ·   " + Math.round(view.entry.fps * 100) / 100 + " fps   ·   " +
                Theme.timecode(view.entry.seconds) + "   ·   " + Theme.size(view.entry.bytes) : ""
            color: view.unavailable ? Theme.warnWords : Theme.textDim
            font.family: Theme.family
            font.pixelSize: 13
            lineHeight: 1.25
        }
    }
    Rectangle {
        parent: view
        visible: view.visibleArea.heightRatio < 1
        width: 3
        height: view.visibleArea.heightRatio * view.height
        y: view.visibleArea.yPosition * view.height
        anchors.right: parent.right
        radius: 2
        color: Theme.textFaint
    }
}
