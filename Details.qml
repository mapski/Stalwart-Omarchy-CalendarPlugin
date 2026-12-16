pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import qs.Commons
import qs.Commons as Commons

ColumnLayout {
    id: root
    readonly property var surface: Commons.Color.popups
    required property var panel
    readonly property var words: panel.labels
    readonly property var e: panel.detail
    property string ask: ""
    spacing: Style.space(12)
    RowLayout {
        Layout.fillWidth: true
        Ink {
            text: root.words.t(root.e.reply?"meeting":"details")
            font.pixelSize: typeScale.heading
            font.bold: true
            Layout.fillWidth: true
        }
        Action { text: "← "+root.words.t("agenda"); onClicked: root.panel.back() }
    }
    Flickable {
        id: scroll
        Layout.fillWidth: true
        Layout.fillHeight: true
        boundsBehavior: Flickable.StopAtBounds
        contentHeight: info.implicitHeight
        clip: true
        Column {
            id: info
            width: scroll.width
            spacing: Style.space(13)
            Ink {
                text: "●  "+[root.e.name,root.e.owner && root.e.owner.name].filter(Boolean).join("  ·  ")
                color: root.e.color || Commons.Color.accent
                font.bold: true
                width: parent.width
            }
            Ink {
                width: parent.width
                font.pixelSize: typeScale.display
                font.bold: true
                text: root.e.title || root.words.t("untitled")
                wrapMode: Text.Wrap
            }
            Ink {
                width: parent.width
                wrapMode: Text.Wrap
                text: !root.e.day ? "" : root.e.allDay ? root.e.day + (root.e.last!==root.e.day?" – "+root.e.last:"")+" · "+root.words.t("allDay") :
                    new Date(root.e.start).toLocaleDateString(root.panel.locale,"ddd, MMM d")+"  ·  "+root.panel.time(root.e.start)+" – "+
                    (root.e.last!==root.e.day ? new Date(root.e.end).toLocaleDateString(root.panel.locale,"MMM d "):"")+root.panel.time(root.e.end)
                font.pixelSize: typeScale.title
            }
            Ink {
                visible: !!root.e.location
                width: parent.width
                text: "󰍎  "+(root.e.location || "")
                wrapMode: Text.Wrap
            }
            Ink {
                visible: !!root.e.organizer
                text: root.words.t("organizer")+"  ·  "+(root.e.organizer || "")
                width: parent.width
                wrapMode: Text.Wrap
                opacity: 0.8
            }
            RowLayout {
                width: parent.width
                visible: !!root.e.url
                Action {
                    primary: true
                    text: root.words.t("join")+" ↗"
                    enabled: !root.panel.preview
                    onClicked: {
                        var url=root.e.url
                        if (url && url.startsWith("https://")) { root.panel.close(); Qt.openUrlExternally(url) }
                    }
                }
                Ink { text: root.e.host || ""; Layout.fillWidth:true; Layout.minimumWidth:0 }
            }
            Rectangle { width: parent.width; height:1; color:root.surface.text; opacity:0.15 }
            Ink {
                visible: !!root.e.reply
                text: root.words.t("reply") + (root.e.recurring ? "  ·  "+root.words.t("occurrence") : "")
                color: Commons.Color.accent
                font.bold:true
            }
            Row {
                spacing: Style.space(6)
                visible: !!root.e.reply && !root.ask
                Repeater {
                    model: ["accepted","tentative","declined"]
                    Action {
                        required property string modelData
                        text: root.words.t(modelData)
                        bordered: true
                        selected: root.e.response===modelData
                        enabled: (root.panel.preview || root.panel.hasAccess) && !selected
                        onClicked: root.ask=modelData
                    }
                }
            }
            Action {
                visible: !!root.e.remove && !root.ask
                danger: true
                bordered: true
                enabled: root.panel.hasAccess
                text: root.words.t(root.e.meeting?"cancelMeeting":"remove")
                onClicked: root.ask="remove"
            }
            Ink {
                visible: !!root.ask
                width: parent.width
                wrapMode: Text.Wrap
                text: !root.ask ? "" : root.ask==="remove" ? root.words.t(root.e.meeting?"cancelQuestion":"deleteQuestion") :
                    root.words.t("replyQuestion").arg(root.words.t(root.ask))
            }
            Row {
                visible: !!root.ask
                spacing: Style.space(5)
                Action {
                    text: root.words.t("confirm")
                    enabled: root.panel.hasAccess
                    primary: true
                    onClicked: root.panel.act(root.ask==="remove"?"remove":"reply",root.e.owner,
                        {id:root.e.id,calendar:root.e.calendar,confirmed:true,response:root.ask,meeting:root.e.meeting})
                }
                Action { text:root.words.t("cancel"); onClicked:root.ask="" }
            }
        }
    }
}
