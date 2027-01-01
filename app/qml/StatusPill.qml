import QtQuick
import Zenith

// What the recorder is doing, at the top of the window.
Rectangle {
    id: pill
    property var status: ({ running: true, state: "polling" })

    // The answer comes back by itself: a recorder that is slow to reply
    // does not hold the window up.
    function refresh() { Recorder.poll() }
    Connections {
        target: Recorder
        function onStatusReady(status) { pill.status = JSON.parse(status) }
    }
    Component.onCompleted: refresh()
    Timer { interval: 2000; running: pill.visible; repeat: true; onTriggered: pill.refresh() }

    readonly property bool capturing: status.state === "capturing" || status.state === "saving"
    readonly property string words: !status.running ? "Recorder is not running"
        : status.state === "polling" ? "Checking recorder"
        : status.state === "unavailable" ? "Recorder not responding"
        : status.state === "consent" ? "Finish setup to record"
        : status.state === "checking" ? "Checking capture devices"
        : status.state === "waiting" ? "Waiting for a game window"
        : status.state === "starting" ? "Starting capture"
        : status.state === "stopping" ? "Saving · stopping capture"
        : capturing ? "Buffering " + (status.display || "screen") + (status.audioWarning ? " · check audio" : "")
            + (status.graceSecs != null ? " · stops in " + status.graceSecs + " s" : " · " + status.bufferSecs + " s")
        : status.state === "failed" ? "Capture failed"
        : status.state === "restarting" ? "Restarting capture"
        : status.forced === false ? "Capture is off"
        : "Waiting for a game"

    implicitWidth: row.implicitWidth + 24
    implicitHeight: 30
    radius: Theme.radius
    color: Theme.surface
    border.color: Theme.line

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 8
        Rectangle {
            width: 8
            height: 8
            radius: 4
            anchors.verticalCenter: parent.verticalCenter
            color: pill.capturing ? ((pill.status.fallback || pill.status.audioWarning) ? Theme.warn : Theme.record) : !pill.status.running || pill.status.state === "failed" || pill.status.state === "unavailable" ? Theme.warn : Theme.textFaint
            SequentialAnimation on opacity {
                // Beside a game the window is drawn only when something changes.
                running: pill.capturing && !Theme.still && (!Theme.moonrise || pill.Window.active)
                loops: Animation.Infinite
                alwaysRunToEnd: true
                NumberAnimation { to: 0.35; duration: 900; easing.type: Easing.InOutSine }
                NumberAnimation { to: 1; duration: 900; easing.type: Easing.InOutSine }
            }
        }
        Text {
            text: pill.words
            color: Theme.textDim
            font.family: Theme.monoFamily
            font.pixelSize: Theme.liquid ? 13 : 11
            font.letterSpacing: Theme.liquid ? 0 : 1.2
            font.capitalization: Theme.liquid ? Font.MixedCase : Font.AllUppercase
            anchors.verticalCenter: parent.verticalCenter
        }
    }
    // What there is to know beyond the words: why it failed, or how it is
    // recording, and that the way it found is the slower one.
    readonly property string more: [
        status.detail || "",
        status.recording ? (status.fallback ? "Using a slower capture method. " : "Recording with ") + status.recording : ""
    ].filter(line => line !== "").join("\n")
    Accessible.role: Accessible.StaticText
    Accessible.name: words
    Accessible.description: more
    Tip { shown: hover.hovered && pill.more !== ""; text: pill.more }
    HoverHandler { id: hover }
}
