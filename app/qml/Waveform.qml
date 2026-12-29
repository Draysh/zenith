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

        onPaint: {
            const ctx = getContext("2d")
            ctx.clearRect(0, 0, width, height)
            if (!wave.peaks || wave.peaks.length === 0) {
                return
            }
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
