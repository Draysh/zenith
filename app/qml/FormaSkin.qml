import QtQuick
import Zenith

// A passive painted layer. Its owner supplies the semantic action and focus.
Loader {
    id: skin
    anchors.fill: parent
    property string kind
    property var model: ({})
    property int over: 0
    property int down: 0
    property bool action: kind === "switch" || kind === "checkbox" || kind === "shellSlider"
    property color dim: Theme.textDim
    // Wait for a real frame. A loaded renderer can still reject the request.
    readonly property bool painted: status === Loader.Ready && !!item && item.painted === true
    sourceComponent: Component {
        FormaTrack {
            // Hover and press changes reuse the same control description.
            // The description is the Rust cache key. Changing transparency
            // must repaint an idle control even when its model stays put.
            readonly property string description: JSON.stringify({
                kind: skin.kind, model: skin.model, moonrise: Theme.moonrise, reduceTransparency: Theme.reduceTransparency
            })
            state: ({
                version: 1, surface: description,
                reduced: Theme.quiet,
                hover: skin.over, down: skin.down,
                bg: Theme.bg, text: Theme.text, dim: skin.dim,
                line: Theme.line, face: Theme.hover,
                action: skin.action ? Theme.action : Theme.accentWords,
                record: Theme.recordWords
            })
        }
    }
}
