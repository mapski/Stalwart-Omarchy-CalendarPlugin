.import "Dates.js" as Dates
// Synthetic appointments only. This mode never runs the helper.
function sample(day) {
    var books = [
        {name:"Studio", color:"#9298ff", id:"1", source:1, selected:true, write:true},
        {name:"Personal", color:"#71c9a7", id:"1", source:0, selected:true, write:true},
        {name:"Community", color:"#edac6c", id:"2", source:0, selected:true, write:false}
    ]
    function entry(n,h,m,len,title,book,place) {
        var d=Dates.add(day,n)
        d.setHours(h,m,0,0)
        var c=books[book]
        return {id:title+n, title:title, day:Dates.key(d),last:Dates.key(d),start:d.getTime(),
            end:d.getTime()+len*60000,source:c.source,calendar:c.id,name:c.name,color:c.color,location:place,remove:c.write}
    }
    var meeting=entry(0,10,30,45,"Architecture review",0,"Video conference")
    Object.assign(meeting,{reply:true,response:"needs-action",organizer:"alex@example.org",meeting:true,
        remove:false,url:"https://meet.example.org/review",host:"meet.example.org"})
    var events=[entry(0,9,0,30,"Coffee with Maya",1,"The Roastery"),meeting,
        entry(0,11,0,30,"Bike fitting",1,"West End"),
        entry(1,8,30,60,"Waterfront run",1,"Harbourfront"),
        entry(1,12,30,60,"Open source lunch",2,"Community hall"),
        entry(2,11,0,30,"Design sync",0,"Online"),entry(4,16,0,90,"Photo walk",1,"West End")]
    meeting.overlap=true
    events[2].overlap=true
    for (var n=-26;n<=28;n++) if ((n<0 || n>6) && (n%3!==0)) {
        events.push(entry(n,10,0,30,"Planning",Math.abs(n)%3,""))
        if (n%4===0) events.push(entry(n,14,30,30,"Catch up",1,""))
    }
    return {profile:"Home",events:events,zone:"America/Toronto",
        palette:["#52b6f7","#71c9a7","#edac6c","#9298ff","#ed7896","#46c6cb","#df8edf","#acca60"],
        accounts:[
            {id:"1",key:"home",profile:"Home",name:"morgan@example.org",enabled:true,default:true,
                calendars:[books[1],books[2]],sender:"morgan@example.org",method:"oauth"},
            {id:"1",key:"work",profile:"Work",name:"morgan@studio.example",enabled:true,
                calendars:[books[0]],sender:"morgan@studio.example",method:"oauth"}
        ]}
}
