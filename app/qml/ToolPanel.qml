import QtQuick
import Zenith

// The opt-in sidebar keeps clips, files and monitor guides above the export
// dock. The classic editor still shows clip details below its export settings.
Item {
    id: panel
    property var entry: null
    // A rename through this window does not change SQLite data_version.
    // Bind the open row to the same committed title as the editor.
    required property string currentTitle
    readonly property alias feedView: feed
    // The editor's state, for whether anything is changed.
    property var edit: null

    signal say(string message)
    signal copyOriginal()
    // The frame that is showing is to be kept as a picture.
    signal frameWanted()
    // Another clip is to be opened in this one's place.
    signal clipWanted(var clip)

    // Kept among the favourites: the library reads it again when the editor closes.
    property bool favorite: entry ? !!entry.favorite : false
    // The library's clips, newest first.
    property var clips: []
    property var version: -1
    function refresh() {
        version = Library.dataVersion()
        Library.listAsync("{}", -1)
    }
    Component.onCompleted: refresh()
    Timer {
        interval: 4000
        running: panel.visible
        repeat: true
        onTriggered: if (panel.version !== Library.dataVersion()) { panel.refresh() }
    }
    Connections {
        target: Library
        function onListed(serial, text) {
            if (serial !== -1) { return }
            const list = JSON.parse(text)
            if (list.error) { panel.say(list.error) } else { panel.clips = list }
        }
    }

    // A tall panel has room: its lines, words and buttons are bigger.
    // With a result visible at the minimum window size, replace the
    // facts card by one line so the clip list still has room to scroll.
    readonly property bool compact: height < 390
    readonly property bool tall: height >= 620
    readonly property int row: tall ? 40 : 30
    readonly property int pad: 14

    readonly property bool forma: Theme.editorOptIn || Qt.application.arguments.includes("--forma-export")
    component Act: Btn { forma: panel.forma; width: (panel.width - 2 * panel.pad - 8) / 2; implicitHeight: panel.tall ? 40 : 32 }

    property int tab: 0
    readonly property alias tabItems: tabLabels
    property bool unavailable: false
    property real peak: 0
    property alias grid: preview.grid
    property alias frameShape: preview.frameShape
    property alias timecode: preview.timecode
    readonly property alias previewTools: preview
    property alias filterText: filter.text
    // Use larger thumbnails when the whole library still fits. A manual
    // change takes precedence for the rest of the editing session.
    property bool largeCards: Theme.editorOptIn && clips.length > 0 && height >= 620 &&
                              clips.length * (Math.round((width - 14) * 9 / 16) + 55) <= height - 94
    property bool allFiles: false
    property string folder: ""
    function directory(path) { return path.replace(/[\\/][^\\/]*$/, "") }
    readonly property var files: {
        if (tab !== 1) return []
        const query = filter.text.trim().toLowerCase()
        return clips.filter(c => {
            const title = c.id === entry?.id ? currentTitle : c.title
            return (!folder || directory(c.path) === folder) &&
                (c.path.toLowerCase().includes(query) || title.toLowerCase().includes(query))
        })
    }
    readonly property var folders: {
        if (tab !== 1 || allFiles || folder || filter.text.trim()) return []
        const counts = new Map()
        for (const clip of files) {
            const path = directory(clip.path)
            counts.set(path, (counts.get(path) || 0) + 1)
        }
        return Array.from(counts, ([path, count]) => ({path, count}))
    }
    property bool favoritesOnly: false
    function showFolder(path) {
        const dir = directory(path)
        if (!dir || !Qt.openUrlExternally(Library.fileUrl(dir))) say("Could not open this recording’s folder.")
    }
    function pageClips(direction) {
        feed.cancelFlick()
        const next = Math.max(0, Math.min(feed.count - 1, feed.first + direction * feed.pageSize))
        feed.positionViewAtIndex(next, ListView.Beginning)
    }
    function star() {
        const error = Library.setFavorite(entry.id, !favorite)
        if (error) say(error)
        else favorite = !favorite
    }
    function selectTab(index) {
        tab = index
        tabLabels.itemAt(index).forceActiveFocus(Qt.TabFocusReason)
    }
    Item {
        id: tabs
        visible: Theme.editorOptIn
        width: parent.width; height: 38
        Repeater {
            id: tabLabels
            model: ["Clips", "Files", "Preview"]
            Text {
                required property int index
                id: tabLabel
                required property string modelData
                width: tabs.width/3; height: tabs.height
                x: index * width
                text: modelData
                color: Theme.moonrise ? selection.labelColor : panel.tab === index || hit.containsMouse ? Theme.text : Theme.textDim
                MoonriseSelection {
                    id: selection
                    z: -1
                    anchors.fill: parent
                    anchors.leftMargin: 1; anchors.rightMargin: 1
                    anchors.topMargin: 2; anchors.bottomMargin: 2
                    visible: Theme.moonrise
                    selected: panel.tab === tabLabel.index
                    hovered: hit.containsMouse
                    reducedMotion: Theme.quiet
                    ink: selected || hovered ? Theme.text : Theme.textDim
                    paper: Theme.bg
                    accent: Theme.accent
                }
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                font.family: Theme.family; font.pixelSize: 16; font.weight: Font.DemiBold
                activeFocusOnTab: activeFocus || panel.tab === index
                Accessible.role: Accessible.PageTab
                Accessible.selected: panel.tab === index
                Accessible.name: text
                Accessible.onPressAction: panel.selectTab(index)
                Keys.onPressed: event => {
                    if (event.key !== Qt.Key_Space && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter) return
                    event.accepted = true
                    if (!event.isAutoRepeat) panel.selectTab(index)
                }
                Keys.onRightPressed: panel.selectTab((index+1)%3)
                Keys.onLeftPressed: panel.selectTab((index+2)%3)
                MouseArea { id: hit; anchors.fill: parent; cursorShape: Qt.PointingHandCursor; hoverEnabled: true; onClicked: { panel.tab = index; panel.forceActiveFocus() } }
                FocusRing {}
            }
        }
        Rectangle {
            visible: !Theme.moonrise
            x: panel.tab * tabs.width/3 + 7
            y: 35
            width: tabs.width/3 - 14
            height: 3
            color: Theme.accent
            radius: 2
            Behavior on x { enabled: !Theme.quiet && !Theme.moonrise; NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
        }
    }
    Item {
        visible: Theme.editorOptIn && panel.tab === 0
        y: 38
        width: parent.width
        height: 56
        Text {
            x: 3
            width: parent.width - browse.width - 6
            anchors.verticalCenter: parent.verticalCenter
            text: feed.count > feed.pageSize && !truncatedRange ? (feed.first + 1) + "–" +
                Math.min(feed.first + feed.pageSize, feed.count) + " of " + feed.count :
                feed.count + (feed.count === 1 ? " clip" : " clips")
            readonly property bool truncatedRange: feed.count >= 10000 && width < 110
            elide: Text.ElideRight
            color: Theme.textDim
            font.family: Theme.family
            font.pixelSize: width < 100 ? 12 : 13
        }
        Row {
            id: browse
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            IconButton {
                shell: panel.forma
                icon: "grid"
                active: panel.largeCards
                tip: panel.largeCards ? "Compact thumbnails" : "Large thumbnails"
                onClicked: panel.largeCards = !panel.largeCards
            }
            IconButton {
                shell: panel.forma
                icon: "star"
                active: panel.favoritesOnly
                tip: panel.favoritesOnly ? "Show all clips" : "Favourites only"
                onClicked: panel.favoritesOnly = !panel.favoritesOnly
            }
            IconButton {
                shell: panel.forma
                icon: "back"
                tip: "Previous clips"
                enabled: !feed.atYBeginning
                onClicked: panel.pageClips(-1)
            }
            IconButton {
                shell: panel.forma
                icon: "next"
                tip: "More clips"
                enabled: !feed.atYEnd
                onClicked: panel.pageClips(1)
            }
        }
    }

    Item {
        visible: Theme.editorOptIn && panel.tab === 1
        y: 49
        width: parent.width
        height: 34
        FormaSkin { kind: "search"; active: parent.visible; model: ({focus: filter.activeFocus}) }
        TextInput {
            id: filter
            anchors.left: parent.left
            anchors.leftMargin: 36
            anchors.right: clear.left
            height: parent.height
            verticalAlignment: TextInput.AlignVCenter
            clip: true
            activeFocusOnTab: true
            selectByMouse: true
            color: Theme.text
            selectionColor: Theme.action
            selectedTextColor: Theme.actionInk
            font.family: Theme.family
            font.pixelSize: Theme.body
            Accessible.name: "Filter files"
            Keys.onEscapePressed: { text = ""; panel.forceActiveFocus() }
            onAccepted: panel.forceActiveFocus()
            Text {
                visible: !filter.text && !filter.activeFocus
                anchors.verticalCenter: parent.verticalCenter
                text: "Filter files"
                font: filter.font
                color: Theme.textDim
            }
            FocusRing {}
        }
        IconButton {
            id: clear
            anchors.right: parent.right
            shell: visible
            icon: "x"
            tip: "Clear filter"
            visible: !!filter.text
            onClicked: { filter.text = ""; filter.forceActiveFocus() }
        }
    }
    Item {
        visible: Theme.editorOptIn && panel.tab === 1
        width: parent.width
        y: 89
        height: 34
        IconButton {
            id: backFolder
            visible: !!panel.folder
            shell: visible
            icon: "back"
            tip: "All folders"
            onClicked: { panel.folder = ""; panel.forceActiveFocus() }
        }
        Text {
            x: backFolder.visible ? backFolder.width : 6
            width: parent.width - x - fileModes.width - 4
            anchors.verticalCenter: parent.verticalCenter
            text: panel.folder ? panel.folder.split(/[\\/]/).pop() : directories.visible ? "Folders" : "Files"
            textFormat: Text.PlainText
            elide: Text.ElideMiddle
            font.family: Theme.family
            font.pixelSize: 13
            color: Theme.textDim
        }
        Row {
            id: fileModes
            anchors.right: parent.right
            IconButton {
                shell: visible
                active: directories.visible
                icon: "folder"
                tip: "Browse folders"
                onClicked: { panel.folder = ""; panel.allFiles = false; filter.text = "" }
            }
            IconButton {
                shell: visible
                active: !directories.visible
                icon: "list"
                tip: "List all files"
                onClicked: { panel.folder = ""; panel.allFiles = true }
            }
        }
    }
    ListView {
        id: directories
        visible: Theme.editorOptIn && panel.tab === 1 && !panel.allFiles && !panel.folder && !filter.text.trim()
        y: 128; width: parent.width; height: Math.max(0, parent.height - y)
        clip: true
        model: panel.folders
        onCurrentItemChanged: if (activeFocus && currentItem) currentItem.forceActiveFocus(Qt.TabFocusReason)
        delegate: Rectangle {
            required property var modelData
            width: directories.width; height: 38; radius: 8
            color: choose.containsMouse ? Theme.raised : "transparent"
            activeFocusOnTab: activeFocus || directories.currentIndex === index
            Keys.onUpPressed: directories.decrementCurrentIndex()
            Keys.onDownPressed: directories.incrementCurrentIndex()
            Accessible.role: Accessible.Button
            Accessible.name: modelData.path + ", " + modelData.count + " clips"
            function enter() { panel.forceActiveFocus(); panel.folder = modelData.path }
            Accessible.onPressAction: enter()
            Keys.onPressed: event => {
                if (event.key !== Qt.Key_Space && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter) return
                event.accepted = true
                if (!event.isAutoRepeat) enter()
            }
            onActiveFocusChanged: if (activeFocus) directories.positionViewAtIndex(index,ListView.Contain)
            required property int index
            Item {
                width: 32; height: 32; anchors.verticalCenter: parent.verticalCenter
                FormaSkin { kind: "shellAction"; model: ({ icon: "folder" }); over: choose.containsMouse ? 1 : 0 }
            }
            Text {
                x: 36; width: parent.width-82; anchors.verticalCenter: parent.verticalCenter
                text: parent.modelData.path.split(/[\\/]/).pop(); textFormat: Text.PlainText
                elide: Text.ElideMiddle; color: Theme.text; font.family: Theme.family; font.pixelSize: 14
            }
            Text {
                anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                text: parent.modelData.count; color: Theme.textDim; font.family: Theme.family; font.pixelSize: 13
            }
            MouseArea { id: choose; anchors.fill: parent; cursorShape: Qt.PointingHandCursor; hoverEnabled: true; onClicked: parent.enter() }
            Tip { shown: choose.containsMouse; text: parent.modelData.path }
            FocusRing {}
        }
    }
    PreviewTools {
        id: preview
        visible: Theme.editorOptIn && panel.tab === 2
        y: 46
        width: parent.width
        height: Math.max(0, parent.height - y)
        entry: panel.entry
        peak: panel.peak
        unavailable: panel.unavailable
        onFrameWanted: panel.frameWanted()
        onCopyOriginal: panel.copyOriginal()
        onShowFolder: panel.showFolder(panel.entry.path)
    }
    Text {
        visible: Theme.editorOptIn && panel.tab !== 2 && !(directories.visible ? directories.count : feed.count)
        y: panel.tab === 1 ? 132 : 94
        width: panel.width
        wrapMode: Text.Wrap
        text: panel.tab === 0 && panel.favoritesOnly ? "No favourite clips" :
              panel.tab === 1 && filter.text ? "No matching files" : "No clips here"
        font.family: Theme.family
        font.pixelSize: 14
        color: Theme.textDim
        horizontalAlignment: Text.AlignHCenter
    }

    Column {
        id: own
        visible: !Theme.editorOptIn
        width: parent.width
        PanelTitle { forma: panel.forma; visible: !panel.compact; text: "Clip" }
        Item { visible: !panel.compact; width: 1; height: 10 }
        Text {
            visible: panel.compact
            x: panel.pad
            width: parent.width - 2 * panel.pad
            height: 26
            verticalAlignment: Text.AlignVCenter
            color: Theme.textDim
            font.family: Theme.family
            font.pixelSize: Theme.small
            elide: Text.ElideRight
            text: panel.entry ? panel.entry.width + "×" + panel.entry.height + "  ·  " + Math.round(panel.entry.fps)
                + " fps  ·  " + Theme.timecode(panel.entry.seconds) + "  ·  " + Theme.size(panel.entry.bytes) : ""
        }
        // What it is, on a card as a group of settings is. The game and
        // the day are over the picture already, and what is kept is
        // beside the playhead's time.
        Rectangle {
            x: panel.pad
            width: parent.width - 2 * panel.pad
            visible: !panel.compact
            height: facts.height
            radius: panel.forma ? 12 : Theme.radiusLarge
            color: Theme.surface
            border.color: panel.forma ? "transparent" : Theme.line
            Column {
                id: facts
                width: parent.width
        Repeater {
            model: panel.entry ? [
                ["Picture", panel.entry.width + "×" + panel.entry.height + "  " + Math.round(panel.entry.fps) + " fps"],
                ["Length", Theme.timecode(panel.entry.seconds)],
                ["On disk", Theme.size(panel.entry.bytes)]
            ] : []
            Item {
                id: fact
                required property var modelData
                required property int index
                width: facts.width
                height: panel.row
                Rectangle { visible: !panel.forma && fact.index > 0; x: 1; width: parent.width - 2; height: 1; color: Theme.line; opacity: 0.6 }
                Text {
                    x: 12
                    anchors.verticalCenter: parent.verticalCenter
                    text: fact.modelData[0]
                    color: Theme.textDim
                    font.family: Theme.family
                    font.pixelSize: panel.tall ? Theme.body : Theme.small
                }
                Text {
                    anchors.right: parent.right
                    anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    text: fact.modelData[1]
                    textFormat: Text.PlainText
                    color: Theme.text
                    font.family: Theme.monoFamily
                    font.pixelSize: panel.tall ? 14 : 12
                    font.features: { "tnum": 1 }
                }
            }
        }
            }
        }
        Item {
            width: parent.width
            height: acts.height + 10
            Grid {
                id: acts
                x: panel.pad
                y: 10
                columns: 2
                spacing: 8
                Act {
                    icon: "star"
                    text: panel.favorite ? "Favourite ✓" : "Favourite"
                    tip: panel.favorite ? "Take it out of the favourites" : "Keep it among the favourites"
                    onClicked: {
                        const error = Library.setFavorite(panel.entry.id, !panel.favorite)
                        if (error) { panel.say(error) } else { panel.favorite = !panel.favorite }
                    }
                }
                Act { icon: "camera"; text: "Save frame"; tip: "Keep the frame that is showing as a PNG, beside the clip and on the clipboard"; onClicked: panel.frameWanted() }
                Act { icon: "copy"; text: "Copy original"; tip: "Includes removed footage and original audio"; onClicked: panel.copyOriginal() }
                Act { icon: "folder"; text: "Show folder"; tip: "Show its folder"; onClicked: Qt.openUrlExternally(Library.fileUrl(panel.entry.path.replace(/[\\/][^\\/]*$/, ""))) }
            }
        }
        PanelTitle { forma: panel.forma; text: "Library"; height: panel.compact ? 38 : implicitHeight }
        Item { width: 1; height: 8 }
    }

    // The other clips, in what room is left.
    ListView {
        id: feed
        visible: !Theme.editorOptIn || (panel.tab !== 2 && !directories.visible)
        anchors.top: Theme.editorOptIn ? parent.top : own.bottom
        anchors.topMargin: Theme.editorOptIn ? (panel.tab === 1 ? 128 : 94) : 0
        spacing: Theme.editorOptIn ? 4 : 0
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: !Theme.editorOptIn ? panel.clips : panel.tab === 1 ?
            panel.files :
            panel.favoritesOnly ? panel.clips.filter(c => c.id === panel.entry?.id ? panel.favorite : c.favorite) : panel.clips
        // Fit whole rows above the dock, including the three-row minimum window.
        readonly property int compactRows: Math.max(1, Math.min(Math.floor((height + spacing) / 58),
                                                                Math.max(4, Math.ceil((height + spacing) / 94))))
        readonly property int fileRows: Math.max(1, Math.floor((height + spacing) / 50))
        readonly property int cardHeight: !Theme.editorOptIn ? (panel.tall ? 64 : 50) :
            panel.largeCards && panel.tab === 0 ? Math.max(96, Math.round((parent.width - 14) * 9 / 16) + 51) :
            Math.max(46, Math.floor((height + spacing) / (panel.tab === 1 ? fileRows : compactRows)) - spacing)
        snapMode: Theme.editorOptIn ? ListView.SnapToItem : ListView.NoSnap
        readonly property int first: Math.max(0, Math.round((contentY - originY) / (cardHeight + spacing)))
        readonly property int pageSize: Math.max(1, Math.floor((height + spacing) / (cardHeight + spacing)))
        readonly property int here: panel.entry ? model.findIndex(c => c.id === panel.entry.id) : -1
        function automatic(game, title) {
            return title.startsWith(game) && /\d{4}-\d{2}-\d{2} \d{2}-\d{2}-\d{2}( \(\d+\))?$/.test(title)
        }
        // Compute once per list, not once per visible delegate.
        readonly property var repeatedGames: {
            const repeated = new Set()
            if (!Theme.editorOptIn || panel.tab !== 0) return repeated
            const seen = new Set()
            for (const clip of model) {
                if (!automatic(clip.game, clip.id === panel.entry?.id ? panel.currentTitle : clip.title)) continue
                if (seen.has(clip.game)) repeated.add(clip.game)
                seen.add(clip.game)
            }
            return repeated
        }
        function placeCurrent() {
            if (here < 0 || !visible) return
            if (Theme.editorOptIn) positionViewAtIndex(Math.max(0, here - Math.floor(pageSize / 2)), ListView.Beginning)
            else positionViewAtIndex(here, ListView.Center)
        }
        onHereChanged: placeCurrent()
        onVisibleChanged: if (visible && Theme.editorOptIn) Qt.callLater(placeCurrent)
        // Both metrics usually change together. Reposition only once,
        // after the new row sizes are known, without interrupting a flick.
        function keepCurrentVisible() {
            if (visible && here >= 0 && !moving) positionViewAtIndex(here, ListView.Contain)
        }
        onCardHeightChanged: Qt.callLater(keepCurrentVisible)
        onHeightChanged: Qt.callLater(keepCurrentVisible)
        delegate: Rectangle {
            id: other
            required property var modelData
            required property int index
            readonly property bool on: index === feed.here
            readonly property string displayTitle: on ? panel.currentTitle : modelData.title
            readonly property bool expanded: Theme.editorOptIn && panel.tab === 0 && panel.largeCards
            readonly property bool missing: Theme.editorOptIn && on && panel.unavailable
            readonly property bool autoNamed: feed.automatic(modelData.game, displayTitle)
            readonly property bool dateFirst: autoNamed && feed.repeatedGames.has(modelData.game)
            readonly property string dateLabel: Theme.day(modelData.savedAt) + " " + Theme.clock(modelData.savedAt)
            property string thumb: ""
            // Hovering a thumbnail is a read of the cached strip, never a seek.
            readonly property bool inspecting: Theme.editorOptIn && !missing && otherArea.containsMouse &&
                otherArea.mouseX >= shot.x && otherArea.mouseX < shot.x + shot.width &&
                otherArea.mouseY >= shot.y && otherArea.mouseY < shot.y + shot.height
            readonly property real fraction: Math.min(1, Math.max(0, (otherArea.mouseX - shot.x) / shot.width))
            x: Theme.editorOptIn ? 0 : 8
            width: feed.width - 2*x
            height: feed.cardHeight
            radius: panel.forma ? 10 : Theme.radius
            color: on ? (Theme.moonrise ? Theme.surface : Theme.raised) : otherArea.containsMouse ? (Theme.moonrise ? Theme.raised : Theme.surface) : "transparent"
            Behavior on color { ColorAnimation { duration: Theme.quick } }
            property string asked: ""
            property var askedId: null
            function loadThumb() {
                if (!modelData || (asked === modelData.path && askedId === modelData.id)) return
                if (asked && !thumb) Media.thumbnailUnwanted(asked)
                asked = modelData.path
                askedId = modelData.id
                thumb = Media.thumbnail(asked, modelData.seconds)
            }
            onModelDataChanged: loadThumb()
            Component.onCompleted: loadThumb()
            Component.onDestruction: if (asked && !thumb) Media.thumbnailUnwanted(asked)
            Connections {
                target: Media
                function onThumbnailReady(path, file) { if (path === other.modelData.path) { other.thumb = file } }
            }
            activeFocusOnTab: true
            onActiveFocusChanged: if (activeFocus) { feed.positionViewAtIndex(index, ListView.Contain) }
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Up || event.key === Qt.Key_Down) {
                    const next = index + (event.key === Qt.Key_Up ? -1 : 1)
                    if (next >= 0 && next < feed.count) {
                        feed.currentIndex = next
                        if (feed.currentItem) feed.currentItem.forceActiveFocus(Qt.TabFocusReason)
                    }
                    event.accepted = true
                    return
                }
                if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                    if (!event.isAutoRepeat && !other.on) { panel.clipWanted(other.modelData) }
                    event.accepted = true
                }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: displayTitle + ", " + modelData.game + ", " + Theme.duration(modelData.seconds) + (on ? ", open" : "")
            Accessible.description: panel.tab === 1 && Theme.moonrise && !other.missing ? Theme.size(other.modelData.bytes) : ""
            Accessible.onPressAction: if (!other.on) { panel.clipWanted(other.modelData) }
            Rectangle { visible: !Theme.editorOptIn && other.on; width: 3; height: 18; radius: 2; color: Theme.accent; anchors.verticalCenter: parent.verticalCenter }
            MouseArea {
                id: otherArea
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: other.on ? Qt.ArrowCursor : Qt.PointingHandCursor
                onClicked: if (!other.on) { panel.clipWanted(other.modelData) }
            }
            Rectangle {
                id: shot
                x: Theme.editorOptIn ? 7 : 10
                y: other.expanded ? 7 : Math.round((parent.height - height) / 2)
                height: other.expanded ? Math.round((parent.width - 14) * 9 / 16) :
                        Theme.editorOptIn ? (panel.tab === 1 ? 26 : 38) : parent.height - 12
                width: other.expanded ? parent.width - 14 : Math.round(height * 16 / 9)
                radius: Theme.editorOptIn ? 6 : 2
                color: "#000000"
                clip: true
                Image {
                    id: still
                    anchors.fill: parent
                    source: other.thumb ? Library.fileUrl(other.thumb) : ""
                    fillMode: Theme.editorOptIn ? Image.PreserveAspectFit : Image.PreserveAspectCrop
                    asynchronous: true
                    opacity: status === Image.Ready && !other.missing ? 1 : 0
                    Behavior on opacity { NumberAnimation { duration: Theme.smooth } }
                }
                Text {
                    anchors.centerIn: parent
                    visible: Theme.editorOptIn && (other.missing || still.status !== Image.Ready)
                    text: other.missing ? "—" : "…"
                    color: Theme.textDim
                    font.family: Theme.family
                }
                CardPreview {
                    id: hoverPreview
                    anchors.fill: parent
                    path: other.inspecting ? other.modelData.path : ""
                    clipId: other.modelData.id
                    seconds: other.modelData.seconds
                    fraction: other.fraction
                }
                Rectangle {
                    visible: Theme.editorOptIn
                    anchors.fill: parent
                    anchors.margins: -8
                    color: "transparent"
                    radius: shot.radius + 8
                    border.width: 8
                    border.color: other.on || otherArea.containsMouse ? other.color :
                        Theme.backdropAt((feed.mapToItem(null,0,0).y + other.y - feed.contentY + shot.y + shot.height/2) /
                                         Math.max(1, panel.Window.height))
                }
                Rectangle {
                    visible: hoverPreview.ready
                    anchors.bottom: parent.bottom
                    height: 2
                    width: other.fraction * parent.width
                    color: Theme.accent
                }
            }
            Column {
                x: other.expanded ? shot.x : shot.x + shot.width + 10
                width: Math.max(0, parent.width - x - 10)
                y: other.expanded ? shot.y + shot.height + 5 : Math.round((parent.height - height) / 2)
                spacing: 2
                Text {
                    width: parent.width
                    elide: Theme.editorOptIn ? Text.ElideMiddle : Text.ElideRight
                    text: !Theme.editorOptIn ? other.displayTitle : panel.tab === 1 ?
                        other.modelData.path.split(/[\\/]/).pop() : other.dateFirst ? other.dateLabel :
                        other.autoNamed ? other.modelData.game : other.displayTitle
                    textFormat: Text.PlainText
                    color: Theme.editorOptIn ? (other.on ? Theme.accentWords : Theme.text) : other.on ? Theme.text : Theme.textDim
                    font.family: Theme.family
                    font.pixelSize: Theme.editorOptIn ? 14 : panel.forma ? 13 : panel.tall ? 13 : 12
                    font.weight: Font.DemiBold
                }
                Item {
                    width: parent.width
                    height: detail.implicitHeight
                    Text {
                        id: metric
                        visible: Theme.moonrise && !other.missing && !hoverPreview.ready
                        anchors.right: parent.right
                        anchors.baseline: detail.baseline
                        text: panel.tab === 1 ? Theme.size(other.modelData.bytes) : Theme.duration(other.modelData.seconds)
                        font: detail.font
                        color: Theme.textFaint
                        Accessible.ignored: true
                    }
                    Text {
                        id: detail
                        width: Math.max(0, parent.width - (metric.visible ? metric.width + 8 : 0))
                        elide: Text.ElideRight
                        text: {
                            const clip = other.modelData
                            const date = Theme.day(clip.savedAt) + " " + Theme.clock(clip.savedAt)
                            if (!Theme.editorOptIn) return Theme.duration(clip.seconds) + "  ·  " + date
                            if (other.missing) return "Unavailable"
                            if (hoverPreview.ready) return Theme.timecode(other.fraction * clip.seconds)
                            if (Theme.moonrise) {
                                if (panel.tab === 0 && (other.dateFirst || !other.autoNamed)) return clip.game
                                return new Date(clip.savedAt * 1000).toLocaleString(Qt.locale(), "d MMM HH:mm")
                            }
                            if (other.dateFirst) return clip.game + "   ·   " + Theme.duration(clip.seconds)
                            if (width < 155 && (panel.tab === 1 || other.autoNamed)) {
                                return new Date(clip.savedAt * 1000).toLocaleString(Qt.locale(), "d MMM HH:mm")
                            }
                            if (panel.tab === 1) return date + "   ·   " + Theme.size(clip.bytes)
                            if (other.autoNamed) return date + "   ·   " + Theme.duration(clip.seconds)
                            return clip.seconds.toFixed(2) + " s"
                        }
                        textFormat: Text.PlainText
                        color: Theme.textFaint
                        font.family: Theme.family
                        font.pixelSize: panel.forma ? Theme.small : 11
                    }
                }
            }
            Tip {
                shown: Theme.editorOptIn && otherArea.containsMouse && !other.inspecting
                text: panel.tab === 1 ? other.modelData.path : other.displayTitle + "  ·  " + Theme.duration(other.modelData.seconds)
            }
            FocusRing { anchors.margins: -1; radius: other.radius + 1 }
        }
    }
}
