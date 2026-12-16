const test = require("node:test")
const assert = require("node:assert/strict")
const d = require("../Dates.js")
const fs = require("node:fs")

test("ISO weeks and first weekday survive year boundaries", () => {
    const jan = new Date(2021,0,1,12)
    assert.equal(d.week(jan),"53")
    assert.equal(d.week(d.add(jan,3)),"01")
    assert.equal(d.key(d.first(jan,1)),"2020-12-28")
    assert.equal(d.key(d.first(jan,0)),"2020-12-27")
    assert.equal(d.progress(jan),0)
    assert.equal(d.progress(new Date(2024,11,31,5)),1)
})
test("DST, leap day and civil month stepping", () => {
    for (const n of [new Date(2026,2,7,12),new Date(2026,9,31,12)]) {
        const keys=Array.from({length:42},(_,i)=>d.key(d.add(n,i)))
        assert.equal(new Set(keys).size,42)
    }
    assert.equal(d.key(d.month(new Date(2024,0,31),1)),"2024-02-29")
})
test("week filter includes every overlapping date once",()=>{
    const start=new Date(2026,11,13)
    const e={day:"2026-12-12",last:"2026-12-14",color:"#aabbcc"}
    const rows=d.agenda(d.index([e,{day:"2026-12-20",last:"2026-12-21"}],start),start)
    assert.deepEqual(rows.filter(x=>x.event).map(x=>x.event),[e,e])
    assert.deepEqual(d.dots([e,e]),["#aabbcc"])
})
test("all built-in format families and custom alternatives",()=>{
    assert.equal(new Set(d.formats(false)).size,10)
    assert.equal(new Set(d.formats(true)).size,4)
    assert.ok(d.formats(false).includes("dddd h:mm:ss AP"))
    assert.equal(d.formats(false,"dddd HH:mm").length,10)
    assert.equal(d.formats(true,"custom").at(-1),"custom")
})
test("markup cannot reach the bar or an automatic text renderer",()=>{
    assert.equal(d.literal('<img src="file:///tmp/tracker">'),'‹img src="file:///tmp/tracker"›')
    const qml=fs.readdirSync('.').filter(x=>x.endsWith('.qml'))
    assert.match(fs.readFileSync("Ink.qml","utf8"),/textFormat:\s*Text.PlainText/)
    for(const name of qml.filter(f=>f!=="Ink.qml")){
        const text=fs.readFileSync(name,"utf8")
        assert.doesNotMatch(text,/\bText\s*\{/)
        assert.doesNotMatch(text,/tooltipText:.*(modelData|appointment|snapshot)/)
    }
})
test("combined requests show each occurrence once even over midnight or with repeated ids",()=>{
    const start=new Date(2026,11,13)
    const first={day:"2026-12-13",last:"2026-12-14",id:"1",reply:true,source:0,color:"#112233"}
    const other={...first,source:1,color:"#334455",response:"needs-action"}
    const rows=d.agenda(d.index([first,other,{...other,response:"accepted"},{...other,reply:false}],start),start)
    assert.deepEqual(d.requests(rows).map(r=>r.event),[first,other])
    assert.deepEqual(d.dots([first,other]),["#112233","#334455"])
})
test("a captured destination survives account reordering and filters out inaccessible books",()=>{
    const home={profile:"Home",key:"a",id:"1",state:"x",sender:"a@example.org",enabled:true,
        calendars:[{id:"book",write:true,selected:true}]}
    const office={...home,key:"b",profile:"Work",state:"y",sender:"b@example.org"}
    const accounts=[home,office,{...home,enabled:false},{...office,error:"offline"},
        {...home,calendars:[{write:false,selected:true},{write:true,selected:false}]}]
    assert.deepEqual(d.writable(accounts),[home,office])
    const picked=accounts[1]
    accounts.reverse()
    assert.deepEqual(d.scoped(picked,{id:"5",calendar:"book",profile:"Home"}),{
        id:"5",profile:"Work",key:"b",account:"1",calendar:"book",state:"y",sender:"b@example.org"})
    assert.equal(d.sourceLabel([home,office],home),"Home")
    assert.equal(d.sourceLabel([home,{...home,id:"2",name:"Shared"}],{...home,id:"2",name:"Shared"}),"Shared")
})
