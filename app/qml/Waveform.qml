import QtQuick

// An audio track's shape, as bars. Only the part in view is drawn: the
// item is as wide as the window onto the track, `total` is how wide the
// whole track is at this zoom, and `offset` how far the view has moved.
//
// While the window is being sized the bars are not drawn again at every
// step. Stretch the previous image to follow the timeline width and the
// mixer lane height until both dimensions settle.
Item {
    id: wave
    property var peaks: []
    property color tint: Theme.textDim
    // How loud the track is set: the bars grow and shrink with it.
    property real gain: 1
    property real total: width
    property real offset: 0
    // Moonrise draws the sound as a ribbon of satin, and as grey cloth
    // where it was cut away: `spans` are the kept stretches, [from, to]
    // along the whole track. Null draws the bars.
    property var spans: null
    onSpansChanged: if (!rest.running) paper.requestPaint()
    property size drawn: Qt.size(0, 0)

    function draw() { drawn = Qt.size(width, height); paper.requestPaint() }
    function resize() {
        if (drawn.width < 1 || drawn.height < 1) draw()
        else rest.restart()
    }
    // What comes with a new width (the track's whole width, where the
    // view is) waits for the width to rest; a zoom or a scroll does not.
    function moved() { if (!rest.running) paper.requestPaint() }

    onPeaksChanged: paper.requestPaint()
    onTintChanged: paper.requestPaint()
    onGainChanged: paper.requestPaint()
    onHeightChanged: resize()
    onWidthChanged: resize()
    onTotalChanged: Qt.callLater(moved)
    onOffsetChanged: Qt.callLater(moved)
    Timer { id: rest; interval: 140; onTriggered: wave.draw() }

    Canvas {
        id: paper
        width: wave.drawn.width
        height: wave.drawn.height
        transform: Scale {
            xScale: wave.drawn.width > 0 ? wave.width / wave.drawn.width : 1
            yScale: wave.drawn.height > 0 ? wave.height / wave.drawn.height : 1
        }

        function ribbon(ctx) {
            const step = 2
            const points = Math.max(2, Math.floor(wave.total / step))
            const first = Math.max(0, Math.floor(wave.offset / step) - 1)
            const last = Math.min(points, Math.ceil((wave.offset + width) / step) + 1)
            const mid = height / 2
            const tops = []
            for (let i = first; i <= last; i++) {
                const from = Math.min(wave.peaks.length - 1, Math.floor(i * wave.peaks.length / points))
                const to = Math.max(from + 1, Math.floor((i + 1) * wave.peaks.length / points))
                let peak = 0
                for (let j = from; j < to && j < wave.peaks.length; j++) { peak = Math.max(peak, wave.peaks[j]) }
                tops.push(Math.max(0.9, Math.min(1, Math.sqrt(peak) * Math.min(wave.gain, 1.4)) * (height / 2 - 1)))
            }
            const shape = () => {
                ctx.beginPath()
                tops.forEach((h, i) => { const x = (first + i) * step - wave.offset; if (i) { ctx.lineTo(x, mid - h) } else { ctx.moveTo(x, mid - h) } })
                for (let i = tops.length - 1; i >= 0; i--) { ctx.lineTo((first + i) * step - wave.offset, mid + tops[i] * 0.86) }
                ctx.closePath()
            }
            // What was cut lies under it, in grey; the kept cloth over it.
            ctx.fillStyle = Theme.step(0.17)
            shape(); ctx.fill()
            if (!wave.spans.length) { return }
            ctx.save()
            ctx.beginPath()
            for (const [from, to] of wave.spans) { ctx.rect(from - wave.offset, 0, to - from, height) }
            ctx.clip()
            const at = t => Qt.rgba(wave.tint.r * t, wave.tint.g * t, wave.tint.b * t, 1)
            const light = ctx.createLinearGradient(0, 0, 0, height)
            light.addColorStop(0, at(1))
            light.addColorStop(0.3, at(0.92))
            light.addColorStop(0.5, at(0.72))
            light.addColorStop(0.66, at(0.42))
            light.addColorStop(1, at(0.3))
            ctx.fillStyle = Theme.bg
            ctx.fillRect(0, 0, width, height)
            ctx.fillStyle = light
            shape(); ctx.fill()
            // The crest catches the light.
            ctx.beginPath()
            tops.forEach((h, i) => { const x = (first + i) * step - wave.offset; if (i) { ctx.lineTo(x, mid - h) } else { ctx.moveTo(x, mid - h) } })
            ctx.strokeStyle = Qt.tint(wave.tint, "#59FFFFFF")
            ctx.lineWidth = 1.2
            ctx.stroke()
            ctx.restore()
        }

        onPaint: {
            const ctx = getContext("2d")
            ctx.clearRect(0, 0, width, height)
            if (!wave.peaks || wave.peaks.length === 0) {
                return
            }
            if (wave.spans) { ribbon(ctx); return }
            ctx.fillStyle = wave.tint
            const step = 3
            // The bars are counted along the whole track, so they stay where
            // they are as the view moves.
            const bars = Math.max(1, Math.floor(wave.total / step))
            const first = Math.max(0, Math.floor(wave.offset / step))
            const last = Math.min(bars, Math.ceil((wave.offset + width) / step))
            const mid = height / 2
            for (let i = first; i < last; i++) {
                const from = Math.floor(i * wave.peaks.length / bars)
                const to = Math.max(from + 1, Math.floor((i + 1) * wave.peaks.length / bars))
                let peak = 0
                for (let j = from; j < to && j < wave.peaks.length; j++) {
                    peak = Math.max(peak, wave.peaks[j])
                }
                // The square root lifts quiet parts so they can be seen.
                const h = Math.max(1.5, Math.min(1, Math.sqrt(peak) * Math.min(wave.gain, 1.4)) * (height - 4))
                ctx.fillRect(i * step - wave.offset, mid - h / 2, 2, h)
            }
        }
    }
}
