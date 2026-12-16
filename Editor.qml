pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import qs.Commons
import qs.Commons as Commons
import qs.Ui as Ui
import "Dates.js" as Dates

ColumnLayout {
    id: root
    required property var panel
    readonly property var words: panel.labels
    property bool allDay: false
    property bool review: false
    property var owner: panel.writable.find(a => a.default) || null
    readonly property var books: owner ? owner.calendars.filter(c => c.selected && c.write) : []
    property int destination: 0
    readonly property bool inviting: !!guests.text.trim()
    readonly property bool valid: !!title.text.trim() && !!books[destination] &&
        (allDay || (/^([01]\d|2[0-3]):[0-5]\d$/.test(time.text) && duration.acceptableInput)) &&
        (!inviting || !!owner.sender)
    spacing: Style.space(12)
    RowLayout {
        Layout.fillWidth: true
        Ink { text: root.words.t("newEvent"); font.bold: true; font.pixelSize:typeScale.heading; Layout.fillWidth:true }
        Ink { text: root.panel.selected.toLocaleDateString(root.panel.locale,"ddd, MMM d"); color: Commons.Color.accent }
        Action { text:root.words.t("cancel"); onClicked:root.panel.back() }
    }
    Flickable {
        id: scroll
        clip: true
        Layout.fillWidth: true
        Layout.fillHeight: true
        contentHeight: form.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        Column {
            id: form
            width: scroll.width
            spacing: Style.space(11)
            Ui.TextField {
                id: title
                width: parent.width
                placeholderText: root.words.t("title")
                maximumLength: 180
                readOnly: root.review
                Component.onCompleted: Qt.callLater(function(){title.forceActiveFocus()})
            }
            RowLayout {
                width: parent.width
                enabled: !root.review
                Action {
                    text: root.words.t("allDay")
                    selected: root.allDay
                    bordered: true
                    onClicked: root.allDay=!root.allDay
                }
                Ink { text:root.words.t("time"); visible:!root.allDay }
                Ui.TextField {
                    id: time
                    text:"09:00"
                    maximumLength:5
                    visible:!root.allDay
                    Layout.preferredWidth:Style.space(72)
                }
                Ink { text:root.words.t("duration"); visible:!root.allDay }
                Ui.TextField {
                    id: duration
                    text:"30"
                    visible:!root.allDay
                    Layout.preferredWidth:Style.space(62)
                    validator: IntValidator { bottom:1; top:1440 }
                    maximumLength:4
                }
                Item { Layout.fillWidth:true }
            }
            Ui.TextField {
                id: place
                width: parent.width
                maximumLength: 400
                placeholderText:root.words.t("place")
                readOnly: root.review
            }
            Ink { text:root.words.t("account"); font.bold:true }
            Flow {
                width: parent.width
                enabled: !root.review
                spacing: Style.space(4)
                Repeater {
                    model: root.panel.writable
                    Action {
                        required property var modelData
                        selected: !!root.owner && modelData.key===root.owner.key && modelData.id===root.owner.id
                        text: Dates.literal(modelData.name)
                        width: Math.min(implicitWidth,form.width)
                        onClicked: {
                            root.destination=0
                            root.owner=modelData
                        }
                    }
                }
            }
            Ink { text:root.words.t("destination"); font.bold:true; visible: !!root.owner }
            Flow {
                width: parent.width
                enabled: !root.review
                spacing: Style.space(4)
                Repeater {
                    model: root.books
                    Action {
                        required property int index
                        required property var modelData
                        selected: index===root.destination
                        text: Dates.literal(modelData.name)
                        iconText: "●"
                        accent: modelData.color || Commons.Color.accent
                        foreground: accent
                        width: Math.min(implicitWidth,form.width)
                        onClicked:root.destination=index
                    }
                }
            }
            Ui.TextField {
                id: guests
                width: parent.width
                maximumLength: 512
                placeholderText:root.words.t("guests")
                visible: !root.review && (!!(root.owner && root.owner.sender) || root.inviting)
            }
            Ink {
                width: parent.width
                visible: root.inviting
                text: root.owner && root.owner.sender ? root.words.t("from").arg(root.owner.sender) : root.words.t("noSender")
                wrapMode:Text.Wrap
            }
            Ink {
                width: parent.width
                visible: root.review
                text:root.words.t("to").arg(guests.text)
                wrapMode: Text.Wrap
            }
        }
    }
    Row {
        spacing: Style.space(6)
        Action {
            primary: true
            text: root.words.t(root.inviting ? root.review ? "send":"invite" : "save")
            enabled: root.valid && root.panel.hasAccess
            onClicked: {
                if (root.inviting && !root.review) {root.review=true; return}
                root.panel.act("create",root.owner,{day:root.panel.day,title:title.text,time:time.text,minutes:Number(duration.text),
                    calendar:root.books[root.destination].id,place:place.text,allDay:root.allDay,
                    guests:guests.text,confirmed:root.review})
            }
        }
        Action { visible:root.review; text:root.words.t("edit"); onClicked:root.review=false }
    }
}
