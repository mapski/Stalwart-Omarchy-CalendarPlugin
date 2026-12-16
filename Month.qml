pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import qs.Commons
import qs.Commons as Commons
import "Dates.js" as Dates

ColumnLayout {
    id: root
    readonly property var surface: Commons.Color.popups
    required property var panel
    signal picked()
    readonly property var words: panel.labels
    readonly property date d: panel.selected
    readonly property var selectedItems: panel.days[panel.day] || []
    readonly property real w: width/8
    readonly property color ink: root.surface.text
    readonly property color accent: Commons.Color.accent
    spacing: Style.space(12)
    RowLayout {
        Layout.fillWidth: true
        spacing: Style.space(1)
        Ink {
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            font.pixelSize: typeScale.display
            font.bold: true
            text: root.d.toLocaleDateString(root.panel.locale,"MMMM")
        }
        Ink {
            text: root.d.toLocaleDateString(root.panel.locale,"yyyy")
            color: root.accent
            font.pixelSize: typeScale.heading
            font.bold: true
            Layout.rightMargin: Style.space(8)
        }
        Action {
            text: Commons.I18n.rightToLeft ? "󰅂":"󰅁"
            tooltipText: root.words.t("previous")
            enabled: root.panel.browsing
            onClicked: root.panel.choose(Dates.month(root.d,-1))
        }
        Action {
            text: root.words.t("today")
            bordered: true
            enabled: root.panel.browsing
            onClicked: root.panel.choose(new Date())
        }
        Action {
            text: Commons.I18n.rightToLeft ? "󰅁":"󰅂"
            tooltipText: root.words.t("next")
            enabled: root.panel.browsing
            onClicked: root.panel.choose(Dates.month(root.d,1))
        }
    }
    Progress { panel: root.panel; Layout.fillWidth: true; visible: root.height>Style.space(320) }
    Row {
        Layout.fillWidth: true
        Ink {
            width: root.w
            horizontalAlignment: Text.AlignHCenter
            text: "W"
            color: root.accent
            font.bold: true
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.panel.toggleWeek()
            }
        }
        Repeater {
            model: 7
            Ink {
                required property int index
                width: root.w
                horizontalAlignment: Text.AlignHCenter
                text: Dates.add(root.panel.first,index).toLocaleDateString(root.panel.locale,"ddd").toUpperCase()
                font.pixelSize: typeScale.caption
                font.bold: true
                font.letterSpacing: 1
                opacity: 0.69
            }
        }
    }
    Grid {
        id: cells
        property real delta: 0
        WheelHandler {
            onWheel: function(event) {
                var result=Commons.Util.wheelSteps(cells.delta,event.angleDelta.y)
                cells.delta=result.remainder
                if (result.steps) root.panel.choose(Dates.month(root.d,-result.steps))
            }
        }
        columns: 8
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.preferredHeight: Style.space(244)
        Repeater {
            model: 48
            Item {
                id: cell
                required property int index
                readonly property bool number: index%8===0
                readonly property date date: Dates.add(root.panel.first,Math.floor(index/8)*7+(number?(4-root.panel.weekStart+7)%7:index%8-1))
                readonly property string iso: Dates.key(date)
                readonly property bool selected: !number && iso===root.panel.day
                readonly property bool current: !number && iso===Dates.key(root.panel.now)
                width: root.w
                height: cells.height/6
                Rectangle {
                    anchors.centerIn: parent
                    width: Math.min(parent.width-Style.space(3),parent.height-Style.space(2))
                    height: width
                    radius: Math.min(width/2,Math.max(Style.cornerRadius,Style.space(6)))
                    color: cell.selected ? root.accent : area.containsMouse ? Qt.alpha(root.accent,0.17) : "transparent"
                    border.width: cell.current && !cell.selected ? 1 : 0
                    border.color: root.accent
                    Ink {
                        anchors.centerIn: parent
                        anchors.verticalCenterOffset: -Style.space(2)
                        text: Commons.I18n.formatNumber(cell.number?Number(Dates.week(cell.date)):cell.date.getDate())
                        color: cell.selected ? Commons.Color.background : root.ink
                        opacity: cell.number?0.5:cell.date.getMonth()===root.d.getMonth()?1:0.35
                        font.bold: cell.selected || cell.current
                        font.pixelSize: cell.number?typeScale.bodySmall:typeScale.title
                    }
                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: Style.space(5)
                        spacing: Style.space(2)
                        Repeater {
                            model: cell.number?[]:Dates.dots(root.panel.days[cell.iso]||[])
                            Rectangle {
                                required property string modelData
                                width: Style.space(cell.selected ? 6 : 4)
                                height: width
                                radius: width/2
                                color: modelData || root.accent
                                border.width: cell.selected ? 1 : 0
                                border.color: Commons.Color.background
                            }
                        }
                    }
                }
                MouseArea {
                    id: area
                    anchors.fill: parent
                    enabled: root.panel.browsing && !cell.number
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {root.panel.choose(cell.date); root.picked()}
                }
            }
        }
    }
    Rectangle {
        Layout.fillWidth: true
        implicitHeight: Style.space(64)
        visible: root.height > Style.space(320)
        color: Qt.alpha(root.accent,0.11)
        radius: Style.cornerRadius
        RowLayout {
            anchors.fill: parent
            anchors.margins: Style.space(12)
            spacing: Style.space(13)
            Ink { text: root.d.toLocaleDateString(root.panel.locale,"dd"); color: root.accent; font.pixelSize: typeScale.displayLarge; font.bold: true }
            Column {
                Layout.fillWidth: true
                spacing: Style.space(2)
                Ink { width: parent.width; text: root.d.toLocaleDateString(root.panel.locale,"dddd"); font.bold:true; font.pixelSize: typeScale.title }
                Ink {
                    width: parent.width
                    text: root.words.t("week").arg(Dates.week(root.d))
                    opacity: 0.75
                    font.pixelSize: typeScale.bodySmall
                }
            }
            Ink {
                visible: root.panel.connected
                text: root.words.tn("events",root.selectedItems.length).arg(Commons.I18n.formatNumber(root.selectedItems.length))
            }
        }
    }
}
