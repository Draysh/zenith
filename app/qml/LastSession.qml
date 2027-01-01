import QtQuick
import Zenith

// The top of the library: what was clipped the last time something was
// played, and the button that goes through all of it. The newest clip takes
// the place the moon has on the Moonrise cover. Sessions before it are a
// press away.
FocusScope {
    id: hero
    // [{ game, started, ended, span, clips }], the newest first.
    property var sessions: []
    // The session shown, kept by what it is: a clip saved meanwhile adds to
    // the list without changing what someone is looking at.
    property string shownKey: ""
    // How far the page is scrolled, for the words to leave before the bar.
    property real scrolled: 0
    property real edge: 40
    readonly property int at: Math.max(0, sessions.findIndex(s => keyOf(s) === shownKey))
    readonly property var session: sessions[at] || null
    readonly property var clips: session ? session.clips : []
    signal recap(var session)

    readonly property bool pictured: !picture.empty
    function keyOf(s) { return s.game + "\n" + s.started }
    function show(index) {
        const next = sessions[Math.max(0, Math.min(sessions.length - 1, index))]
        if (!next) { return }
        shownKey = index <= 0 ? "" : keyOf(next)
    }
    function spanWords(seconds) {
        const m = Math.round(seconds / 60)
        if (m < 1) { return "" }
        if (m < 60) { return m === 1 ? "1 minute" : m + " minutes" }
        const h = Math.round(m / 30) / 2
        return h === 1 ? "1 hour" : (h % 1 ? Math.floor(h) + "½" : h) + " hours"
    }
    readonly property string facts: {
        if (!session) { return "" }
        const words = [Theme.day(session.started), clips.length === 1 ? "1 clip" : clips.length + " clips"]
        if (clips.length > 1) {
            const span = spanWords(session.span)
            if (span) { words.push(span) }
        }
        return words.join(", ")
    }

    // ---- The picture: the session's clips, one melting into the next --------
    property int frame: 0
    property var stills: ({})
    readonly property var lead: clips.length ? clips[clips.length - 1 - frame % clips.length] : null
    readonly property string wanted: lead ? stills[lead.path] || "" : ""
    onSessionChanged: { frame = 0; ask(lead); if (session && (!wanted || keyOf(session) !== picture.of)) { picture.empty = true }; picture.of = session ? keyOf(session) : ""; if (wanted) { picture.show(wanted) } }
    onLeadChanged: ask(lead)
    onWantedChanged: if (wanted) { picture.show(wanted) }
    function ask(clip) {
        if (!clip || stills[clip.path] || !visible) { return }
        const ready = Media.still(clip.path, clip.seconds)
        if (ready) { keep(clip.path, ready) }
    }
    onVisibleChanged: if (visible) { ask(lead) }
    function keep(path, file) { stills = Object.assign({}, stills, { [path]: file }) }
    Connections {
        target: Media
        function onStillReady(path, file) { if (hero.clips.some(c => c.path === path)) { hero.keep(path, file) } }
    }
    Timer {
        interval: 7000
        repeat: true
        running: hero.visible && hero.Window.active && !Theme.quiet && hero.clips.length > 1 && hero.scrolled < hero.height / 2
        onTriggered: {
            // The next one is made ready first, and shown when it is.
            hero.frame = (hero.frame + 1) % hero.clips.length
        }
    }

    Item {
        id: picture
        x: Math.round(parent.width * 0.27)
        width: parent.width - x
        height: parent.height
        clip: true
        property bool second: false
        // No picture of this session yet: none, and not another game's.
        property bool empty: true
        property string of: ""
        // Never without what lets it come out of the page.
        visible: veil.status === Image.Ready || veil.progress > 0
        function show(file) {
            const now = second ? two : one
            if (now.file === file) { empty = false; return }
            const next = second ? one : two
            next.file = file
            if (next.status === Image.Ready) { turn(next) }
        }
        // Only a picture that can be seen takes the other's place.
        function turn(next) {
            if (next.file !== hero.wanted) { return }
            second = next === two
            empty = false
        }
        component Still: Image {
            id: still
            property bool on: false
            // Compared by this: an address with a space in it has two spellings.
            property string file: ""
            source: file ? Library.fileUrl(file) : ""
            // Enlarged from the lower left, where a game shows its world and
            // not its numbers.
            width: parent.width * 1.22
            height: parent.height * 1.22
            x: -parent.width * 0.04
            y: -parent.height * 0.2
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            sourceSize.width: 1920
            onStatusChanged: if (status === Image.Ready && !on) { picture.turn(still) }
            opacity: on && !picture.empty ? 1 : 0
            z: on ? 1 : 0
            // The one before stays whole under the one that comes.
            Behavior on opacity {
                SequentialAnimation {
                    PauseAnimation { duration: Theme.quiet || still.on || picture.empty ? 0 : 900 }
                    NumberAnimation { duration: Theme.quiet ? 0 : still.on ? 900 : picture.empty ? 200 : 1; easing.type: Easing.InOutSine }
                }
            }
            Accessible.ignored: true
        }
        Still { id: one; on: !picture.second }
        Still { id: two; on: picture.second }
    }
    MoonriseArt { id: veil; anchors.fill: picture; kind: "veil"; z: 1 }
    MoonriseArt {
        id: satin
        z: 2
        width: parent.width
        height: parent.height
        kind: "satin"
        opacity: status === Image.Ready || source != "" && progress > 0 ? 1 : 0
        // It comes up into place once, when the window opens.
        property real rise: Theme.quiet ? 0 : 40
        transform: Translate { y: satin.rise }
        Behavior on opacity { NumberAnimation { duration: Theme.quiet ? 0 : 500 } }
        onStatusChanged: if (status === Image.Ready && rise > 0) { settle.start() }
        NumberAnimation { id: settle; target: satin; property: "rise"; to: 0; duration: 900; easing.type: Easing.OutQuint }
    }

    // ---- The words ------------------------------------------------------------
    Column {
        id: words
        z: 3
        x: hero.edge
        width: parent.width - 2 * hero.edge
        anchors.bottom: parent.bottom
        anchors.bottomMargin: hero.height < 420 ? 22 : 40
        opacity: 1 - Math.max(0, Math.min(1, (hero.scrolled - 24) / Math.max(60, hero.height * 0.3)))
        Text {
            text: hero.at === 0 ? "Last session" : "Earlier session"
            color: Theme.accentWords
            font.family: Theme.family
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
        Text {
            id: game
            readonly property int largest: Math.round(Math.max(72, Math.min(hero.width * 0.115, (hero.height - 60) * (hero.height < 420 ? 0.31 : 0.38), 250)))
            // Its ink starts where the other words do, whatever the letter.
            x: -Math.round(ink.tightBoundingRect.x)
            TextMetrics { id: ink; font: game.font; text: game.text.charAt(0) }
            // A long name takes a second line before it runs out over the
            // bright of the picture.
            width: (text.length > 14 ? parent.width * 0.68 : parent.width) - x
            rightPadding: Math.round(font.pixelSize * 0.14)
            text: hero.session ? hero.session.game : ""
            textFormat: Text.PlainText
            // At this size the letters' hairlines need their true outlines.
            renderType: Text.NativeRendering
            color: Theme.text
            font.family: Theme.editorial
            font.italic: true
            font.pixelSize: text.length <= 12 ? largest : Math.max(46, Math.round(largest * Math.max(0.5, 12 / text.length)))
            lineHeight: 0.8
            wrapMode: Text.WordWrap
            maximumLineCount: 2
            elide: Text.ElideRight
            Accessible.role: Accessible.Heading
            Accessible.name: text
        }
        Text {
            topPadding: hero.height < 420 ? 2 : 8
            text: hero.facts
            color: Theme.text
            font.family: Theme.family
            font.pixelSize: 18
            font.features: { "tnum": 1 }
        }
        Item { width: 1; height: hero.height < 420 ? 16 : 26 }
        Row {
            spacing: 10
            SolidButton {
                id: play
                focus: true
                text: "Recap"
                icon: "play"
                tip: hero.clips.length === 1 ? "Play this clip" : "Play all " + hero.clips.length + " clips, in the order they happened"
                onClicked: hero.recap(hero.session)
            }
            Item { width: 6; height: 1 }
            PlainButton {
                visible: hero.sessions.length > 1
                anchors.verticalCenter: play.verticalCenter
                enabled: hero.at < hero.sessions.length - 1
                text: "Earlier"
                icon: "arrowLeft"
                tip: "The session before this one"
                onClicked: hero.show(hero.at + 1)
            }
            PlainButton {
                visible: hero.at > 0
                anchors.verticalCenter: play.verticalCenter
                text: "Later"
                trailing: "arrowRight"
                tip: "The session after this one"
                onClicked: hero.show(hero.at - 1)
            }
        }
    }
}
