import QtQuick
import Zenith

// The first time the app is opened: a few steps, one screen each. What
// stands in the way of clipping (only when something does), the key that
// saves a clip, and what goes into one. Every choice is the settings' own,
// saved as it is made, and can be changed there later.
FocusScope {
    id: page
    signal closed()
    signal say(string message)

    readonly property alias saveBlocked: draft.open
    readonly property alias cfg: draft.cfg
    function discardSettings() { draft.discard() }
    function set(section, key, value) { draft.set(section, key, value) }
    function flush() { return draft.flush() }
    SettingsDraft {
        id: draft
        onSay: message => page.say(message)
        onLeave: page.closed()
    }

    Component.onDestruction: flush()

    // What the recorder says about itself: whether it runs, and on Linux
    // the key the desktop holds for it, or why it holds none.
    property var status: ({ running: false })
    Connections {
        target: Recorder
        function onStatusReady(status) { page.status = JSON.parse(status) }
    }
    // Asked often while the key is being settled: the desktop may first
    // show a question of its own.
    Timer { interval: 1500; running: page.step === "key"; repeat: true; triggeredOnStart: true; onTriggered: Recorder.poll() }

    // The games Zenith finds by itself, said where capture is chosen.
    readonly property var games: JSON.parse(Settings.gamesFound())
    // What a clip of this length comes to depends on the monitor, which is
    // known a moment after asking.
    property var machine: JSON.parse(Settings.machine())
    Connections {
        target: Settings
        function onMachineReady() { page.machine = JSON.parse(Settings.machine()) }
    }
    // Someone new starts on the format that is best for this computer. One
    // who has settings already keeps the format they have.
    readonly property bool untouched: Settings.untouched()
    property bool formatGiven: false
    function giveFormat() {
        if (!untouched || formatGiven || !machine.known || !machine.recorder) { return }
        formatGiven = true
        if (machine.best !== cfg.capture.codec) { set("capture", "codec", machine.best) }
    }
    onMachineChanged: giveFormat()
    Component.onCompleted: giveFormat()
    readonly property var estimate: { machine; return JSON.parse(Settings.estimate(JSON.stringify(cfg))) }

    // The steps there are: the first only while something is wrong. It is
    // decided once, when the check has answered, so steps do not come and
    // go under the person while they read.
    readonly property bool needsConsent: !cfg.recordingAllowed
    property bool fixFirst: false
    property bool decided: false
    readonly property var steps: (fixFirst ? ["ready"] : []).concat(["key", "record"])
    property int at: 0
    // `--welcome-at 2` opens on that step, for a look without a person.
    readonly property int lookAt: { const i = Qt.application.arguments.indexOf("--welcome-at"); return i >= 0 ? parseInt(Qt.application.arguments[i + 1]) || 0 : 0 }
    onDecidedChanged: if (decided && lookAt > 0) { at = Math.min(lookAt, steps.length - 1) }
    readonly property string step: !decided ? "checking" : steps[at]
    readonly property bool linux: Qt.platform.os !== "windows"

    // A check that never answers does not keep anyone at the door.
    Timer { interval: 6000; running: !page.decided; onTriggered: page.decided = true }

    function next() {
        if (at < steps.length - 1) { at += 1; flick.contentY = 0 }
        else if (draft.allowRecording()) { page.closed() }
    }
    function reviewOptions() { flick.contentY = flick.atYEnd ? 0 : Math.max(0, flick.contentHeight - flick.height) }
    readonly property bool audioInView: flick.atYEnd
    readonly property bool reviewAvailable: step === "record" && flick.contentHeight > flick.height + 8
    function back() { if (at > 0) { at -= 1; flick.contentY = 0 } }

    function lengthWords(seconds) {
        if (seconds < 60) { return seconds + " seconds" }
        const m = Math.floor(seconds / 60)
        const s = seconds % 60
        return m + (m === 1 ? " minute" : " minutes") + (s ? " " + s + " s" : "")
    }
    // The key a clip is saved with, as the person will press it.
    readonly property string key: page.status.hotkeySetIn ? page.status.hotkey : page.cfg.capture.hotkey || "Alt+F9"

    Connections {
        target: page.Window.window
        function onActiveFocusItemChanged() {
            const item = page.Window.window.activeFocusItem
            const view = flick
            for (let p = item; p; p = p.parent) {
                if (p !== view.contentItem) { continue }
                const top = item.mapToItem(view.contentItem, 0, 0).y
                view.contentY = Math.max(0, Math.min(top - 10, Math.max(view.contentY, top + item.height + 10 - view.height)))
                return
            }
        }
    }
    focus: true
    Keys.onEscapePressed: back()
    readonly property real toastLift: page.contained ? 0 : footer.height
    onStepChanged: if (step !== "key") keyPicker.armed = false

    Rectangle { anchors.fill: parent; color: Theme.bg; visible: !Theme.liquid }
    Frit { visible: !Theme.liquid; anchors.top: parent.top; anchors.right: parent.right; width: 520; height: 240 }
    // The cover, behind the steps: it rises once, as the page opens.
    Item {
        visible: Theme.moonrise
        anchors.fill: parent
        MoonriseArt {
            id: moon
            kind: "moon"
            width: Math.min(parent.height * 0.92, parent.width * 0.7)
            height: width
            anchors.horizontalCenter: parent.horizontalCenter
            y: (page.contained ? body.y - 28 : 0) - height * 0.5
            property real rise: Theme.quiet ? 0 : 60
            opacity: status === Image.Ready ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Theme.quiet ? 0 : 700; easing.type: Easing.OutCubic } }
            onStatusChanged: if (status === Image.Ready && rise > 0) { up.start() }
            transform: Translate { y: moon.rise }
            NumberAnimation { id: up; target: moon; property: "rise"; to: 0; duration: 1100; easing.type: Easing.OutQuint }
        }
        MoonriseArt { kind: "satin"; anchors.fill: parent }
        // In a small window the words stand on the picture itself.
        Rectangle { anchors.fill: parent; visible: !page.contained; color: Theme.bg; opacity: 0.78 }
    }
    // On a tall display the actions stay with their step. On a shorter
    // screen only the choices scroll, leaving consent and review in reach.
    readonly property bool contained: Theme.liquid && body.implicitHeight + footer.height + 96 <= height
    Rectangle {
        visible: page.contained
        x: body.x - 32
        y: body.y - 28
        width: body.width + 64
        height: footer.y + footer.height + 14 - y
        radius: 24
        color: Theme.moonrise ? Theme.surface : Theme.customBackground ? Theme.raised : "#b313131d"
        border.color: Theme.moonrise ? "transparent" : Theme.customBackground ? Theme.line : "#1fffffff"
    }

    Flickable {
        id: flick
        anchors.fill: parent
        anchors.bottomMargin: footer.height
        contentHeight: body.implicitHeight + body.y + 20
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: body
            y: Theme.liquid ? Math.max(22, (flick.height - implicitHeight) / 2) : 56
            width: Math.min(Theme.liquid ? 800 : 640, parent.width - (Theme.liquid ? 96 : 48))
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: Theme.liquid ? 20 : 28

            // Where this is: the logo, and how far along.
            Row {
                spacing: 16
                Item {
                    visible: Theme.liquid
                    width: 104
                    height: 36
                    Item {
                        width: 24
                        height: 36
                        FormaSkin { kind: "brand"; active: Theme.liquid }
                    }
                    Text {
                        x: 32
                        anchors.verticalCenter: parent.verticalCenter
                        text: "Zenith"
                        font.family: Theme.titleFamily
                        font.pixelSize: 22
                        font.weight: Font.DemiBold
                        color: Theme.text
                    }
                }
                Logo { visible: !Theme.liquid; size: 40; z: 1; anchors.verticalCenter: parent.verticalCenter }
                Row {
                    visible: page.decided
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    Repeater {
                        model: page.steps.length
                        Rectangle {
                            required property int index
                            width: index === page.at ? 28 : 8
                            height: 8
                            radius: 4
                            color: index <= page.at ? Theme.accent : Theme.line
                            Behavior on width { NumberAnimation { duration: Theme.smooth; easing.type: Easing.OutCubic } }
                        }
                    }
                }
                Text {
                    visible: page.decided
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Step " + (page.at + 1) + " of " + page.steps.length
                    color: Theme.textFaint
                    font.family: Theme.monoFamily
                    font.pixelSize: Theme.small
                    font.capitalization: Theme.liquid ? Font.MixedCase : Font.AllUppercase
                }
            }

            // The step's title and what it is for. The first step also says
            // what Zenith is.
            Column {
                width: parent.width
                spacing: 12
                MoonriseHeading {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: page.step === "checking" ? "Keep the moment that just happened"
                        : page.step === "ready" ? "First, something to fix"
                        : page.step === "key" ? "Pick your clip key"
                        : "What goes into a clip"
                    color: Theme.liquid ? Theme.text : Theme.accentWords
                    moonrise: Theme.moonrise
                    displayFamily: Theme.editorial
                    bodyFamily: Theme.family
                    classicFamily: Theme.titleFamily
                    classicSize: Theme.liquid ? (page.height >= 900 ? 40 : 34) : 48
                    displaySize: page.height >= 900 ? 54 : 44
                    classicWeight: Theme.liquid ? Font.DemiBold : Font.Normal
                    classicCaps: Theme.liquid ? Font.MixedCase : Font.AllUppercase
                    maximumLineCount: 2147483647
                    elide: Text.ElideNone
                    lineHeight: Theme.liquid ? 1 : 0.85
                }
                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    textFormat: Text.PlainText
                    text: (page.at === 0 || page.step === "checking"
                            ? "While a game is running, Zenith remembers the last moments. Press your key and they are saved as a clip, ready to trim and share. "
                            : "")
                        + (page.step === "checking" ? "Checking this computer…"
                        : page.step === "ready" ? "Before anything can be clipped, this has to be put right."
                        : page.step === "key" ? "Press it anywhere, in a game too, and what just happened is saved."
                        : "Pick what you want; everything here can be changed later in the settings.")
                    color: Theme.textDim
                    font.family: Theme.family
                    font.pixelSize: Theme.liquid ? 16 : 15
                    lineHeight: 1.35
                }
            }

            // Step: what stands in the way.
            SettingGroup {
                visible: page.step === "ready"
                width: parent.width
                // Checking from the start, out of sight until it has a
                // trouble to show.
                Checks {
                    id: checks
                    troubleOnly: true
                    onSay: message => page.say(message)
                    onReportChanged: {
                        if (!page.decided && report.worst !== "checking") {
                            page.fixFirst = report.worst === "problem"
                            page.decided = true
                        }
                    }
                }
                SettingRow {
                    visible: checks.report.worst !== "problem"
                    label: "All set"
                    note: "Nothing stands in the way any more."
                }
            }

            // Step: the key.
            SettingGroup {
                visible: page.step === "key"
                width: parent.width
                SettingRow {
                    label: page.status.hotkey ? "Active clip key" : "Preferred clip key"
                    note: keyPicker.problem !== "" ? keyPicker.problem
                        : !page.linux ? (page.status.detail && /hotkey|key/i.test(page.status.detail) ? page.status.detail : "Click it and press the key you want.")
                        : !page.status.running ? "The recorder is not running, so the desktop cannot be asked for a key yet."
                        : page.status.hotkeySetIn ? "Press " + page.status.hotkey + " to save a clip. It is set in " + page.status.hotkeySetIn + "."
                        : page.status.hotkey ? "Your desktop holds " + page.status.hotkey + " for Zenith."
                        : page.status.hotkeyMissing ? "No key from your desktop: " + page.status.hotkeyMissing + ". Use the command below instead."
                        : "Zenith asks your desktop for this key. It may show a question of its own first."
                    KeyPicker {
                        id: keyPicker
                        visible: !page.status.hotkeySetIn
                        value: page.key
                        onPicked: combination => {
                            problem = Settings.hotkeyProblem(combination)
                            if (problem === "" && combination !== page.cfg.capture.hotkey) {
                                page.set("capture", "hotkey", combination)
                                page.flush()
                            }
                        }
                    }
                }
                // Where the desktop gives no key (or cannot be asked), a key
                // bound in its own settings does the same.
                SettingRow {
                    visible: page.linux && (!!page.status.hotkeyMissing || !page.status.running)
                    label: "Or bind a key yourself"
                    note: "In your desktop's keyboard settings, add a custom shortcut that runs this."
                    stacked: true
                    ShortcutCommand { onCopied: page.say("Copied.") }
                }
            }

            // Step: what is recorded, and when.
            SettingGroup {
                visible: page.step === "record"
                width: parent.width
                SettingRow {
                    label: "When to record"
                    note: page.cfg.capture.activation === "always"
                        ? "All the time, whatever is on screen."
                        : "May buffer your entire display during games and for 30 seconds after exit. "
                            + (page.games.count > 0 ? "Found " + page.games.count + " games." : "No games found. Add one in Settings.")
                    Segmented {
                        shell: Theme.liquid
                        width: Theme.liquid ? 236 : implicitWidth
                        options: [{ key: "game", label: "During games" }, { key: "always", label: "Always" }]
                        value: page.cfg.capture.activation
                        onChosen: key => page.set("capture", "activation", key)
                    }
                }
                SettingRow {
                    label: "Clip length"
                    note: "How far back a clip reaches. Kept while capturing: about "
                        + Theme.size((page.estimate.megabytes || 0) * 1024 * 1024) + "."
                        + (page.formatGiven && page.cfg.capture.codec === "av1" ? "\nRecords in AV1, the best format for this PC. Some older programs cannot open it. Exported clips play everywhere." : "")
                    Segmented {
                        shell: Theme.liquid
                        width: Theme.liquid ? options.length * 78 : implicitWidth
                        readonly property var lengths: [30, 60, 120, 300]
                        options: lengths.map(s => ({ key: String(s), label: s < 60 ? s + " s" : (s / 60) + " min" }))
                            .concat(lengths.indexOf(page.cfg.capture.buffer_secs) < 0
                                ? [{ key: String(page.cfg.capture.buffer_secs), label: Theme.liquid ? page.cfg.capture.buffer_secs + " s" : page.lengthWords(page.cfg.capture.buffer_secs) }] : [])
                        value: String(page.cfg.capture.buffer_secs)
                        onChosen: key => page.set("capture", "buffer_secs", parseInt(key))
                    }
                }
                SettingRow {
                    label: "Game sound"
                    note: "Records other apps playing on this output too."
                    Toggle { Accessible.name: "Game sound"; on: page.cfg.audio.game; onToggled: on => page.set("audio", "game", on) }
                }
                SettingRow {
                    label: "Separate voice chat"
                    note: page.cfg.audio.chat ? "Splits detected voice apps. Check the mix before sharing." : "Voices on the selected output stay in game sound when it is on."
                    Toggle { Accessible.name: "Separate voice chat"; on: page.cfg.audio.chat; onToggled: on => page.set("audio", "chat", on) }
                }
                SettingRow {
                    label: "Your microphone"
                    note: "Your own voice, on its own track. Off if you would rather it was never in a clip."
                    Toggle { Accessible.name: "Your microphone"; on: page.cfg.audio.microphone; onToggled: on => page.set("audio", "microphone", on) }
                }
            }

        }
    }
    Rectangle {
        id: footer
        width: page.contained ? body.width : parent.width
        height: Theme.liquid ? 72 : 80
        x: page.contained ? body.x : 0
        y: page.contained ? body.y + body.implicitHeight + 10 : parent.height - height
        color: page.contained ? "transparent" : Theme.liquid ? Theme.step(0.035) : Theme.bg
        Rectangle { visible: !page.contained; width: parent.width; height: 1; color: Theme.line }
        Row {
                anchors.verticalCenter: parent.verticalCenter
                x: page.contained ? 0 : Theme.liquid ? (parent.width - implicitWidth) / 2 : body.x
                spacing: 10
                Btn {
                    visible: page.at > 0
                    implicitHeight: 42
                    text: "Back"
                    onClicked: page.back()
                }
                Btn {
                    editorial: Theme.moonrise && primary
                    width: editorial ? Math.max(168, implicitWidth + 32) : implicitWidth
                    primary: page.step !== "ready" || checks.report.worst !== "problem"
                    implicitHeight: 42
                    text: page.step === "checking" ? "Skip the check"
                        : page.step === "ready" && checks.report.worst === "problem" ? "Continue anyway"
                        : page.at === page.steps.length - 1 ? (page.needsConsent ? "Allow recording" : "Open my clips")
                        : "Continue"
                    onClicked: page.step === "checking" ? page.decided = true : page.next()
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: page.step === "record"
                    text: "Game audio " + (page.cfg.audio.game ? "on" : "off")
                        + "  ·  Chat track " + (page.cfg.audio.chat ? "on" : "off")
                        + "\nMicrophone " + (page.cfg.audio.microphone ? "on" : "off")
                    color: page.cfg.audio.microphone ? Theme.warnWords : Theme.textDim
                    font.family: Theme.family
                    font.pixelSize: Theme.small
                    lineHeight: 1.3
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                }
                Btn {
                    visible: page.reviewAvailable
                    anchors.verticalCenter: parent.verticalCenter
                    text: flick.atYEnd ? "Review capture" : "Review audio"
                    onClicked: page.reviewOptions()
                }
                Btn {
                    visible: page.step === "record" && page.needsConsent
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Not now"
                    tip: "Open the library without recording. Finish setup later in Settings."
                    onClicked: if (page.flush()) { page.closed() }
                }
                Btn {
                    visible: page.step === "ready"
                    implicitHeight: 42
                    icon: "refresh"
                    text: checks.busy ? "Checking…" : "Check again"
                    enabled: !checks.busy
                    onClicked: if (page.flush()) checks.refresh()
                }
            }
        }
    }
