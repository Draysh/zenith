import QtQuick
import QtQuick.Dialogs
import Zenith

// The settings. A change is kept and reaches the recorder as it is made.
FocusScope {
    id: page
    signal closed()
    signal say(string message)
    // The welcome's steps, again.
    signal welcome()
    signal restartRequested()
    readonly property alias folderField: destination
    readonly property alias saveBlocked: draft.open
    readonly property alias cfg: draft.cfg
    function discardSettings() { draft.discard() }
    function set(section, key, value) { draft.set(section, key, value) }
    function flush() {
        if (picker.open) picker.close()
        // Focusing the enclosing FocusScope leaves its TextInput active.
        // Commit it synchronously on Back, Escape and ordinary window close.
        const item = page.Window.window?.activeFocusItem
        if (page.activeFocus && item) { item.focus = false }
        return draft.flush()
    }
    SettingsDraft {
        id: draft
        onSay: message => page.say(message)
        onLeave: page.closed()
    }

    // The monitors and codecs arrive a moment after the page opens.
    property var machine: JSON.parse(Settings.machine())
    property bool openGames: false
    readonly property Item activeSection: Theme.liquid ? sidebar.sections[sidebar.current]?.group ?? null : null
    property real cacheBytes: -1
    property bool cacheBusy: true
    readonly property bool modal: addGame.open || draft.open || picker.open || report.open
    function cacheSize() {
        if (cacheBusy) return "Checking…"
        if (cacheBytes < 0) return "Size unavailable"
        if (cacheBytes < 1000) return cacheBytes + " B"
        return cacheBytes < 1000000 ? Math.ceil(cacheBytes / 1000) + " KB"
                                   : (cacheBytes / 1000000).toFixed(2) + " MB"
    }
    Component.onCompleted: {
        Settings.refreshAudio()
        Settings.inspectPreviews(false)
        if (openGames) Qt.callLater(openGameSection)
    }
    // Moonrise shows one section at a time; the others are all on one page.
    function onPage(group) { return !Theme.moonrise || sidebar.sections[sidebar.place]?.group === group }
    // A whole theme at once: every colour that differs is set.
    function wear(palette) {
        for (const key of ["accent", "action", "background", "line"]) {
            const value = palette[key] || ""
            if ((page.cfg[Theme.paletteKey][key] || "") !== value) { page.set(Theme.paletteKey, key, value) }
        }
    }
    function openGameSection() {
        if (Theme.liquid) sidebar.showGroup(gamesGroup)
        else sidebar.reveal(gamesGroup, -1)
    }
    readonly property var estimate: { machine; return JSON.parse(Settings.estimate(JSON.stringify(cfg))) }
    Connections {
        target: Settings
        function onMachineReady() { page.machine = JSON.parse(Settings.machine()) }
        function onPreviewsReady(bytes, cleared, failed) {
            page.cacheBytes = bytes
            page.cacheBusy = false
            if (cleared) page.say(failed ? "Some cached previews could not be cleared." : "Preview cache cleared.")
        }
    }
    // Voice chat has a track of its own: the game sound is then picked by
    // app, not by speaker.
    readonly property bool splitChat: cfg.audio.chat && cfg.audio.voice_apps.length > 0
    // A named input is never silently replaced by another microphone.
    function withChosen(devices, chosen, input = false) {
        const choices = devices.slice()
        if (input && !choices.some(d => d.name === "default_input")) {
            choices.unshift({ name: "default_input", label: "The default microphone" })
        }
        if (!choices.some(d => d.name === chosen)) {
            choices.push({ name: chosen, label: input ? "Paused while unavailable · " + chosen
                : "Default output in use · " + chosen + " unavailable" })
        }
        return choices
    }
    // What the recorder says about the clip key once it has tried to take
    // it: another program may hold the combination already.
    property string keyTrouble: ""
    // On Linux the desktop holds the key for the recorder: the one it gave,
    // and why there is none when it gave none.
    property string keyHeld: ""
    property string keyMissing: ""
    // The file of the desktop's own settings that holds the key. Zenith does
    // not change those, so there is nothing to pick here.
    property string keySetIn: ""
    // The desktop may keep the key it gave before, whatever is picked here.
    readonly property bool keyKept: /^[A-Za-z0-9+]+$/.test(keyHeld) && !!page.cfg.capture.hotkey && keyHeld.toLowerCase() !== page.cfg.capture.hotkey.toLowerCase()
    Timer { id: keyCheck; interval: 1500; onTriggered: Recorder.poll() }
    Connections {
        target: Recorder
        function onStatusReady(status) {
            const s = JSON.parse(status)
            page.keyTrouble = s.detail && /hotkey|key/i.test(s.detail) && s.state !== "failed" ? s.detail : ""
            page.keyHeld = s.hotkey || ""
            page.keyMissing = s.hotkeyMissing || ""
            page.keySetIn = s.hotkeySetIn || ""
        }
    }
    // How things stand with new versions.
    property var up: JSON.parse(Updates.status())
    // Zenith's page, where its versions are put out.
    readonly property string github: "https://github.com/Draysh/zenith-releases"
    Connections {
        target: Updates
        function onChanged() { page.up = JSON.parse(Updates.status()) }
    }
    // The patch notes of this version are folded away until asked for.
    // (`--notes` opens the page with them out, for a look without a person.)
    property bool showNotes: Qt.application.arguments.indexOf("--notes") >= 0
    // Leaving: a field still being typed in is kept first.
    function leave() {
        if (flush()) { page.closed() }
    }

    // The colours are seen as they are picked.
    onCfgChanged: {
        Theme.use(cfg[Theme.paletteKey])
        Theme.reduceMotion = cfg.appearance.reduce_motion
    }
    // What each quality means, and what a minute of it comes to on this
    // monitor at the size and frame rate chosen.
    readonly property var qualities: {
        machine
        const words = {
            low: "Small files. Fast motion and fine detail break up into blocks.",
            medium: "Good for sharing. Fast motion looks a little soft.",
            high: "Sharp in almost every game. The usual choice.",
            ultra: "As close to the game as it gets. Hard to tell from High unless a lot moves at once."
        }
        return ["low", "medium", "high", "ultra"].map(key => {
            const trial = JSON.parse(JSON.stringify(cfg))
            trial.capture.quality = key
            const e = JSON.parse(Settings.estimate(JSON.stringify(trial)))
            return {
                key: key,
                label: key.charAt(0).toUpperCase() + key.slice(1),
                words: words[key],
                videoMbps: (e.kbps || 0) / 1000,
                megabytes: ((e.kbps || 0) + 128 * (e.tracks || 0)) * 60 / 8 / 1000
            }
        })
    }
    // The formats this graphics card records, the one to suggest first.
    readonly property var formats: {
        const kinds = [
            { key: "av1", label: "AV1", words: "The smallest clips, and the least memory. Some older programs cannot open it." },
            { key: "h264", label: "H.264", words: "Opens everywhere. Choose it if you send clips as they are, without exporting." },
            { key: "hevc", label: "HEVC", words: "Only a little smaller than H.264, and many apps cannot open it. Rarely worth it." }
        ]
        return kinds.filter(c => machine.codecs.indexOf(c.key) >= 0 || c.key === cfg.capture.codec || c.key === "h264").map(c => {
            const trial = JSON.parse(JSON.stringify(cfg))
            trial.capture.codec = c.key
            const e = JSON.parse(Settings.estimate(JSON.stringify(trial)))
            const missing = machine.known && machine.recorder && machine.codecs.indexOf(c.key) < 0
            return {
                key: c.key,
                label: c.label,
                best: c.key === machine.best,
                tag: missing ? "Not on your graphics card" : "",
                words: c.words,
                videoMbps: (e.kbps || 0) / 1000,
                megabytes: ((e.kbps || 0) + 128 * (e.tracks || 0)) * 60 / 8 / 1000
            }
        })
    }
    function lengthWords(seconds) {
        if (seconds < 60) { return seconds + " seconds" }
        const m = Math.floor(seconds / 60)
        const s = seconds % 60
        return m + (m === 1 ? " minute" : " minutes") + (s ? " " + s + " s" : "")
    }
    function sizeOptions() {
        const options = [
            { key: "native", label: "Native" },
            { key: "2560x1440", label: "1440p" },
            { key: "1920x1080", label: "1080p" },
            { key: "1280x720", label: "720p" }
        ]
        if (!options.some(o => o.key === cfg.capture.resolution)) {
            options.push({ key: cfg.capture.resolution, label: cfg.capture.resolution })
        }
        return options
    }

    FolderDialog {
        id: folderDialog
        title: "Clip folder"
        currentFolder: Library.fileUrl(page.cfg.library.dir)
        onAccepted: page.set("library", "dir", Library.localPath(selectedFolder.toString()))
    }

    Connections {
        target: page.Window.window
        function onActiveFocusItemChanged() {
            const item = page.Window.window.activeFocusItem
            const view = scroller
            for (let p = item; p; p = p.parent) {
                if (p !== view.contentItem) { continue }
                if (header.jumping) return
                if (Theme.liquid) {
                    glide.stop()
                    sidebar.target = -1
                    for (let group = item; group && group !== view.contentItem; group = group.parent) {
                        const index = sidebar.sections.findIndex(section => section.group === group)
                        if (index >= 0) { sidebar.target = index; break }
                    }
                }
                const top = item.mapToItem(view.contentItem, 0, 0).y
                view.contentY = Math.max(0, Math.min(top - 10, Math.max(view.contentY, top + item.height + 10 - view.height)))
                return
            }
        }
    }
    focus: true
    Keys.onEscapePressed: page.leave()
    Component.onDestruction: draft.flush()

    // A settings edit ends before a pointer activates another control.
    // In particular, Browse must not leave the old typed path focused
    // and overwrite the folder returned by the dialog on the next blur.
    Item {
        anchors.fill: parent
        z: 1
        readonly property Item editing: destination.editing ? destination :
            voiceApps.editing ? voiceApps : clipKey.listening ? clipKey : linuxKey.listening ? linuxKey :
            highlightChoice.editingField || controlChoice.editingField || backgroundChoice.editingField || lineChoice.editingField
        // Observe passively through release. Hiding this item on blur
        // cancels the very click that should activate the next control.
        visible: Theme.liquid
        PointHandler {
            target: null
            onActiveChanged: {
                const field = parent.editing
                if (!active || !field || field.contains(field.mapFromItem(parent, point.position))) return
                const item = page.Window.window?.activeFocusItem
                if (item) item.focus = false
            }
        }
    }

    // Keep controls within reading distance of their labels on large displays.
    readonly property real gutter: !Theme.liquid ? 0 : Math.max(width < 1100 ? 12 : 24, Math.floor((width - 1344) / 2))
    readonly property real gap: width < 1100 ? 16 : 32

    Item {
        id: header
        property bool jumping: false
        // Everything under the sheet waits for it: no key or Tab reaches it.
        enabled: !page.modal
        height: Theme.liquid ? 64 : 56
        width: parent.width
        IconButton {
            shell: Theme.liquid
            id: back
            x: Theme.liquid ? page.gutter : 16
            anchors.verticalCenter: parent.verticalCenter
            icon: "back"
            tip: "Back (Esc)"
            onClicked: page.leave()
        }
        MoonriseHeading {
            anchors.left: back.right
            anchors.leftMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            text: "Settings"
            color: Theme.liquid ? Theme.text : Theme.accentWords
            moonrise: Theme.moonrise
            displayFamily: ""
            bodyFamily: Theme.family
            classicFamily: Theme.titleFamily
            classicSize: Theme.liquid ? 23 : 26
            displaySize: 24
            classicWeight: Theme.liquid ? Font.DemiBold : Font.Normal
            classicCaps: Theme.liquid ? Font.MixedCase : Font.AllUppercase
        }
        MediaSpecs {
            visible: Theme.moonrise
            anchors.right: parent.right
            anchors.rightMargin: page.gutter
            anchors.verticalCenter: parent.verticalCenter
            specs: visible ? [
                { icon: "cinema", label: (page.estimate.width || "?") + " × " + (page.estimate.height || "?") },
                { icon: "film", label: page.cfg.capture.fps + " fps" },
                { icon: "tracks", label: ((page.estimate.kbps || 0) / 1000).toFixed(1) + " Mbit/s" }
            ] : []
        }
        Text {
            visible: Theme.liquid && !Theme.moonrise
            anchors.right: parent.right
            anchors.rightMargin: page.gutter
            anchors.verticalCenter: parent.verticalCenter
            text: (page.estimate.width || "?") + " × " + (page.estimate.height || "?")
                + "   ·   " + page.cfg.capture.fps + " fps   ·   "
                + ((page.estimate.kbps || 0) / 1000).toFixed(1) + " Mbit/s"
            font.family: Theme.family
            font.pixelSize: 14
            font.features: { "tnum": 1 }
            color: Theme.textDim
            Accessible.role: Accessible.StaticText
            Accessible.name: "Recording estimate " + text
        }
        Rectangle { visible: !Theme.moonrise; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line; opacity: 0.6 }
    }

    Flickable {
        id: sidebar
        visible: Theme.liquid
        enabled: !page.modal
        anchors.top: header.bottom
        anchors.topMargin: 16
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 12
        x: page.gutter
        width: Math.max(168, Math.min(244, Math.round(page.width * 0.19)))
        contentHeight: navigation.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        readonly property var sections: !Theme.liquid ? [] : [
            { group: clipsGroup, icon: "film" },
            { group: videoGroup, icon: "video" },
            { group: soundGroup, icon: "sound" },
            { group: editingGroup, icon: "edit" },
            { group: gamesGroup, icon: "gamepad" },
            { group: feedbackGroup, icon: "feedback" },
            { group: colorsGroup, icon: "colors", label: "Appearance" },
            { group: checksGroup, icon: "setup" },
            { group: Qt.platform.os === "windows" ? windowsGroup : linuxGroup, icon: "shortcut" },
            { group: updatesGroup, icon: "update" }
        ]
        // A click can reveal several short sections at the same end position.
        // Retain the requested section until the user scrolls independently.
        property int target: -1
        // The one section that is open, in Moonrise.
        property int place: {
            const at = Qt.application.arguments.indexOf("--section")
            return at >= 0 ? Math.max(0, parseInt(Qt.application.arguments[at + 1]) || 0) : 0
        }
        function offset(group) { return body.y + group.parent.y + group.y }
        readonly property int current: {
            if (Theme.moonrise) return place
            if (target >= 0) return target
            if (scroller.atYEnd && scroller.contentY > 0) return sections.length - 1
            for (let i = sections.length - 1; i > 0; --i) {
                if (offset(sections[i].group) <= scroller.contentY + 28) return i
            }
            return 0
        }
        function showGroup(group) {
            const index = sections.findIndex(section => section.group === group)
            if (index >= 0) jump(index)
        }
        function jump(index) {
            reveal(sections[index].group, index)
        }
        function reveal(group, index) {
            scroller.cancelFlick()
            glide.stop()
            if (Theme.moonrise) {
                const next = sections.findIndex(section => section.group === group)
                if (next >= 0 && next !== place) { place = next; turn.restart() }
                header.jumping = true
                group.focusTitle()
                header.jumping = false
                scroller.contentY = 0
                return
            }
            header.jumping = true
            group.focusTitle()
            header.jumping = false
            target = index
            const top = index === 0 ? 0 : group.mapToItem(scroller.contentItem, 0, 0).y - body.y
            glide.to = Math.max(0, Math.min(top, scroller.contentHeight - scroller.height))
            glide.restart()
        }
        Column {
            id: navigation
            width: sidebar.width
            spacing: sidebar.height < 500 ? 3 : 6
            Keys.onPressed: event => {
                if (event.key !== Qt.Key_Home && event.key !== Qt.Key_End) return
                links.itemAt(event.key === Qt.Key_Home ? 0 : links.count - 1).forceActiveFocus(Qt.TabFocusReason)
                event.accepted = true
            }
            Repeater {
                id: links
                model: sidebar.sections
                SideItem {
                    required property var modelData
                    required property int index
                    label: modelData.label || modelData.group.title
                    icon: modelData.icon
                    selected: sidebar.current === index
                    activeFocusOnTab: selected || activeFocus
                    onClicked: sidebar.jump(index)
                    Keys.onUpPressed: links.itemAt(Math.max(0, index - 1)).forceActiveFocus(Qt.TabFocusReason)
                    Keys.onDownPressed: links.itemAt(Math.min(links.count - 1, index + 1)).forceActiveFocus(Qt.TabFocusReason)
                    Keys.onRightPressed: sidebar.jump(index)
                }
            }
        }
    }

    Flickable {
        id: scroller
        enabled: !page.modal
        anchors.top: header.bottom
        anchors.bottom: parent.bottom
        x: Theme.liquid ? sidebar.x + sidebar.width + page.gap : 0
        width: parent.width - x - page.gutter
        contentHeight: body.implicitHeight + 64
        onDragStarted: { sidebar.target = -1; glide.stop() }
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        // A notch of the mouse wheel is a good step down the page, not
        // the few lines a list gives it by itself.
        WheelHandler {
            onWheel: event => {
                sidebar.target = -1
                const end = Math.max(0, scroller.contentHeight - scroller.height)
                if (event.pixelDelta.y !== 0) {
                    glide.stop()
                    scroller.contentY = Math.max(0, Math.min(end, scroller.contentY - event.pixelDelta.y))
                    return
                }
                glide.to = Math.max(0, Math.min(end, (glide.running ? glide.to : scroller.contentY) - event.angleDelta.y * 1.5))
                glide.restart()
            }
        }
        NumberAnimation { id: glide; target: scroller; property: "contentY"; duration: Theme.still ? 0 : 160; easing.type: Easing.OutCubic }
        // `--scroll 600` opens the page that far down, for a look at what
        // is below the first screenful without a person.
        Timer {
            readonly property int at: Qt.application.arguments.indexOf("--scroll")
            interval: 300
            running: at >= 0
            onTriggered: scroller.contentY = Math.max(0, Math.min(scroller.contentHeight - scroller.height, parseInt(Qt.application.arguments[at + 1]) || 0))
        }

        // Keep the classic two-column layout. Forma follows the order of the
        // sidebar, so each heading has a distinct vertical position.
        Flow {
            id: body
            // A page comes up into its place as it is turned to.
            NumberAnimation on rise { id: turn; running: false; from: 1; to: 0; duration: Theme.quiet ? 0 : 320; easing.type: Easing.OutCubic }
            property real rise: 0
            opacity: 1 - rise
            transform: Translate { y: 18 * body.rise }
            readonly property bool wide: !Theme.liquid && scroller.width >= 1180
            readonly property real column: wide ? Math.floor((width - spacing) / 2) : width
            y: Theme.liquid ? 18 : 28
            width: Theme.liquid ? scroller.width : Math.min(wide ? 1560 : 760, scroller.width - 48)
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: Theme.liquid ? 22 : 28

            Rectangle {
                visible: !page.machine.recorder
                width: body.width
                height: Math.max(missing.implicitHeight + 28, checkLink.visible ? 58 : 0)
                radius: Theme.radiusLarge
                color: Theme.warningSurface
                border.color: Theme.warningEdge
                BodyText {
                    id: missing
                    anchors.left: parent.left
                    anchors.right: checkLink.visible ? checkLink.left : parent.right
                    anchors.margins: 14
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Recorder capabilities unavailable. Check display access, drivers and installation."
                    color: Theme.warningInk
                }
                Btn {
                    id: checkLink
                    visible: Theme.liquid
                    anchors.right: parent.right
                    anchors.rightMargin: 14
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Setup check"
                    icon: "check"
                    onClicked: sidebar.showGroup(checksGroup)
                }
            }

            Column {
            visible: !Theme.moonrise || sidebar.place < 4
            width: body.column
            spacing: Theme.liquid ? 22 : 28

            SettingGroup {
                id: clipsGroup
                visible: page.onPage(clipsGroup)
                paged: Theme.moonrise
                opening: Component { HeroLength { seconds: page.cfg.capture.buffer_secs; key: page.keyHeld || page.cfg.capture.hotkey || "Alt+F9" } }
                highlighted: Theme.liquid ? page.activeSection === clipsGroup : titleFocused
                title: "Clips"
                SettingRow {
                    label: "Clip length"
                    note: "How far back a clip reaches." + (page.estimate.fits ? "" : " Memory, about "
                        + Theme.size((page.estimate.megabytes || 0) * 1024 * 1024) + " while capturing.")
                    stacked: true
                    Row {
                        spacing: 16
                        width: parent.width
                        Slider {
                            shell: Theme.liquid
                            id: lengthSlider
                            Accessible.name: "Clip length in seconds"
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - 150
                            from: 15
                            to: 600
                            modelValue: page.cfg.capture.buffer_secs
                            unit: " s"
                            keyStep: modelValue < 60 ? 5 : 15
                            decrementStep: modelValue <= 60 ? 5 : 15
                            pageStep: 60
                            // Steps of 5 s up to a minute, then of 15.
                            onMoved: v => page.set("capture", "buffer_secs", v <= 60 ? Math.round(v / 5) * 5 : Math.round(v / 15) * 15)
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 134
                            horizontalAlignment: Text.AlignRight
                            text: page.lengthWords(page.cfg.capture.buffer_secs)
                            color: Theme.text
                            font.family: Theme.monoFamily
                            font.pixelSize: Theme.body
                        }
                    }
                }
                MemoryNote {
                    estimate: page.estimate
                    length: page.lengthWords(page.cfg.capture.buffer_secs)
                    suggestion: page.lengthWords(page.estimate.fits || 0)
                    smaller: page.machine.best === "av1" && page.cfg.capture.codec === "h264"
                    onShorten: page.set("capture", "buffer_secs", page.estimate.fits)
                }
                SettingRow {
                    label: "Capture"
                    note: page.cfg.capture.activation === "game"
                        ? "May buffer the entire display while a game runs and for 30 seconds after exit. Desktop activity can be saved."
                        : "All the time, whatever is on screen."
                    Segmented {
                        shell: Theme.liquid
                        width: Theme.liquid ? 236 : implicitWidth
                        options: [{ key: "game", label: "During games" }, { key: "always", label: "Always" }]
                        value: page.cfg.capture.activation
                        onChosen: key => page.set("capture", "activation", key)
                    }
                }
                SettingRow {
                    label: "Clip folder"
                    note: "Each game has its own subfolder."
                    stacked: true
                    Column {
                        width: parent.width
                        spacing: 6
                        Row {
                            width: parent.width
                            spacing: 6
                            Field {
                                id: destination
                                width: parent.width - browse.width - parent.spacing
                                elideWhenIdle: true
                                fieldName: "Absolute clips folder"
                                value: page.cfg.library.dir
                                onCommitted: text => { if (text.trim() !== "" && text !== page.cfg.library.dir) { page.set("library", "dir", text.trim()) } }
                            }
                            IconButton {
                                shell: Theme.liquid
                                id: browse
                                anchors.verticalCenter: parent.verticalCenter
                                icon: "folder"
                                tip: "Choose a folder"
                                onClicked: folderDialog.open()
                            }
                        }
                        Text {
                            width: parent.width
                            visible: destination.editing && destination.truncated
                            text: destination.text
                            textFormat: Text.PlainText
                            wrapMode: Text.WrapAnywhere
                            color: Theme.textDim
                            font.family: Theme.family
                            font.pixelSize: Theme.small
                        }
                    }
                }
                SettingRow {
                    label: "Preview cache · " + page.cacheSize()
                    note: "Clears saved thumbnails, preview frames and waveforms. Zenith rebuilds them as needed. Your clips and edits stay intact."
                    Btn {
                        text: "Clear cache"
                        implicitHeight: 32
                        enabled: !page.cacheBusy && page.cacheBytes !== 0
                        onClicked: {
                            page.cacheBusy = true
                            Settings.inspectPreviews(true)
                        }
                    }
                }
            }

            SettingGroup {
                id: videoGroup
                visible: page.onPage(videoGroup)
                paged: Theme.moonrise
                opening: Component { HeroFrame {
                    options: page.sizeOptions()
                    value: page.cfg.capture.resolution
                    pixelsWide: page.estimate.width || 0
                    pixelsHigh: page.estimate.height || 0
                    fps: page.cfg.capture.fps
                    perMinute: page.qualities.find(q => q.key === page.cfg.capture.quality)?.megabytes ?? 0
                    onChosen: key => page.set("capture", "resolution", key)
                } }
                highlighted: Theme.liquid ? page.activeSection === videoGroup : titleFocused
                title: "Video"
                SettingRow {
                    label: "Resolution"
                    note: "Recording at " + (page.estimate.width || "?") + "×" + (page.estimate.height || "?")
                        + ", about " + ((page.estimate.kbps || 0) / 1000).toFixed(1) + " Mbit/s."
                    Segmented {
                        shell: Theme.liquid
                        width: Theme.liquid ? options.length * 82 : implicitWidth
                        options: page.sizeOptions()
                        value: page.cfg.capture.resolution
                        onChosen: key => page.set("capture", "resolution", key)
                    }
                }
                SettingRow {
                    label: "Frame rate"
                    Segmented {
                        shell: Theme.liquid
                        options: [30, 60, 120].concat([30, 60, 120].indexOf(page.cfg.capture.fps) < 0 ? [page.cfg.capture.fps] : [])
                            .map(f => ({ key: String(f), label: f + " fps" }))
                        value: String(page.cfg.capture.fps)
                        onChosen: key => page.set("capture", "fps", parseInt(key))
                    }
                }
                SettingRow {
                    label: "Quality"
                    note: "How much of the picture is kept. Higher is sharper when a lot moves at once, and makes larger clips that take more memory while capturing."
                    stacked: true
                    Column {
                        width: parent.width
                        spacing: 12
                        Segmented {
                            shell: Theme.liquid
                            width: Theme.liquid ? parent.width : implicitWidth
                            options: page.qualities.map(q => ({ key: q.key, label: q.label }))
                            value: page.cfg.capture.quality
                            onChosen: key => page.set("capture", "quality", key)
                        }
                        MeaningRows { width: parent.width; rows: page.qualities; value: page.cfg.capture.quality }
                    }
                }
                SettingRow {
                    label: "Format"
                    note: page.machine.best
                        ? "Not sure? Use the one marked best for this PC. All three look the same, and exported clips are always H.264, which plays everywhere."
                        : "All three look the same, and exported clips are always H.264, which plays everywhere."
                    stacked: true
                    Column {
                        width: parent.width
                        spacing: 12
                        Segmented {
                            shell: Theme.liquid
                            width: Theme.liquid ? parent.width : implicitWidth
                            options: page.formats.map(f => ({ key: f.key, label: f.label + (f.best ? " · Best for this PC" : "") }))
                            value: page.cfg.capture.codec
                            onChosen: key => page.set("capture", "codec", key)
                        }
                        MeaningRows { width: parent.width; rows: page.formats; value: page.cfg.capture.codec }
                    }
                }
                MemoryNote {
                    estimate: page.estimate
                    length: page.lengthWords(page.cfg.capture.buffer_secs)
                    suggestion: page.lengthWords(page.estimate.fits || 0)
                    smaller: page.machine.best === "av1" && page.cfg.capture.codec === "h264"
                    onShorten: page.set("capture", "buffer_secs", page.estimate.fits)
                }
                SettingRow {
                    id: monitor
                    readonly property string selectedSource: page.cfg.capture.source
                    readonly property var displays: {
                        const options = [{ key: "screen", label: "Automatic" + (page.machine.largest ? " (" + page.machine.largest + ")" : "") }]
                        for (const m of page.machine.monitors) {
                            options.push({key: m.name, label: m.label + (Theme.liquid ? "  " + m.width + "×" + m.height : "")})
                        }
                        if (Theme.liquid && page.machine.known && !options.some(o => o.key === monitor.selectedSource)) {
                            const portal = monitor.selectedSource === "portal"
                            options.push({key: monitor.selectedSource, label: portal ? "Desktop portal" :
                                monitor.selectedSource + " (disconnected)", bad: !portal})
                        }
                        return options
                    }
                    visible: page.machine.monitors.length > 1 || (Theme.liquid && page.machine.known && selectedSource !== "screen")
                    label: "Monitor"
                    stacked: !Theme.liquid
                    note: displays.some(o => o.bad) ? "The selected monitor is disconnected. Choose a connected display or Automatic." : ""
                    Dropdown {
                        fieldLabel: monitor.label
                        visible: Theme.liquid
                        forma: visible
                        width: Theme.liquid ? 300 : 0
                        height: 36
                        options: monitor.displays
                        value: page.cfg.capture.source
                        onChosen: key => page.set("capture", "source", key)
                    }
                    Segmented {
                        visible: !Theme.liquid
                        width: Theme.liquid ? 0 : implicitWidth
                        options: monitor.displays
                        value: page.cfg.capture.source
                        onChosen: key => page.set("capture", "source", key)
                    }
                }
                SettingRow {
                    label: "Show the mouse pointer"
                    Toggle { Accessible.name: "Show the mouse pointer"; on: page.cfg.capture.cursor; onToggled: on => page.set("capture", "cursor", on) }
                }
            }

            SettingGroup {
                id: soundGroup
                visible: page.onPage(soundGroup)
                paged: Theme.moonrise
                opening: Component { HeroSound {
                    lanes: [
                        { label: "Game", note: page.splitChat ? "Everything but the voices" : "Everything that plays", on: page.cfg.audio.game, gain: 1 },
                        { label: "Voice chat", note: page.cfg.audio.voice_apps.join(", "), on: page.splitChat, gain: 1 },
                        { label: "Microphone", note: "Your voice", on: page.cfg.audio.microphone, gain: 1 }
                    ]
                } }
                highlighted: Theme.liquid ? page.activeSection === soundGroup : titleFocused
                title: "Sound"
                SettingRow {
                    label: "Game sound"
                    note: page.splitChat ? "System sound with detected voice apps separated. Other voices may still be audible."
                                         : "Everything that plays, on its own track."
                    Toggle { Accessible.name: "Game sound"; on: page.cfg.audio.game; onToggled: on => page.set("audio", "game", on) }
                }
                SettingRow {
                    visible: page.cfg.audio.game && !page.splitChat && page.machine.speakers.length > 0
                    height: visible ? implicitHeight : 0
                    label: "Record what plays on"
                    note: "The speakers or headphones whose sound goes into the clip."
                    stacked: true
                    Choices {
                        width: parent.width
                        options: page.withChosen(page.machine.speakers, page.cfg.audio.output_device)
                        value: page.cfg.audio.output_device
                        onChosen: name => page.set("audio", "output_device", name)
                    }
                }
                SettingRow {
                    label: "Separate voice chat"
                    note: !page.splitChat ? "Voices stay in game audio if they play on the selected output."
                        : "Splits detected apps only. Check both tracks before sharing."
                          + (Qt.platform.os === "windows" ? " Game audio pauses if Windows cannot exclude the detected apps." : "")
                    Toggle { Accessible.name: "Separate voice chat"; on: page.cfg.audio.chat; onToggled: on => page.set("audio", "chat", on) }
                }
                SettingRow {
                    visible: page.cfg.audio.chat
                    label: "Voice chat apps"
                    note: "Names as the sound system shows them, separated by commas."
                    stacked: true
                    Field {
                        width: parent.width
                        id: voiceApps
                        fieldName: "Voice chat applications"
                        value: page.cfg.audio.voice_apps.join(", ")
                        onCommitted: text => {
                            const apps = text.split(",").map(a => a.trim()).filter(a => a !== "")
                            if (apps.join("|") !== page.cfg.audio.voice_apps.join("|")) { page.set("audio", "voice_apps", apps) }
                        }
                    }
                }
                SettingRow {
                    visible: Qt.platform.os === "windows"
                    height: visible ? implicitHeight : 0
                    label: "Audio synchronization"
                    note: "If the sound in your clips comes before or after what you see, move it here: every clip saved from now on has it. A clip you already have is moved by itself in the editor (Sync, beside its timeline). Most computers need none."
                    Row {
                        spacing: 12
                        Slider {
                            shell: Theme.liquid
                            anchors.verticalCenter: parent.verticalCenter
                            width: 200
                            Accessible.name: "Audio synchronization in milliseconds"
                            from: -500
                            to: 500
                            modelValue: page.cfg.audio.offset_ms || 0
                            unit: " ms"
                            keyStep: 10
                            // Steps of ten milliseconds; a little either side of none is none.
                            onMoved: v => page.set("audio", "offset_ms", !fine && Math.abs(v) < 15 ? 0 : Math.round(v / 10) * 10)
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 120
                            horizontalAlignment: Text.AlignRight
                            text: !page.cfg.audio.offset_ms ? "none" : Math.abs(page.cfg.audio.offset_ms) + " ms " + (page.cfg.audio.offset_ms > 0 ? "later" : "earlier")
                            color: Theme.text
                            font.family: Theme.monoFamily
                            font.pixelSize: Theme.body
                        }
                    }
                }
                SettingRow {
                    label: "Microphone"
                    note: "Your voice, on its own track."
                    Toggle { Accessible.name: "Microphone"; on: page.cfg.audio.microphone; onToggled: on => page.set("audio", "microphone", on) }
                }
                SettingRow {
                    visible: page.cfg.audio.microphone
                    height: visible ? implicitHeight : 0
                    label: "Microphone to record"
                    stacked: true
                    Column {
                        width: parent.width
                        spacing: 6
                        Choices {
                            width: parent.width
                            options: page.withChosen(page.machine.microphones, page.cfg.audio.input_device, true)
                            value: page.cfg.audio.input_device
                            onChosen: name => page.set("audio", "input_device", name)
                        }
                        Btn {
                            text: "Refresh devices"
                            icon: "refresh"
                            onClicked: Settings.refreshAudio()
                        }
                    }
                }
            }

            SettingGroup {
                id: editingGroup
                visible: page.onPage(editingGroup)
                paged: Theme.moonrise
                opening: Component { HeroSound {
                    figures: true
                    lanes: [["game_volume", "Game"], ["chat_volume", "Voice chat"], ["microphone_volume", "Microphone"]].map(([key, label]) => ({ label: label, gain: page.cfg.editor ? page.cfg.editor[key] : 1, on: true }))
                } }
                highlighted: Theme.liquid ? page.activeSection === editingGroup : titleFocused
                title: "Editing"
                SettingRow {
                    label: "Initial volume"
                    note: "How loud each track is when a clip is opened in the editor for the first time. From then on a clip keeps its own volumes: changing one clip does not change another."
                    stacked: true
                    Column {
                        width: parent.width
                        spacing: 4
                        Repeater {
                            model: [
                                { key: "game_volume", label: "Game" },
                                { key: "chat_volume", label: "Voice chat" },
                                { key: "microphone_volume", label: "Microphone" }
                            ]
                            Item {
                                id: starting
                                required property var modelData
                                readonly property real volume: page.cfg.editor ? page.cfg.editor[modelData.key] : 1
                                width: parent.width
                                height: 30
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 104
                                    text: starting.modelData.label
                                    color: Theme.textDim
                                    font.family: Theme.family
                                    font.pixelSize: Theme.body
                                }
                                Slider {
                                    shell: Theme.liquid
                                    x: 112
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 112 - 64
                                    from: 0
                                    to: 200
                                    modelValue: starting.volume * 100
                                    unit: "%"
                                    keyStep: 1
                                    // Whole percents; a little either side of as recorded is as recorded.
                                    onMoved: v => page.set("editor", starting.modelData.key, !fine && Math.abs(v - 100) < 4 ? 1 : Math.round(v) / 100)
                                    Accessible.name: "Initial volume: " + starting.modelData.label
                                }
                                Text {
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: Math.round(starting.volume * 100) + "%"
                                    color: Math.abs(starting.volume - 1) < 0.005 ? Theme.textFaint : Theme.text
                                    font.family: Theme.monoFamily
                                    font.pixelSize: Theme.body
                                    font.features: { "tnum": 1 }
                                }
                            }
                        }
                    }
                }
            }
            }

            Column {
            visible: !Theme.moonrise || sidebar.place >= 4
            width: body.column
            spacing: Theme.liquid ? 22 : 28

            SettingGroup {
                id: gamesGroup
                visible: page.onPage(gamesGroup)
                paged: Theme.moonrise
                opening: Component { HeroGames { added: page.cfg.games.added; onAdd: addGame.ask() } }
                highlighted: Theme.liquid ? page.activeSection === gamesGroup : titleFocused
                title: "Games"
                SettingRow {
                    label: "A game Zenith does not find"
                    note: Qt.platform.os === "windows"
                        ? "Games from Steam, Epic, GOG, Ubisoft, Battle.net, the EA app, Riot, Rockstar and Xbox are found by themselves. For one that is not, start it, then add it here: Zenith knows it by its program from then on."
                        : "Steam games are found by themselves. For one that is not, start it, then add it here: Zenith knows it by its program from then on."
                    Btn { visible: !Theme.moonrise; implicitHeight: 32; icon: "plus"; text: "Add a game"; onClicked: addGame.ask() }
                }
                Repeater {
                    model: page.cfg.games.added
                    SettingRow {
                        required property var modelData
                        required property int index
                        label: modelData.name
                        note: modelData.program
                        IconButton {
                            shell: Theme.liquid
                            icon: "trash"
                            tip: "Forget " + modelData.name
                            onClicked: page.set("games", "added", page.cfg.games.added.filter((g, i) => i !== index))
                        }
                    }
                }
            }

            SettingGroup {
                id: feedbackGroup
                visible: page.onPage(feedbackGroup)
                paged: Theme.moonrise
                opening: Component { HeroAlert { sound: page.cfg.feedback.sound; notification: page.cfg.feedback.notification; lengthWords: page.lengthWords(page.cfg.capture.buffer_secs) } }
                highlighted: Theme.liquid ? page.activeSection === feedbackGroup : titleFocused
                title: Theme.liquid ? "Clip alerts" : "When a clip is saved"
                SettingRow {
                    label: "Play a sound"
                    Toggle { Accessible.name: "Play a sound"; on: page.cfg.feedback.sound; onToggled: on => page.set("feedback", "sound", on) }
                }
                SettingRow {
                    label: "Show a notification"
                    Toggle { Accessible.name: "Show a notification"; on: page.cfg.feedback.notification; onToggled: on => page.set("feedback", "notification", on) }
                }
            }

            SettingGroup {
                id: colorsGroup
                visible: page.onPage(colorsGroup)
                paged: Theme.moonrise
                opening: Component { HeroTheme {
                    palette: page.cfg[Theme.paletteKey]
                    onChosen: palette => page.wear(palette)
                    onMix: key => { if (page.flush()) { picker.choose({ accent: highlightChoice, action: controlChoice, background: backgroundChoice, line: lineChoice }[key]) } }
                } }
                highlighted: Theme.liquid ? page.activeSection === colorsGroup : titleFocused
                title: Theme.liquid ? "Appearance" : "Colours"
                SettingRow {
                    label: "On next launch"
                    note: (Theme.moonrise ? "Moonrise" : "Classic") + " is open. Each style keeps its own colours."
                    Segmented {
                        shell: Theme.liquid
                        width: Theme.liquid ? 236 : implicitWidth
                        options: [{ key: "classic", label: "Classic" }, { key: "moonrise", label: "Moonrise" }]
                        value: page.cfg.appearance.moonrise ? "moonrise" : "classic"
                        onChosen: key => {
                            if (key === value) return
                            page.set("appearance", "moonrise", key === "moonrise")
                            if (draft.flush()) Accessible.announce((key === "moonrise" ? "Moonrise" : "Classic") + " on next launch.")
                        }
                    }
                }
                SettingRow {
                    label: "Reduce motion"
                    note: "Limit interface animations in both styles."
                    Toggle {
                        Accessible.name: "Reduce motion"
                        on: page.cfg.appearance.reduce_motion
                        onToggled: on => {
                            page.set("appearance", "reduce_motion", on)
                            draft.flush()
                        }
                    }
                }
                SettingRow {
                    visible: Theme.liquid
                    label: "Colour palette"
                    note: "Contrast adjusts automatically for readability."
                    Btn {
                        id: resetPalette
                        text: "Reset colours"
                        icon: "reset"
                        enabled: !!(page.cfg[Theme.paletteKey].accent || page.cfg[Theme.paletteKey].action || page.cfg[Theme.paletteKey].background || page.cfg[Theme.paletteKey].line)
                        onClicked: {
                            resetPalette.forceActiveFocus()
                            for (const key of ["accent", "action", "background", "line"]) {
                                if (page.cfg[Theme.paletteKey][key]) page.set(Theme.paletteKey, key, "")
                            }
                        }
                    }
                }
                SettingRow {
                    stacked: Theme.liquid && width < 780
                    label: "Highlight"
                    note: Theme.liquid ? "Selection, highlights and the kept part of each clip." : "Names, what is chosen and the part of a clip that is kept."
                    ColorChoice {
                        id: highlightChoice
                        onCustomize: if (page.flush()) picker.choose(highlightChoice)
                        what: "Highlight colour"
                        standard: Theme.accentDefault
                        value: page.cfg[Theme.paletteKey].accent
                        onPreview: colour => Theme.ownAccent = colour
                        onChosen: colour => page.set(Theme.paletteKey, "accent", colour)
                    }
                }
                SettingRow {
                    stacked: Theme.liquid && width < 780
                    label: Theme.liquid ? "Controls" : "Buttons"
                    note: Theme.liquid ? "Primary buttons, switches, sliders and keyboard focus." : "The main button, switches, sliders and where the keyboard is."
                    ColorChoice {
                        id: controlChoice
                        onCustomize: if (page.flush()) picker.choose(controlChoice)
                        what: "Button colour"
                        standard: Theme.actionDefault
                        value: page.cfg[Theme.paletteKey].action
                        onPreview: colour => Theme.ownAction = colour
                        onChosen: colour => page.set(Theme.paletteKey, "action", colour)
                    }
                }
                SettingRow {
                    stacked: Theme.liquid && width < 780
                    label: "Background"
                    note: "The window itself. Boxes and fields are a shade away from it."
                    ColorChoice {
                        id: backgroundChoice
                        onCustomize: if (page.flush()) picker.choose(backgroundChoice)
                        what: "Background colour"
                        standard: Theme.bgDefault
                        others: ["#000000", "#121214", "#16110E", "#0A1024", "#0C1710", "#170F1F"]
                            .concat(Theme.liquid ? ["#F5F5FA", "#F5F1E8"] : [])
                        names: ({ "#000000": "Black", "#121214": "Graphite", "#16110E": "Umber", "#0A1024": "Navy", "#0C1710": "Forest", "#170F1F": "Plum", "#F5F5FA": "Cloud", "#F5F1E8": "Linen" })
                        value: page.cfg[Theme.paletteKey].background
                        onPreview: colour => Theme.ownBg = colour
                        onChosen: colour => page.set(Theme.paletteKey, "background", colour)
                    }
                }
                SettingRow {
                    stacked: Theme.liquid && width < 780
                    label: "Lines"
                    note: "The lines between the parts of the window and around boxes."
                    ColorChoice {
                        id: lineChoice
                        onCustomize: if (page.flush()) picker.choose(lineChoice)
                        what: "Line colour"
                        standard: Theme.lineDefault
                        others: ["#12181C", "#3F4F5A", "#5E6E78", "#3A3A40", "#3DE0F5", "#FF3DA5"]
                            .concat(Theme.liquid ? ["#C0BCCF", "#DEE1EA"] : [])
                        names: ({ "#12181C": "Faint", "#3F4F5A": "Strong", "#5E6E78": "Bright", "#3A3A40": "Grey", "#3DE0F5": "Cyan", "#FF3DA5": "Magenta", "#C0BCCF": "Lilac", "#DEE1EA": "Mist" })
                        value: page.cfg[Theme.paletteKey].line
                        onPreview: colour => Theme.ownLine = colour
                        onChosen: colour => page.set(Theme.paletteKey, "line", colour)
                    }
                }
            }

            SettingGroup {
                id: checksGroup
                visible: page.onPage(checksGroup)
                paged: Theme.moonrise
                opening: Component { HeroMoon {
                    readonly property var checks: setupChecks.report.checks || []
                    readonly property int wrong: checks.filter(c => c.level === "problem").length
                    readonly property int unsure: checks.filter(c => c.level === "warning").length
                    figure: setupChecks.report.worst === "checking" ? "Checking" : wrong ? (wrong === 1 ? "1 problem" : wrong + " problems") : unsure ? "Almost" : "Ready"
                    words: setupChecks.report.worst === "checking" ? "Looking at what clipping needs on this computer."
                        : wrong ? "Clips may not be saved until " + (wrong === 1 ? "this is" : "these are") + " put right."
                        : unsure ? (unsure === 1 ? "One thing could be better. Clips work." : unsure + " things could be better. Clips work.")
                        : "Everything clipping needs is in place."
                    glow: setupChecks.report.worst === "checking" ? 0.4 : wrong ? 0 : unsure ? 0.7 : 1
                } }
                highlighted: Theme.liquid ? page.activeSection === checksGroup : titleFocused
                title: "Setup check"
                Checks { id: setupChecks; onSay: message => page.say(message) }
                SettingRow {
                    label: "First steps"
                    note: "The key, when to record and what goes into a clip, one step at a time, as when Zenith was new."
                    Btn { implicitHeight: 32; text: "Show the welcome"; onClicked: { if (page.flush()) { Settings.welcomeAgain(); page.welcome() } } }
                }
                SettingRow {
                    label: "Check again"
                    note: "After installing something or changing a setting above."
                    Btn {
                        implicitHeight: 32
                        icon: "refresh"
                        text: setupChecks.busy ? "Checking…" : "Check"
                        enabled: !setupChecks.busy
                        onClicked: if (page.flush()) setupChecks.refresh()
                    }
                }
                SettingRow {
                    label: "Something not working?"
                    note: "Review setup checks, recorder status and recent logs before copying. Logs can include game names and file paths."
                    Btn {
                        id: reviewButton
                        implicitHeight: 32
                        text: report.loading ? "Preparing…" : "Review report"
                        enabled: !report.loading
                        onClicked: if (page.flush()) report.review()
                    }
                }
            }

            // On Windows the recorder listens for the key itself.
            SettingGroup {
                id: windowsGroup
                paged: Theme.moonrise
                opening: Component { HeroKeys { combination: page.cfg.capture.hotkey || "Alt+F9" } }
                highlighted: Theme.liquid ? page.activeSection === windowsGroup : titleFocused
                visible: Qt.platform.os === "windows" && page.onPage(windowsGroup)
                title: "Shortcut"
                SettingRow {
                    label: "Clip key"
                    note: clipKey.problem !== "" ? clipKey.problem
                        : page.keyTrouble !== "" ? page.keyTrouble
                        : "Press this anywhere, in a game too, to save the last moments as a clip. Click it and press the key you want."
                    KeyPicker {
                        id: clipKey
                        value: page.cfg.capture.hotkey || "Alt+F9"
                        onPicked: combination => { if (combination !== page.cfg.capture.hotkey) { page.set("capture", "hotkey", combination); keyCheck.restart() } }
                    }
                }
                SettingRow {
                    label: "Start with Windows"
                    note: "The recorder starts when you sign in, so clips work without opening Zenith first."
                    Toggle {
                        id: atSignIn
                        Accessible.name: "Start with Windows"
                        on: Settings.startsAtSignIn()
                        onToggled: wanted => {
                            const wrong = Settings.setStartsAtSignIn(wanted)
                            if (wrong !== "") { page.say(wrong) }
                            on = Settings.startsAtSignIn()
                        }
                    }
                }
            }

            SettingGroup {
                id: linuxGroup
                paged: Theme.moonrise
                opening: Component { HeroKeys { combination: page.keyHeld || page.cfg.capture.hotkey || "Alt+F9" } }
                highlighted: Theme.liquid ? page.activeSection === linuxGroup : titleFocused
                visible: Qt.platform.os !== "windows" && page.onPage(linuxGroup)
                title: "Shortcut"
                // The desktop is asked for the key, where it can be asked
                // (it may show a question of its own, and may give another
                // key than the one wanted).
                SettingRow {
                    label: "Clip key"
                    note: linuxKey.problem !== "" ? linuxKey.problem
                        : page.keySetIn !== "" ? "Press " + page.keyHeld + " anywhere, in a game too, to save the last moments as a clip. It is set in your desktop’s own settings. To change it, edit " + page.keySetIn + "."
                        : page.keyKept ? "Press " + page.keyHeld + " to save a clip. You picked " + page.cfg.capture.hotkey + ", but your desktop kept " + page.keyHeld + ". Change it in your desktop’s shortcut settings."
                        : page.keyHeld !== "" ? "Your desktop holds " + page.keyHeld + " for Zenith: press it anywhere, in a game too, to save the last moments as a clip."
                        : page.keyMissing !== "" ? "No key from your desktop: " + page.keyMissing + ". Use the command below instead."
                        : "Zenith asks your desktop for this key. Where the desktop cannot give one, use the command below instead."
                    KeyPicker {
                        id: linuxKey
                        visible: page.keySetIn === ""
                        value: page.keyKept ? page.keyHeld : page.cfg.capture.hotkey || "Alt+F9"
                        onPicked: combination => { if (combination !== page.cfg.capture.hotkey) { page.set("capture", "hotkey", combination); keyCheck.restart() } }
                    }
                }
                SettingRow {
                    label: "Clip shortcut"
                    visible: page.keySetIn === ""
                    note: "To set a shortcut in your desktop’s keyboard settings, bind a key to this command."
                    stacked: true
                    ShortcutCommand { onCopied: page.say("Copied.") }
                }
            }

            SettingGroup {
                id: updatesGroup
                visible: page.onPage(updatesGroup)
                paged: Theme.moonrise
                opening: Component { HeroMoon {
                    figure: page.up.current
                    words: page.up.state === "current" ? "This is the newest version."
                        : page.up.state === "available" ? "Version " + page.up.latest + " is out."
                        : page.up.state === "downloading" ? "Fetching version " + page.up.latest + ", " + Math.round(page.up.progress * 100) + "%"
                        : page.up.state === "ready" ? "Version " + page.up.latest + " starts the next time Zenith does."
                        : "The version you are running."
                } }
                highlighted: Theme.liquid ? page.activeSection === updatesGroup : titleFocused
                title: "Updates"
                SettingRow {
                    label: "Zenith " + page.up.current
                    note: page.up.rolledBack && page.up.state !== "available" ? "Version " + page.up.rolledBack + " did not start on this computer, so Zenith went back to this one."
                        : page.up.state === "checking" ? "Looking for a newer version…"
                        : page.up.state === "current" ? "This is the newest version."
                        : page.up.state === "available" ? "Version " + page.up.latest + " is out" + (page.up.megabytes > 0 ? ", " + Math.round(page.up.megabytes) + " MB." : ".")
                            + (page.up.here === "packaged" ? " This copy came from a package, so update it the same way." : page.up.here === "development" ? " This copy was built from the source and does not update itself." : "")
                        : page.up.state === "downloading" ? "Fetching version " + page.up.latest + "…  " + Math.round(page.up.progress * 100) + "%"
                        : page.up.state === "ready" ? "Version " + page.up.latest + " is in place. It runs from the next start."
                        : page.up.state === "failed" ? page.up.error
                        : page.up.here === "development" ? "Built from the source: it does not update itself."
                        : "Not looked yet."
                    Btn {
                        implicitHeight: 32
                        primary: page.up.state === "ready" || (page.up.state === "available" && page.up.here === "portable")
                        visible: page.up.state !== "downloading" && page.up.state !== "checking"
                        icon: page.up.state === "ready" || primary ? "" : "refresh"
                        text: page.up.state === "ready" ? "Restart now"
                            : page.up.state === "available" && page.up.here === "portable" ? "Update to " + page.up.latest
                            : "Check now"
                        onClicked: {
                            if (page.up.state === "ready") {
                                page.restartRequested()
                            }
                            else if (page.up.state === "available" && page.up.here === "portable") { Updates.install() }
                            else { Updates.check(true) }
                        }
                    }
                }
                // The patch notes of the version running, to read when wanted.
                SettingRow {
                    visible: !!page.up.currentNotes
                    height: visible ? implicitHeight : 0
                    label: "What is new in " + page.up.current
                    note: "The patch notes of the version you are running."
                    Btn { implicitHeight: 32; text: page.showNotes ? "Hide" : "Show"; onClicked: page.showNotes = !page.showNotes }
                }
                Item {
                    visible: page.showNotes && !!page.up.currentNotes
                    width: parent.width
                    height: visible ? currentNotes.implicitHeight + 28 : 0
                    Text {
                        id: currentNotes
                        x: 18
                        y: 14
                        width: parent.width - 36
                        text: page.up.currentNotes || ""
                        textFormat: Text.MarkdownText
                        wrapMode: Text.WordWrap
                        color: Theme.textDim
                        font.family: Theme.family
                        font.pixelSize: Theme.small
                        lineHeight: 1.25
                    }
                    Rectangle { anchors.bottom: parent.bottom; x: 18; width: parent.width - 36; height: 1; color: Theme.line; opacity: 0.5 }
                }
                // The patch notes of the version on offer, as they were written.
                SettingRow {
                    visible: page.up.notes !== "" && ["available", "downloading", "ready"].indexOf(page.up.state) >= 0
                    height: visible ? implicitHeight : 0
                    label: "What is new in " + page.up.latest
                    stacked: true
                    Text {
                        width: parent.width
                        text: page.up.notes
                        textFormat: Text.MarkdownText
                        wrapMode: Text.WordWrap
                        color: Theme.textDim
                        font.family: Theme.family
                        font.pixelSize: Theme.small
                        lineHeight: 1.25
                    }
                }
                SettingRow {
                    label: "Zenith on GitHub"
                    note: "Every version and its patch notes, and where to say what is broken or missing."
                    Btn { implicitHeight: 32; icon: "link"; text: "Open"; tip: page.github; onClicked: Qt.openUrlExternally(page.github) }
                }
                SettingRow {
                    label: "Look for new versions"
                    note: "Now and then Zenith asks GitHub whether there is a newer version. Nothing about you or your clips is sent."
                    Toggle { Accessible.name: "Look for new versions"; on: page.cfg.updates.check; onToggled: on => page.set("updates", "check", on) }
                }
            }
            }
        }
    }

    FormaColorPicker { id: picker }
    // `--mix`: the picker open, for a look at it in a test's own folder.
    Timer { interval: 1800; running: Qt.application.arguments.includes("--mix") && Qt.application.arguments.includes("--forma-demo"); onTriggered: picker.choose(highlightChoice) }
    DiagnosticPreview {
        id: report
        onClosed: reviewButton.forceActiveFocus()
        onCopied: page.say("Report copied.")
    }

    // Adding a game: one of the programs running now, under a name.
    Sheet {
        id: addGame
        cue: Theme.liquid ? "" : "question"
        title: "Add a game"
        panelWidth: 540
        // What was under it had the keyboard taken from it: the page has it again.
        onClosed: page.forceActiveFocus()
        // [{ program, title }]
        property var programs: []
        property string picked: ""
        readonly property var found: {
            const wanted = find.text.trim().toLowerCase()
            return programs.filter(p => wanted === "" || p.program.toLowerCase().indexOf(wanted) >= 0 || p.title.toLowerCase().indexOf(wanted) >= 0)
        }
        onFoundChanged: {
            if (!Theme.liquid || !open) return
            programList.contentY = 0
            if (picked && !found.some(item => item.program === picked)) {
                picked = ""
                gameName.value = ""
                gameName.text = ""
            }
        }
        function ask() {
            if (Theme.liquid && !page.flush()) return
            programs = JSON.parse(Settings.runningPrograms())
            picked = ""
            find.text = ""
            gameName.value = ""
            gameName.text = ""
            if (Theme.liquid) programList.contentY = 0
            show()
        }
        function choose(program) {
            picked = program.program
            const name = program.title !== "" ? program.title : program.program.replace(/\.exe$/i, "")
            gameName.value = name
            gameName.text = name
        }
        function add() {
            const name = gameName.text.trim()
            if (picked === "" || name === "") { return }
            const others = page.cfg.games.added.filter(g => g.program.toLowerCase() !== picked.toLowerCase())
            page.set("games", "added", others.concat([{ name: name, program: picked }]))
            close()
        }

        Text {
            width: parent.width
            text: "Start the game, then pick its program here. While that program runs, Zenith captures and files clips under the name below."
            wrapMode: Text.WordWrap
            color: Theme.textDim
            font.family: Theme.family
            font.pixelSize: Theme.small
            lineHeight: 1.25
        }
        SearchField { id: find; width: parent.width; placeholder: "Search what is running" }
        Flickable {
            id: programList
            width: parent.width
            height: Math.min(running.implicitHeight, 252)
            contentHeight: running.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: running
                width: parent.width
                spacing: 2
                Repeater {
                    model: addGame.found
                    Rectangle {
                        id: program
                        onActiveFocusChanged: if (Theme.liquid && activeFocus) {
                            programList.contentY = Math.max(0, Math.min(y, Math.max(programList.contentY,
                                y + height - programList.height)))
                        }
                        required property var modelData
                        readonly property bool on: addGame.picked === modelData.program
                        width: parent.width
                        height: 40
                        radius: Theme.radius
                        color: on ? Theme.hover : over.containsMouse ? Theme.raised : "transparent"
                        border.color: on ? Theme.accent : "transparent"
                        activeFocusOnTab: true
                        Keys.onPressed: event => {
                            if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                                if (!event.isAutoRepeat) addGame.choose(modelData)
                                event.accepted = true
                            }
                        }
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: modelData.title !== "" ? modelData.title + ", " + modelData.program : modelData.program
                        Accessible.checkable: true
                        Accessible.checked: on
                        Accessible.onPressAction: addGame.choose(modelData)
                        Text {
                            x: 12
                            width: parent.width - file.width - 36
                            anchors.verticalCenter: parent.verticalCenter
                            visible: program.modelData.title !== ""
                            text: program.modelData.title
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Theme.text
                            font.family: Theme.family
                            font.pixelSize: Theme.body
                        }
                        Text {
                            id: file
                            x: program.modelData.title !== "" ? parent.width - width - 12 : 12
                            width: Math.min(implicitWidth, program.modelData.title !== "" ? 200 : parent.width - 24)
                            anchors.verticalCenter: parent.verticalCenter
                            text: program.modelData.program
                            textFormat: Text.PlainText
                            elide: Text.ElideMiddle
                            color: program.modelData.title !== "" ? Theme.textFaint : Theme.text
                            font.family: Theme.monoFamily
                            font.pixelSize: Theme.small
                        }
                        MouseArea {
                            id: over
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: addGame.choose(program.modelData)
                        }
                        FocusRing {}
                    }
                }
            }
        }
        Text {
            visible: addGame.found.length === 0
            width: parent.width
            text: addGame.programs.length === 0 ? "No running programs were found." : "Nothing running goes by that name. Start the game, then open this again."
            wrapMode: Text.WordWrap
            color: Theme.textFaint
            font.family: Theme.family
            font.pixelSize: Theme.small
        }
        Row {
            width: parent.width
            spacing: 10
            Field {
                id: gameName
                width: parent.width - addButton.width - 10
                placeholder: "The name its clips go under"
                onCommitted: words => value = words
                onEntered: addGame.add()
            }
            Btn { id: addButton; primary: true; text: "Add"; enabled: addGame.picked !== "" && gameName.text.trim() !== ""; onClicked: addGame.add() }
        }
    }
}
