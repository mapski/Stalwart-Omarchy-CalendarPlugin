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
    readonly property var words: panel.labels
    readonly property bool requests: panel.page==="requests"
    spacing: Style.space(10)

    RowLayout {
        Layout.fillWidth: true
        spacing: Style.space(5)
        Ink {
            text: root.words.t(root.requests ? "requests":"agenda")
            font.pixelSize: typeScale.display
            font.bold: true
            Layout.fillWidth: true
            Layout.minimumWidth: 0
        }
        Action {
            visible: root.requests || root.panel.pending.length>0
            text: root.requests ? root.words.t("agenda") : root.words.t("requests")+" · "+Commons.I18n.formatNumber(root.panel.pending.length)
            bordered: true
            onClicked: root.panel.page=root.requests?"agenda":"requests"
        }
        Action {
            primary: true
            text: root.words.t("new")
            enabled: root.panel.writable.length>0 && !root.panel.busy && !root.panel.problem
            tooltipText: enabled?"":root.words.t("noWrite")
            onClicked: root.panel.page="create"
        }
    }

    ListView {
        id: list
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: root.requests ? root.panel.pending : root.panel.rows
        onModelChanged: positionViewAtBeginning()
        delegate: Item {
            id: row
            required property var modelData
            readonly property bool header: !!modelData.header
            readonly property var appointment: modelData.event || ({})
            readonly property var owner: root.panel.accounts[appointment.source]
            readonly property bool needsReply: !!appointment.reply && (!appointment.response || appointment.response==="needs-action")
            width: list.width
            height: Style.space(header?34:57)
            RowLayout {
                anchors.fill: parent
                visible: row.header
                spacing: Style.space(9)
                Ink {
                    text: row.header ? (root.panel.label(row.modelData.date)+"  ·  "+row.modelData.date.toLocaleDateString(root.panel.locale,"MMM d")).toUpperCase() : ""
                    font.pixelSize: typeScale.bodySmall
                    font.bold: true
                    font.letterSpacing: 1
                    color: Commons.Color.accent
                }
                Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: root.surface.text; opacity:0.16 }
            }
            Rectangle {
                anchors.fill: parent
                anchors.topMargin: Style.space(2)
                anchors.bottomMargin: Style.space(2)
                visible: !row.header
                radius: Style.cornerRadius
                color: Qt.alpha(Commons.Color.accent,hit.containsMouse?0.2:row.needsReply?0.11:0)
                RowLayout {
                    anchors.fill: parent
                    anchors.margins: Style.space(8)
                    spacing: Style.space(12)
                    Column {
                        Layout.preferredWidth: Style.space(70)
                        spacing: Style.space(3)
                        Ink {
                            font.bold: true
                            text: row.header ? "" : row.appointment.allDay ? root.words.t("allDay") :
                                Dates.key(row.modelData.date)>row.appointment.day ? root.words.t("more") : root.panel.time(row.appointment.start)
                        }
                        Ink {
                            font.pixelSize: typeScale.bodySmall
                            opacity: 0.68
                            text: row.header || row.appointment.allDay ? "" : root.panel.time(row.appointment.end)
                        }
                    }
                    Rectangle {
                        implicitWidth: Style.space(3)
                        implicitHeight: Style.space(34)
                        radius: width/2
                        color: row.appointment.color || Commons.Color.accent
                    }
                    Column {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        spacing: Style.space(4)
                        Ink {
                            width: parent.width
                            text: row.appointment.title || root.words.t("untitled")
                            font.pixelSize: typeScale.title
                            font.bold:true
                        }
                        Ink {
                            width: parent.width
                            text: [root.requests ? row.modelData.date.toLocaleDateString(root.panel.locale,"MMM d") : "",
                                root.panel.accounts.length>1 ? Dates.sourceLabel(root.panel.accounts,row.owner) : "",
                                row.appointment.name,row.appointment.overlap ? root.words.t("overlap") : row.appointment.location || row.appointment.host].filter(Boolean).join("  ·  ")
                            font.pixelSize: typeScale.bodySmall
                            opacity: 0.75
                        }
                    }
                    Ink {
                        visible: row.needsReply || !!row.appointment.url
                        font.bold: true
                        color: Commons.Color.accent
                        text: row.needsReply ? root.words.t("reply")+"  →" : "󰕧"
                    }
                }
                MouseArea {
                    id: hit
                    enabled: !root.panel.busy
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.panel.showEvent(row.appointment)
                }
            }
        }
        Column {
            anchors.centerIn: parent
            width: parent.width
            spacing: Style.space(14)
            visible: list.count===0
            Ink {
                anchors.horizontalCenter: parent.horizontalCenter
                text: "󰃭"
                color: Commons.Color.accent
                font.pixelSize: typeScale.displayLarge
            }
            Ink {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: root.panel.busy ? root.words.t("syncing") : root.panel.problem ? root.panel.problem :
                    !root.panel.connected ? root.words.t("setup") : !root.panel.hasSelection ?
                    (root.panel.failed ? root.words.t("unavailable").arg(root.panel.failed) : root.words.t("pick")) :
                    root.words.t(root.requests?"none":"empty")
            }
            Action {
                anchors.horizontalCenter: parent.horizontalCenter
                text: root.words.t(root.panel.connected?"calendars":"signIn")
                visible: !root.panel.busy
                bordered: true
                onClicked: root.panel.page="sources"
            }
        }
    }
}
