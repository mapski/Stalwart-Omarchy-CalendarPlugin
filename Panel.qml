pragma ComponentBehavior: Bound
import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons as Commons
import qs.Ui as Ui
import "Dates.js" as Dates
import "Preview.js" as Preview

Ui.Panel {
    id: root
    required property var host
    required property Item trigger
    required property date now
    readonly property var api: root.bar
    moduleName: "io.github.mapski.stalwart-calendar"
    manageIpc: false
    readonly property var locale: Qt.locale(Commons.I18n.formatLocale)
    readonly property bool preview: setting("demoMode",false) === true
    readonly property string helper: Quickshell.env("HOME") + "/.local/bin/stalwart-calendar"
    readonly property alias labels: strings
    property date selected: new Date()
    readonly property int weekStart: Dates.startDay(setting("weekStartDay",""),locale.firstDayOfWeek)
    readonly property date first: Dates.first(selected,weekStart)
    function toggleWeek() {
        if (!browsing) return
        host.update({weekStartDay:weekStart===1?"sunday":"monday"})
        Qt.callLater(root.syncIfOpen)
    }
    function syncIfOpen() { if (opened) sync() }
    readonly property string startKey: Dates.key(first)
    readonly property string day: Dates.key(selected)
    property var snapshot: ({})
    property string loadedFrom: ""
    readonly property var accounts: snapshot.accounts || []
    readonly property var active: accounts.filter(a => a.enabled && !a.error)
    readonly property int failed: accounts.filter(a => !!a.error).length
    readonly property var writable: Dates.writable(accounts)
    readonly property bool hasSelection: active.some(a => (a.calendars || []).some(c => c.selected))
    readonly property var days: Dates.index(loadedFrom === startKey ? snapshot.events || [] : [],first)
    readonly property var rows: Dates.agenda(days,selected)
    readonly property var pending: Dates.requests(rows)
    property string page: "agenda"
    property var detail: ({})
    property string problem: ""
    property string timestamp: ""
    property bool busy: false
    property bool launchAfterSync: false
    property bool again: false
    property string request: ""
    property string requestedFrom: ""
    property string operation: ""
    readonly property bool browsing: page === "agenda" || page === "requests"
    readonly property bool connected: accounts.length>0
    readonly property bool hasAccess: connected && !problem && !busy && loadedFrom === startKey && !preview

    Commons.Translations { id: strings; directory: Qt.resolvedUrl("i18n") }

    function time(ms) { return new Date(ms).toLocaleTimeString(locale,/AP|ap/.test(host.pattern)?"h:mm AP":"HH:mm") }
    function label(d) {
        var k = Dates.key(d)
        return k === Dates.key(now) ? strings.t("today") : k === Dates.key(Dates.add(now,1)) ?
            strings.t("tomorrow") : d.toLocaleDateString(locale,"dddd")
    }
    property string todayKey: Dates.key(now)
    onTodayKeyChanged: {
        if (opened && browsing) { selected=new Date(); sync() }
    }
    function open() {
        if (root.opened) return
        selected = new Date()
        problem = ""
        page = "agenda"
        root.controller.show()
        sync()
    }
    function close() {
        root.controller.hide()
        detail = {}
        if (!busy) snapshot = {}
    }
    function switchPanel(direction) {
        return api && api.switchPanelFrom ? api.switchPanelFrom(host,direction) : false
    }
    function back() {
        if (page === "agenda") close()
        else { page = "agenda"; detail = {}; if (card.loadedContent) card.loadedContent.forceActiveFocus() }
    }
    function choose(d) {
        if (!browsing || d.getFullYear()<1900 || d.getFullYear()>2200) return
        selected = d
        if (loadedFrom!==startKey) sync()
    }
    function showEvent(e) {
        if (busy || !accounts[e.source]) return
        detail=Object.assign({},e,{owner:accounts[e.source]})
        page="details"
    }
    function act(op,owner,params) {
        if (!owner || !owner.key || busy || preview) return
        run(op,Dates.scoped(owner,params))
    }
    function signIn(method) {
        if (preview || (method!=="oauth" && method!=="app")) return
        close()
        Quickshell.execDetached(["omarchy-launch-terminal","-e",helper,"login",method])
    }
    function webmail() {
        if (preview) return
        var origin=detail.owner && detail.owner.webmail || snapshot.webmail
        if (!origin) {
            if (!opened) { launchAfterSync=true; open() }
            else page="sources"
            return
        }
        var url=origin + "/calendar/agenda/" + day
        if (/^https:\/\/[^/?#@\s]+\/calendar\/agenda\/\d{4}-\d\d-\d\d$/.test(url)) {
            close()
            Quickshell.execDetached(["omarchy-launch-webapp",url])
        }
    }
    function sync(discover) { run("sync",{discover:discover===true}) }
    function run(op,params) {
        if (preview) {
            if (op!=="sync") return
            snapshot=Preview.sample(now)
            loadedFrom=startKey
            const samplePage=setting("demoPage","agenda")
            if (samplePage==="details") showEvent(snapshot.events[1])
            else if (samplePage==="sources" || samplePage==="create" || samplePage==="display") page=samplePage
            return
        }
        if (busy) { if (op==="sync") again=true; return }
        requestedFrom=startKey
        operation=op
        var payload=Object.assign({op:op,from:startKey},params)
        request=JSON.stringify(payload)
        busy=true
        worker.stdinEnabled=true
        worker.running=true
        timeout.restart()
    }
    function complete(output) {
        timeout.stop()
        busy=false
        request=""
        if (!opened) {snapshot={}; again=false; launchAfterSync=false; return}
        if (output.error) {
            problem=output.error
            if (output.written || operation==="remove" || operation==="reply") page="agenda"
        } else {
            problem=""
            snapshot=output
            timestamp=time(Date.now())
            loadedFrom=requestedFrom
            if (output.written) page="agenda"
            if (output.setup) page="sources"
            if (output.written && accounts.some(a => a.written && a.error)) problem=strings.t("savedRefresh")
        }
        if (launchAfterSync) {
            launchAfterSync=false
            if (output.webmail) { webmail(); return }
        }
        if (again || startKey!==requestedFrom) { again=false; Qt.callLater(root.sync) }
    }
    Process {
        id: worker
        command: [root.helper,"rpc"]
        stdout: StdioCollector { id: result; waitForEnd: true }
        onStarted: {
            worker.write(root.request)
            worker.stdinEnabled=false
        }
        onExited: function(code) {
            var output
            try { if (code===0) output=JSON.parse(result.text) } catch (_) {}
            root.complete(output || {error:strings.t("helper")})
        }
    }
    Timer {
        id: timeout
        interval: 45000
        onTriggered: {
            if (worker.running) worker.running=false
            root.complete({error:strings.t("timeout")})
        }
    }
    Timer {
        interval: 60000
        repeat: true
        running: root.opened && root.browsing && root.connected && !root.busy &&
            !root.preview && root.setting("autoRefresh",true) === true && !(root.api && root.api.sessionLocked)
        onTriggered: root.sync()
    }
    Ui.KeyboardPanel {
        id: card
        owner: root.host
        anchorItem: root.trigger
        bar: root.bar
        open: root.opened
        focusTarget: card.loadedContent
        centerOnBar: false
        contentWidth: card.fittedContentWidth(Commons.Style.space(810))
        contentHeight: card.fittedContentHeight(Commons.Style.space(452))
        content: Planner { panel: root }
    }
}
