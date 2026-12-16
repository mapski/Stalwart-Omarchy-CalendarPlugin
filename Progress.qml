pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import qs.Commons
import qs.Commons as Commons
import "Dates.js" as Dates

Column {
    id: root
    required property var panel
    readonly property int year: panel.now.getFullYear()
    readonly property int birth: Number(panel.setting("birthYear",0))
    readonly property int span: Math.max(1,Number(panel.setting("lifeExpectancy",80)))
    spacing: Style.space(5)
    Repeater {
        model: root.birth>0 ? 2 : 1
        RowLayout {
            id: line
            required property int index
            readonly property real value: index===0 ? Dates.progress(root.panel.now) : Math.min(1,Math.max(0,(root.year-root.birth)/root.span))
            spacing: Style.space(10)
            width: root.width
            Ink { text: line.index===0 ? Commons.I18n.formatNumber(root.year) : root.panel.labels.t("life"); font.pixelSize: typeScale.bodySmall; opacity:0.72 }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: Style.space(5)
                color: Qt.alpha(Commons.Color.accent,0.19)
                radius: height/2
                Rectangle { height: parent.height; radius: parent.radius; width: parent.width*line.value; color: Commons.Color.accent }
                TapHandler {
                    onDoubleTapped: {
                        if (line.index===0) root.panel.page="display"
                        else root.panel.host.update({birthYear:0})
                    }
                }
            }
            Ink { text:Commons.I18n.formatNumber(Math.round(100*line.value))+"%";font.pixelSize:typeScale.bodySmall }
        }
    }
}
