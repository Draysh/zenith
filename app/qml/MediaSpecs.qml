import QtQuick

// Technical readout shared by recording estimates and the actual export plan.
// Keep value and unit together when there is too little space for one line.
Flow {
    required property var specs
    spacing: 8
    Repeater {
        model: parent.specs
        Rectangle {
            required property var modelData
            width: group.implicitWidth + 18
            height: 28
            radius: Theme.couture.itemRadius
            color: Theme.raised
            Row {
                id: group
                anchors.centerIn: parent
                spacing: 6
                Icon {
                    name: modelData.icon
                    anchors.verticalCenter: parent.verticalCenter
                    size: 16
                    color: Theme.textDim
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.label
                    color: Theme.text
                    font.family: Theme.family
                    font.pixelSize: 13
                    font.features: { "tnum": 1 }
                    Accessible.role: Accessible.StaticText
                    Accessible.name: modelData.label
                }
            }
        }
    }
}
