pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import qs.Commons
import qs.Commons as Commons
import "Dates.js" as Dates

FocusScope {
    id: view
    readonly property var surface: Commons.Color.popups
    required property var panel
    readonly property var words: panel.labels
    readonly property bool narrow: width < Style.space(635)
    property bool monthOnly: false
    focus: true
    Keys.onPressed: function(event) {
        if (event.key === Qt.Key_Escape) { panel.back(); event.accepted=true; return }
        if (!panel.browsing || (event.modifiers & Qt.ControlModifier)) return
        var key=Commons.Util.readingKey(event)
        if (key===Qt.Key_Left || key===Qt.Key_Right) panel.choose(Dates.month(panel.selected,key===Qt.Key_Left?-1:1))
        else if (key===Qt.Key_Up || key===Qt.Key_Down) panel.choose(Dates.month(panel.selected,key===Qt.Key_Up?-12:12))
        else if (key===Qt.Key_PageUp || key===Qt.Key_PageDown) panel.choose(Dates.month(panel.selected,key===Qt.Key_PageUp?-1:1))
        else if (key===Qt.Key_T || key===Qt.Key_Return || key===Qt.Key_Enter) panel.choose(new Date())
        else if (event.text==="[" || event.text==="]") panel.choose(Dates.month(panel.selected,event.text==="["?-1:1))
        else if (event.text==="{" || event.text==="}") panel.choose(Dates.month(panel.selected,event.text==="{"?-12:12))
        else if (key===Qt.Key_W) panel.toggleWeek()
        else if (key===Qt.Key_R) panel.sync()
        else if (key===Qt.Key_C) panel.page="sources"
        else if (key===Qt.Key_N && !panel.busy && !panel.problem && panel.writable.length>0) panel.page="create"
        else if (key===Qt.Key_Tab || key===Qt.Key_Backtab) panel.switchPanel(key===Qt.Key_Backtab?-1:1)
        else return
        event.accepted=true
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: Style.space(12)
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Style.space(19)
            Month {
                visible: !view.narrow || (view.monthOnly && view.panel.browsing)
                Layout.preferredWidth: Style.space(330)
                Layout.fillWidth: view.narrow
                Layout.fillHeight: true
                panel: view.panel
                onPicked: view.monthOnly=false
            }
            Rectangle {
                visible: !view.narrow
                Layout.fillHeight: true
                implicitWidth: 1
                color: view.surface.text
                opacity: 0.16
            }
            Loader {
                id: right
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumWidth: 0
                visible: !view.narrow || !view.monthOnly || !view.panel.browsing
                sourceComponent: {
                    switch (view.panel.page) {
                    case "display": return displaySettings
                    case "details": return details
                    case "create": return editor
                    case "sources": return sources
                    default: return agenda
                    }
                }
                Component { id: displaySettings; Display {panel: view.panel} }
                Component { id: agenda; AgendaList { panel: view.panel } }
                Component { id: details; Details { panel: view.panel } }
                Component { id: editor; Editor { panel: view.panel } }
                Component { id: sources; Accounts { panel: view.panel } }
            }
        }
        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: view.surface.text; opacity: 0.16 }
        RowLayout {
            spacing: Style.space(5)
            Action {
                visible: view.narrow && view.panel.browsing
                text: view.monthOnly ? view.words.t("agenda") : view.panel.selected.toLocaleDateString(view.panel.locale,"MMM d")
                onClicked: view.monthOnly=!view.monthOnly
            }
            Action {
                text: "󰑐"
                tooltipText: view.words.t("refresh")
                enabled: !view.panel.busy && !view.panel.preview && (view.panel.browsing || view.panel.page==="sources" || !!view.panel.problem)
                onClicked: {if (view.panel.page!=="sources") view.panel.page="agenda"; view.panel.sync(true)}
            }
            Ink {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                font.pixelSize: typeScale.bodySmall
                color: view.panel.problem || view.panel.failed ? Commons.Color.urgent : view.surface.text
                opacity: view.panel.problem ? 1 : 0.8
                text: view.panel.preview ? view.words.t("preview") : view.panel.busy ? view.words.t("syncing") :
                    view.panel.problem || (view.panel.failed ? view.words.t("unavailable").arg(view.panel.failed) :
                    !view.panel.connected ? view.words.t("setup") : !view.panel.hasSelection ? view.words.t("pick") :
                    view.words.t("synced").arg(view.panel.timestamp) + (view.narrow ? "" : "  ·  " +
                    (view.panel.active.length>1 ? view.words.t("accounts").arg(view.panel.active.length) : view.panel.snapshot.zone)))
                wrapMode: Text.Wrap
                maximumLineCount: 2
            }
            Action {
                text: view.narrow ? "󰥔" : view.words.t("display")
                selected: view.panel.page==="display"
                onClicked: view.panel.page=view.panel.page==="display"?"agenda":"display"
            }
            Action {
                text: view.words.t("calendars")
                iconText: "󰃭"
                selected: view.panel.page==="sources"
                enabled: !view.panel.busy
                onClicked: view.panel.page=view.panel.page==="sources"?"agenda":"sources"
            }
            Action {
                text: "Bulwark ↗"
                visible: !!view.panel.snapshot.webmail || view.panel.preview
                enabled: !view.panel.preview
                onClicked: view.panel.webmail()
            }
        }
    }
}
