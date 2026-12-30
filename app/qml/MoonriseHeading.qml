// SPDX-License-Identifier: MIT
pragma ComponentBehavior: Bound
import QtQuick

// Use once at the head of a task. Keep filenames, rows and tabs in the body face.
// The host supplies the registered display family and the foreground color.
Text {
    required property bool moonrise
    required property string displayFamily
    property string bodyFamily: "Outfit"
    property string classicFamily: bodyFamily
    property int classicSize: 32
    property int displaySize: 44
    property int classicWeight: Font.DemiBold
    property int classicCaps: Font.MixedCase
    property bool classicItalic: false

    readonly property bool editorial: moonrise && displayFamily.length > 0
    font.family: editorial ? displayFamily : moonrise ? bodyFamily : classicFamily
    font.pixelSize: moonrise ? displaySize : classicSize
    font.weight: editorial ? Font.Normal : classicWeight
    font.italic: moonrise ? editorial : classicItalic
    font.capitalization: moonrise ? Font.MixedCase : classicCaps
    // Keep the italic terminal inside the line box, including when elided.
    rightPadding: editorial ? Math.ceil(font.pixelSize * 0.15) : 0
    textFormat: Text.PlainText
    maximumLineCount: 1
    elide: Text.ElideRight
}
