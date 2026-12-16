pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import qs.Commons
import qs.Commons as Commons

ColumnLayout {
    id: root
    required property var panel
    readonly property var words: panel.labels
    readonly property var snapshot: panel.snapshot
    property bool adding: false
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
            Column {
                width: parent.width
                visible: !root.setup || (!root.adding && !!root.snapshot.profiles)
                spacing: Style.space(5)
                Ink { text: root.words.t("profile").toUpperCase()+(root.snapshot.method ? "  ·  "+root.words.t(root.snapshot.method) : ""); color: Commons.Color.accent; font.bold: true; font.pixelSize: typeScale.bodySmall }
                Flow {
                    width: parent.width
                    spacing: Style.space(4)
                    Repeater {
                        model: root.snapshot.profiles || []
                        Action {
                            required property string modelData
                            text: modelData.replace(/</g,"‹").replace(/>/g,"›")
                            selected: modelData===root.snapshot.profile
                            enabled: !root.panel.busy && !root.panel.preview
                            width: Math.min(implicitWidth,body.width)
                            onClicked: root.panel.run("profile",{profile:modelData})
                        }
                    }
                    Action { text: "+ "+root.words.t("addAccount"); onClicked: root.adding=true }
                }
                Ink {
                    topPadding: Style.space(6)
                    text: root.words.t("account").toUpperCase()
                    color: Commons.Color.accent
                    font.bold:true
                    font.pixelSize: typeScale.bodySmall
                }
                Repeater {
                    model: root.snapshot.accounts || []
                    Rectangle {
                        id: account
                        required property var modelData
                        width: body.width
                        height: Style.space(32)
                        radius: Style.cornerRadius
                        color: Qt.alpha(Commons.Color.accent,accountHit.containsMouse?0.2:modelData.id===root.snapshot.account?0.12:0)
                        Ink {
                            anchors.verticalCenter: parent.verticalCenter
                            x: Style.space(8)
                            width: parent.width-2*x
                            text: (account.modelData.id===root.snapshot.account ? "●  ":"○  ") + account.modelData.name
                        }
                        MouseArea {
                            id: accountHit
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: !root.panel.busy && !root.panel.preview
                            onClicked: root.panel.run("account",{target:account.modelData.id})
                        }
                    }
                }
                Ink {
                    topPadding: Style.space(6)
                    text: root.words.t("calendars").toUpperCase()
                    color: Commons.Color.accent
                    font.bold:true
                    font.pixelSize: typeScale.bodySmall
                }
                Repeater {
                    model: root.panel.calendars
                    Rectangle {
                        id: book
                        required property var modelData
                        width: body.width
                        height: Style.space(34)
                        color: Qt.alpha(Commons.Color.accent,bookHit.containsMouse?0.16:0.05)
                        radius: Style.cornerRadius
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Style.space(8)
                            anchors.rightMargin: Style.space(8)
                            spacing: Style.space(9)
                            Ink {
                                text: book.modelData.selected ? "󰄲" : "󰄱"
                                color: book.modelData.color || Commons.Color.accent
                                font.pixelSize: typeScale.iconLarge
                            }
                            Ink {text: book.modelData.name; Layout.fillWidth: true; Layout.minimumWidth: 0}
                            Ink {text: root.words.t("readOnly"); visible: !book.modelData.write; opacity:0.65; font.pixelSize:typeScale.bodySmall}
                        }
                        MouseArea {
                            id: bookHit
                            anchors.fill: parent
                            enabled: !root.panel.busy && !root.panel.preview
                            hoverEnabled: true
                            onClicked: {
                                var ids=root.panel.calendars.filter(c => c.id===book.modelData.id ? !c.selected : c.selected).map(c => c.id)
                                root.panel.run("select",{selected:ids})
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
                            enabled: !root.panel.preview && !root.panel.busy
                            onClicked: root.panel.signIn(method.modelData)
                        }
                        Ink { text:root.words.t(method.modelData+"Hint"); width: parent.width; wrapMode: Text.Wrap; opacity:0.82 }
                    }
                }
            }
        }
    }
}
