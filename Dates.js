function literal(s) { return String(s).replace(/</g, "‹").replace(/>/g, "›") }
function two(n) { return String(n).padStart(2, "0") }
function key(d) { return [d.getFullYear(), two(d.getMonth()+1), two(d.getDate())].join("-") }
function add(d,n) { return new Date(d.getFullYear(),d.getMonth(),d.getDate()+n,12) }
function month(d,n) {
    var end = new Date(d.getFullYear(), d.getMonth()+n+1, 0, 12)
    return new Date(end.getFullYear(), end.getMonth(), Math.min(end.getDate(),d.getDate()), 12)
}
function first(d,start) {
    var head = new Date(d.getFullYear(),d.getMonth(),1,12)
    return add(head,-((head.getDay()-start+7)%7))
}
function week(d) {
    var thu=add(d,3-((d.getDay()+6)%7))
    return two(1+Math.floor((Date.UTC(thu.getFullYear(),thu.getMonth(),thu.getDate())-Date.UTC(thu.getFullYear(),0,1))/604800000))
}
function index(events,begin) {
    var days={}
    for (var i=0;i<49;i++) days[key(add(begin,i))]=[]
    for (var j=0;j<events.length;j++) {
        var e=events[j]
        if (e.day===e.last) {
            if (days[e.day]) days[e.day].push(e)
        } else {
            for(var day in days) if (day>=e.day && day<=e.last) days[day].push(e)
        }
    }
    return days
}
function agenda(days,d) {
    var result=[]
    for(var i=0;i<7;i++){
        var current=add(d,i)
        var items=days[key(current)] || []
        if(items.length) result.push({header:true,date:current,count:items.length})
        for(var j=0;j<items.length;j++) result.push({header:false,date:current,event:items[j]})
    }
    return result
}
function dots(rows) {
    var a=[]
    for(var j=0;j<rows.length && a.length<3;j++)
        if(a.indexOf(rows[j].color)<0) a.push(rows[j].color)
    return a
}
if (typeof module !== "undefined") module.exports={literal,key,add,month,first,week,index,agenda,dots}

function formats(vertical,extra) {
    var presets = vertical ? ["HH\n—\nmm", "h\n—\nmm\nAP", "dd\nMMM\n'W'ww\n''yy", "HH\nmm"] : []
    if (!vertical) {
        for (var parts of [["dddd ",""],["dddd ",":ss"],["",""],["ddd d MMM ",""]]) {
            var prefix=parts[0], seconds=parts[1]
            presets.push(prefix+"HH:mm"+seconds,prefix+"h:mm"+seconds+" AP")
        }
        presets.push("d MMMM 'W'ww yyyy","yyyy-MM-dd HH:mm")
    }
    if (extra && presets.indexOf(extra)<0) presets.push(extra)
    return presets
}
function progress(d) {
    var y=d.getFullYear()
    var jan=Date.UTC(y,0,1)
    return (Date.UTC(y,d.getMonth(),d.getDate())-jan)/(Date.UTC(y,11,31)-jan)
}
function startDay(value,locale) {
    if (typeof value==="number") return value%7
    var n=["sun","mon","tue","wed","thu","fri","sat"].indexOf(String(value).slice(0,3).toLowerCase())
    return n<0?locale%7:n
}
if (typeof module !== "undefined") Object.assign(module.exports,{formats,progress,startDay})

// The account reference is captured when a detail or editor opens. Never resolve a
// pending action through a newly sorted list or the preferred sign-in.
function scoped(owner, params) {
    return Object.assign({},params,{profile:owner.profile,key:owner.key,account:owner.id,
        state:owner.state,sender:owner.sender})
}
function writable(accounts) {
    return accounts.filter(a => a.enabled && !a.error &&
        (a.calendars || []).some(c => c.selected && c.write))
}
function requests(rows) {
    var seen=new Set()
    return rows.filter(row => {
        var e=row.event
        if (!e || !e.reply || (e.response && e.response!=="needs-action") || seen.has(e)) return false
        seen.add(e)
        return true
    })
}
function sourceLabel(accounts,owner) {
    if (!owner) return ""
    return accounts.some(a => a.profile===owner.profile && a.id!==owner.id) ? owner.name : owner.profile
}
if (typeof module !== "undefined") Object.assign(module.exports,{scoped,writable,requests,sourceLabel})
