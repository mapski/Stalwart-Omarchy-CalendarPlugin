pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import qs.Commons
import qs.Commons as Commons
import "Dates.js" as Dates

ColumnLayout {
    id: root
    required property var panel
    readonly property var words: panel.labels
    readonly property var snapshot: panel.snapshot
    property bool adding: false
    readonly property bool interactive: !panel.busy && !panel.preview
    readonly property bool setup: adding || !panel.connected
    spacing: Style.space(12)
    RowLayout {
        Layout.fillWidth: true
        Ink {
            text: root.words.t(root.setup?"signIn":"calendars")
            font.pixelSize: typeScale.display
            font.bold: true
            Layout.fillWidth: true
        }
        Action {
            visible: !root.setup
            text: "+ "+root.words.t("addAccount")
            enabled: !root.panel.busy
            onClicked: root.adding=true
        }
        Action {
            text: root.words.t("done")
            bordered: true
            onClicked: { if (root.adding) root.adding=false; else root.panel.back() }
        }
    }
    Flickable {
        id: scroll
        Layout.fillWidth: true
        Layout.fillHeight: true
        boundsBehavior: Flickable.StopAtBounds
        contentHeight: body.implicitHeight
        clip: true
        Column {
            id: body
            width: scroll.width
            spacing: Style.space(10)
            Repeater {
                model: root.setup ? [] : root.panel.accounts
                Column {
                    id: account
                    required property var modelData
                    width: body.width
                    spacing: Style.space(4)
                    RowLayout {
                        width: parent.width
                        spacing: Style.space(3)
                        Action {
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            leftAlign: true
                            iconText: account.modelData.enabled ? "󰄲" : "󰄱"
                            text: Dates.literal(account.modelData.name)
                            selected: account.modelData.enabled
                            enabled: !!account.modelData.id && !root.panel.busy
                            onClicked: root.panel.act("account",account.modelData,{enabled:!account.modelData.enabled})
                        }
                        Action {
                            text: account.modelData.default ? "★" : "☆"
                            foreground: account.modelData.default ? Commons.Color.accent : surface.text
                            tooltipText: root.words.t("preferred")
                            enabled: !!account.modelData.enabled && !account.modelData.error && !root.panel.busy
                            onClicked: root.panel.act("default",account.modelData,{})
                        }
                    }
                    Ink {
                        width: parent.width
                        leftPadding: Style.space(10)
                        font.pixelSize: typeScale.bodySmall
                        opacity: 0.75
                        text: account.modelData.profile+"  ·  "+root.words.t(account.modelData.method)
                    }
                    Ink {
                        visible: !!account.modelData.error || (!!account.modelData.enabled && !(account.modelData.calendars || []).length)
                        width: parent.width
                        leftPadding: Style.space(10)
                        font.pixelSize: typeScale.bodySmall
                        color: account.modelData.error ? Commons.Color.urgent : Commons.Color.accent
                        wrapMode: Text.Wrap
                        text: account.modelData.error || root.words.t("noBooks")
                    }
                    Repeater {
                        model: account.modelData.calendars || []
                        Column {
                            id: book
                            required property var modelData
                            property bool choosing: false
                            width: account.width
                            spacing: Style.space(3)
                            RowLayout {
                                width: parent.width
                                spacing: Style.space(4)
                                Item { implicitWidth: Style.space(12) }
                                Action {
                                    text: "●"
                                    accent: book.modelData.color || Commons.Color.accent
                                    foreground: accent
                                    selected: book.choosing
                                    tooltipText: root.words.t("colour")
                                    enabled: !root.panel.busy
                                    onClicked: book.choosing=!book.choosing
                                }
                                Action {
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    leftAlign: true
                                    iconText: book.modelData.selected ? "󰄲" : "󰄱"
                                    text: Dates.literal(book.modelData.name)
                                    enabled: !root.panel.busy
                                    onClicked: {
                                        var ids=account.modelData.calendars.filter(c =>
                                            c.id===book.modelData.id ? !c.selected : c.selected).map(c => c.id)
                                        root.panel.act("select",account.modelData,{selected:ids})
                                    }
                                }
                                Ink { text: root.words.t("readOnly"); visible: !book.modelData.write; opacity:0.65; font.pixelSize:typeScale.bodySmall }
                            }
                            Flow {
                                width: parent.width
                                visible: book.choosing
                                Repeater {
                                    model: book.choosing ? [book.modelData.serverColor].concat(root.snapshot.palette || [])
                                        .filter((c,i,all) => !!c && all.indexOf(c)===i) : []
                                    Action {
                                        required property string modelData
                                        text: "●"
                                        selected: modelData===book.modelData.color
                                        accent: modelData
                                        foreground: accent
                                        enabled: !root.panel.busy
                                        horizontalPadding: Style.space(7)
                                        onClicked: {
                                            book.choosing=false
                                            root.panel.act("color",account.modelData,{calendar:book.modelData.id,color:modelData})
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Column {
                visible: root.setup
                spacing: Style.space(16)
                width: parent.width
                Ink { text: root.words.t("choose"); font.pixelSize: typeScale.title; font.bold:true }
                Repeater {
                    model: ["oauth","app"]
                    Column {
                        id: method
                        required property string modelData
                        width: body.width
                        spacing: Style.space(8)
                        Action {
                            text: root.words.t(method.modelData)+" ↗"
                            primary: method.modelData==="oauth"
                            bordered: !primary
                            enabled: root.interactive
                            onClicked: root.panel.signIn(method.modelData)
                        }
                        Ink { text:root.words.t(method.modelData+"Hint"); width: parent.width; wrapMode: Text.Wrap; opacity:0.82 }
                    }
                }
            }
        }
    }
}
