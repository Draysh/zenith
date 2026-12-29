pragma Singleton
import QtQuick
import Zenith

// The look in one place: colours, sizes, type, and how numbers are worded.
QtObject {
    readonly property bool editorOptIn: Qt.application.arguments.includes("--forma-editor")
    readonly property bool liquid: editorOptIn
    readonly property FontLoader outfit: FontLoader { source: "qrc:/qt/qml/Zenith/fonts/Outfit-Regular.ttf" }
    readonly property FontLoader outfitBold: FontLoader { source: "qrc:/qt/qml/Zenith/fonts/Outfit-SemiBold.ttf" }
    readonly property FontLoader space: FontLoader { source: "qrc:/qt/qml/Zenith/fonts/SpaceGrotesk-VF.ttf" }
    readonly property bool feedback: editorOptIn || Qt.application.arguments.includes("--forma-feedback")
    readonly property bool quiet: Qt.application.arguments.includes("--forma-still")
    readonly property bool shell: Qt.application.arguments.includes("--forma-shell")
    readonly property bool still: (shell || liquid) && quiet
    // Surfaces, from the window back to what sits on top: a blue-black,
    // the dark of a screen that is switched off.
    // The background and the lines can be the user's own too (`look` in
    // the settings). The surfaces on a background of their own are steps
    // from it towards white (towards black on a light one), and on a light
    // one the words are dark.
    property string ownBg: ""
    property string ownLine: ""
    readonly property string bgDefault: liquid ? "#09090E" : "#06090B"
    readonly property string lineDefault: customBackground ? String(step(0.22)).toUpperCase() : liquid ? "#41414E" : "#25333D"
    readonly property bool customBackground: liquid && ownBg !== ""
    readonly property color bg: ownBg !== "" ? ownBg : bgDefault
    function luma(c) { return 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b }

    // Use linear sRGB luminance, as in Forma's contrast() helper. Preserve
    // the saved swatch and move only the rendered ink toward black or white.
    function luminance(c) {
        function linear(x) { return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4) }
        return 0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }
    function contrast(a, b) {
        const x = luminance(a), y = luminance(b)
        return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
    }
    function readable(c, minimum) {
        if (contrast(c, contrastBase) >= minimum) return c
        let lo = 0, hi = 1
        for (let i = 0; i < 10; ++i) {
            const mid = (lo + hi) / 2
            if (contrast(Qt.tint(c, Qt.rgba(pole, pole, pole, mid)), contrastBase) >= minimum) hi = mid
            else lo = mid
        }
        return Qt.tint(c, Qt.rgba(pole, pole, pole, hi))
    }
    readonly property bool light: liquid ? luminance(bg) > 0.179 : luma(bg) > 0.35
    readonly property real pole: light ? 0 : 1
    // On a mid-tone background take surfaces away from the text colour
    // so a raised card never makes the caption harder to read.
    readonly property bool reverseSteps: customBackground && contrast(bg, text) < 8
    function step(amount) {
        const v = reverseSteps ? 1 - pole : pole
        return Qt.tint(bg, Qt.rgba(v, v, v, amount))
    }
    readonly property color contrastBase: reverseSteps ? bg : hover
    // Match the window gradient at the edges of video surfaces without
    // flattening a live player or a scrolling library into extra textures.
    readonly property color backdropGlow: "#15152d"
    readonly property color backdropShade: "#0a0a11"
    function backdropAt(fraction) {
        if (customBackground) return bg
        const y = Math.max(0, Math.min(1, fraction))
        if (y < 0.21) return Qt.tint(bg, Qt.rgba(backdropGlow.r, backdropGlow.g, backdropGlow.b, y / 0.21))
        if (y < 0.56) return Qt.tint(backdropGlow, Qt.rgba(backdropShade.r, backdropShade.g, backdropShade.b, (y - 0.21) / 0.35))
        return Qt.tint(backdropShade, Qt.rgba(bg.r, bg.g, bg.b, (y - 0.56) / 0.44))
    }
    readonly property color surface: customBackground ? step(0.12) : liquid ? "#272733" : ownBg !== "" ? step(0.04) : "#0D1317"
    readonly property color raised: customBackground ? step(0.09) : liquid ? "#1e1e2b" : ownBg !== "" ? step(0.08) : "#151D23"
    readonly property color hover: customBackground ? step(0.16) : liquid ? "#30303f" : ownBg !== "" ? step(0.13) : "#1E2A32"
    readonly property color line: ownLine !== "" ? ownLine : !liquid && ownBg !== "" ? step(0.17) : lineDefault

    readonly property color text: customBackground ? (light ? "#000000" : "#ffffff") : liquid ? "#f8f8fb" : light ? "#0C1114" : "#EEF4F6"
    readonly property color textDim: customBackground ? readable(step(reverseSteps ? 0 : 0.74), 5.5) : liquid ? "#bcbcc9" : light ? "#39464D" : "#A9B8BF"
    readonly property color textFaint: customBackground ? readable(step(reverseSteps ? 0 : 0.63), 4.5) : liquid ? "#a5a5b6" : light ? "#56636A" : "#8496A0"

    // The two colours that speak can be the user's own (`look` in the
    // settings): "#RRGGBB", or "" for Zenith's. What goes with each (its
    // lighter shade under the pointer, the ink written on it) follows.
    property string ownAccent: ""
    property string ownAction: ""
    readonly property string accentDefault: liquid ? "#AFA7FF" : "#3DE0F5"
    readonly property string actionDefault: liquid ? "#AFA7FF" : "#FF3DA5"
    function use(look) {
        ownAccent = look && look.accent ? look.accent : ""
        ownAction = look && look.action ? look.action : ""
        ownBg = look && look.background ? look.background : ""
        ownLine = look && look.line ? look.line : ""
        iconSoon.restart()
    }
    // The app's icon is the mark in the same colours (see `useIcon` in the
    // settings). A moment after the last change: a colour being picked
    // changes many times a second.
    // The launcher is shared between both modes. Keep its original defaults.
    readonly property color brandAccent: ownAccent !== "" ? ownAccent : "#3DE0F5"
    property Timer iconSoon: Timer {
        interval: 400
        onTriggered: {
            const brand = ownAccent !== "" ? ownAccent : "#3DE0F5"
            Settings.useIcon(brand, ownAccent ? "" + ink(brandAccent) : "#02161A", ownAction !== "" ? ownAction : "#FF3DA5")
        }
    }
    Component.onCompleted: use(JSON.parse(Settings.load()).look)
    function lighter(c) { return Qt.tint(c, "#4DFFFFFF") }
    // Dark ink on a light colour, light ink on a dark one.
    function ink(c) {
        if (liquid) return luminance(c) > 0.179 ? "#000000" : "#FFFFFF"
        return luma(c) > 0.35 ? Qt.tint(c, "#E6000000") : "#FFFFFF"
    }

    readonly property color chosenAccent: ownAccent !== "" ? ownAccent : accentDefault
    readonly property color chosenAction: ownAction !== "" ? ownAction : actionDefault
    readonly property color accent: liquid ? readable(chosenAccent, 3) : chosenAccent
    readonly property color action: liquid ? readable(chosenAction, 3) : chosenAction
    readonly property color accentHover: liquid && !customBackground && !ownAccent ? "#c3bcff" : ownAccent !== "" || liquid ? lighter(accent) : "#7BEBFA"
    readonly property color actionHover: liquid && !customBackground && !ownAction ? "#c3bcff" : ownAction !== "" || liquid ? lighter(action) : "#FF6CBB"
    readonly property color accentInk: liquid && !customBackground && !ownAccent ? "#090910" : ownAccent !== "" || liquid ? ink(accent) : "#02161A"
    readonly property color actionInk: liquid && !customBackground && !ownAction ? "#090910" : ownAction !== "" || liquid ? ink(action) : "#22000F"
    function onWindow(c) {
        if (liquid) return readable(c, 4.5)
        return light && luma(c) > 0.3 ? Qt.darker(c, 1.9) : c
    }
    readonly property color accentWords: onWindow(accent)
    readonly property color recordBase: liquid ? "#ff6986" : "#FF5A3C"
    readonly property color warningBase: liquid ? "#ffca76" : "#FFB454"
    readonly property color record: customBackground ? onWindow(recordBase) : recordBase
    readonly property color recordWords: onWindow(record)
    readonly property color warn: customBackground ? onWindow(warningBase) : warningBase
    readonly property color good: liquid ? "#79e0b0" : "#6FE08A"
    readonly property color goodWords: onWindow(good)
    readonly property color warnWords: onWindow(warn)

    // Paper: the label on a tape. Clips and lists to read sit on it.
    readonly property color paper: "#F1EFE4"
    readonly property color paperInk: "#0C1114"
    readonly property color paperQuiet: "#56636A"
    readonly property color paperEdge: "#D8D5C6"
    readonly property color paperChosen: ownAccent !== "" ? Qt.tint(paper, Qt.rgba(accent.r, accent.g, accent.b, 0.3)) : "#C4EEF3"

    readonly property int radius: liquid ? 8 : 4
    readonly property int radiusLarge: liquid ? 14 : 6
    readonly property int gap: 8
    readonly property int pad: 16

    // The typefaces come with the app. Inter for reading, Anton (tall,
    // in capitals) for the names of things, Plex Mono for times and sizes.
    readonly property FontLoader interFont: FontLoader { source: "qrc:/qt/qml/Zenith/fonts/Inter.ttf" }
    readonly property FontLoader antonFont: FontLoader { source: "qrc:/qt/qml/Zenith/fonts/Anton-Regular.ttf" }
    readonly property FontLoader monoFont: FontLoader { source: "qrc:/qt/qml/Zenith/fonts/IBMPlexMono-Regular.ttf" }
    readonly property FontLoader monoMediumFont: FontLoader { source: "qrc:/qt/qml/Zenith/fonts/IBMPlexMono-Medium.ttf" }
    readonly property string family: liquid ? outfit.name : interFont.status === FontLoader.Ready ? interFont.name : Qt.application.font.family
    readonly property string titleFamily: liquid ? space.name : antonFont.status === FontLoader.Ready ? antonFont.name : family
    readonly property string monoFamily: liquid ? outfit.name : monoFont.status === FontLoader.Ready ? monoFont.name : "monospace"
    readonly property int small: 12
    readonly property int body: 14
    readonly property int title: 18
    readonly property int display: 26

    readonly property int quick: liquid ? quiet ? 0 : 70 : 120
    readonly property int smooth: liquid ? quiet ? 0 : 230 : 220

    // 75.4 -> "1:15"
    function duration(seconds) {
        const s = Math.max(0, Math.round(seconds))
        const m = Math.floor(s / 60)
        const h = Math.floor(m / 60)
        const two = n => (n < 10 ? "0" : "") + n
        return h > 0 ? h + ":" + two(m % 60) + ":" + two(s % 60) : m + ":" + two(s % 60)
    }

    // 75.432 -> "1:15.43", for the editor
    function timecode(seconds) {
        const s = Math.max(0, seconds)
        const m = Math.floor(s / 60)
        const rest = s - m * 60
        return m + ":" + (rest < 10 ? "0" : "") + rest.toFixed(2)
    }

    function size(bytes) {
        const mb = bytes / (1024 * 1024)
        if (mb >= 1024) {
            return (mb / 1024).toFixed(1) + " GB"
        }
        return (mb >= 10 ? Math.round(mb) : mb.toFixed(1)) + " MB"
    }

    // The day a clip was saved, the way one would say it.
    function day(epochSeconds) {
        const then = new Date(epochSeconds * 1000)
        const start = d => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
        const days = Math.round((start(new Date()) - start(then)) / 86400000)
        if (days === 0) {
            return "Today"
        }
        if (days === 1) {
            return "Yesterday"
        }
        if (days < 7) {
            return then.toLocaleDateString(Qt.locale(), "dddd")
        }
        const sameYear = then.getFullYear() === new Date().getFullYear()
        return then.toLocaleDateString(Qt.locale(), sameYear ? "d MMMM" : "d MMMM yyyy")
    }

    function clock(epochSeconds) {
        return new Date(epochSeconds * 1000).toLocaleTimeString(Qt.locale(), "HH:mm")
    }
}
