pragma ComponentBehavior: Bound
import QtQuick
import qs.Ui as Ui
import qs.Commons as Commons
import "Dates.js" as Dates

Ui.BarWidget {
    id: root
    readonly property var api: root.bar
    moduleName: "io.github.mapski.stalwart-calendar"
    readonly property color barForeground: api ? api.barForeground : Commons.Color.foreground
    readonly property bool opened: agenda.opened
    readonly property bool popoutSwitchClosing: agenda.popoutSwitchClosing
    readonly property var barMetrics: Commons.Style.bar
    readonly property real openPanelIndicatorWidth: root.vertical ? root.barSize : button.labelWidth
    readonly property real openPanelIndicatorHeight: Commons.Style.space(10)
    property date now: new Date()
    readonly property string pattern: root.vertical ? root.setting("verticalFormat","HH\n—\nmm") : root.setting("format","dddd HH:mm")
    readonly property var formats: Dates.formats(root.vertical,root.setting(root.vertical?"verticalFormatAlt":"formatAlt",""))
    function update(values) {
        var entry=Object.assign({},root.settings,values,{id:root.moduleName})
        if (root.bar && root.api.shell && typeof root.api.shell.updateEntryInline==="function")
            root.api.shell.updateEntryInline(root.moduleName,entry)
        root.settings=entry
    }
    function setFormat(pattern) {
        update(root.vertical ? {verticalFormat:pattern} : {format:pattern})
        resync()
    }
    function cycleFormat() {
        setFormat(formats[(formats.indexOf(pattern)+1)%formats.length])
    }
    Commons.ShellIpc {
        target: root.moduleName
        function resync(): void { root.broadcast("resync") }
        function refresh(): void { root.broadcast("resync") }
        function cycleFormat(): void { root.cycleFormat() }
        function toggleWeekStart(): void { agenda.toggleWeek() }
    }
    readonly property string label: Dates.literal(now.toLocaleString(Qt.locale(Commons.I18n.formatLocale),
        pattern.replace(/ww/g, Dates.week(now))))
    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    function isCovered(widget) { return "underFullscreen" in widget && widget.underFullscreen === true }
    readonly property bool covered: isCovered(root)
    readonly property bool locked: !!(root.api && root.api.sessionLocked)
    readonly property bool hiddenBar: !!(root.api && root.api.barHidden)
    function open() {
        if (root.covered || root.locked) return
        root.resync()
        agenda.open()
    }
    function close() { agenda.close() }
    function toggle() { if (opened) close(); else open() }
    function closeForPopoutSwitch() { agenda.closeForPopoutSwitch() }
    function resync() { root.now = new Date(); clock.restart() }
    onCoveredChanged: { if (root.covered) close(); else resync() }
    onLockedChanged: { if (root.locked) close(); else resync() }
    onHiddenBarChanged: if (!root.hiddenBar) resync()
    onPatternChanged: Qt.callLater(root.resync)

    Timer {
        id: clock
        readonly property int step: /s/.test(root.pattern) ? 1000 : 60000
        interval: step - (root.now.getTime() % step)
        running: true
        onTriggered: root.resync()
    }

    Commons.Translations { id: labels; directory: Qt.resolvedUrl("i18n") }
    Ui.WidgetButton {
        id: button
        anchors.fill: parent
        bar: root.bar
        foreground: root.barForeground
        text: root.vertical ? "" : root.label
        labelVisible: !root.vertical
        hasVisualContent: true
        fixedHeight: root.vertical ? stack.implicitHeight : -1
        tooltipText: labels.t("clockTip")
        pressFeedbackButtons: Qt.NoButton
        onPressed: function(code) {
            if (code === Qt.RightButton) root.cycleFormat()
            else if (code === Qt.MiddleButton) root.api.run("omarchy-menu-timezone")
            else root.toggle()
        }
        Column {
            id: stack
            anchors.verticalCenter: parent.verticalCenter
            x: root.fixedEdge==="end" ? button.width-width : root.fixedEdge==="start" ? 0 : (button.width-width)/2
            Repeater {
                model: root.vertical ? root.label.split("\n") : []
                Ink {
                    required property string modelData
                    width: root.barSize
                    height: root.barMetrics.iconSlot
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    color: root.barForeground
                    text: modelData
                }
            }
        }
    }

    Panel {
        id: agenda
        bar: root.bar
        settings: root.settings
        host: root
        trigger: button
        now: root.now
    }
}
