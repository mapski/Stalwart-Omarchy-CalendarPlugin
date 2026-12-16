use crate::{
    Profile, field,
    jmap::{CAL, Client, Jmap},
};
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use url::Url;

const MAX_EVENTS: usize = 2048;

fn list(v: &Value) -> Result<&Vec<Value>> {
    v["list"].as_array().context("Expected JMAP list")
}
fn display(v: &Value, max: usize) -> String {
    v.as_str()
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(max)
        .collect()
}
fn id(v: &Value) -> Result<&str> {
    let s = field(v, "id")?;
    ensure!(s.len() <= 512, "Invalid identifier");
    Ok(s)
}
fn color(v: &Value) -> String {
    let s = v.as_str().unwrap_or_default();
    if s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|c| c.is_ascii_hexdigit()) {
        s.into()
    } else {
        String::new()
    }
}
fn date(v: &str) -> Result<NaiveDate> {
    let d = NaiveDate::parse_from_str(v, "%Y-%m-%d").context("Select a date")?;
    ensure!((1900..=2200).contains(&d.year()), "Date out of range");
    Ok(d)
}

pub fn run(client: &Client, p: &mut Profile, req: &Value) -> Result<Value> {
    let s = &client.session;
    let accounts: Vec<_> = s["accounts"]
        .as_object()
        .context("Missing accounts")?
        .iter()
        .filter(|(k, v)| k.len() <= 256 && v["accountCapabilities"][CAL].is_object())
        .take(128)
        .map(|(k, v)| json!({"id":k,"name":display(&v["name"],96)}))
        .collect();
    let op = field(req, "op")?;
    let primary = s["primaryAccounts"][CAL].as_str().unwrap_or_default();
    let candidate = if op == "account" {
        field(req, "target")?
    } else if p.account.is_empty() {
        primary
    } else {
        &p.account
    };
    let chosen = accounts.iter().find(|a| a["id"] == candidate);
    ensure!(
        chosen.is_some() || op == "sync" || op == "profile",
        "Account unavailable"
    );
    p.account = field(
        chosen
            .or_else(|| accounts.first())
            .context("No calendar account")?,
        "id",
    )?
    .into();
    let account = &p.account;
    let read_only = s["accounts"][account]["isReadOnly"] == true;
    let zone =
        iana_time_zone::get_timezone().map_err(|_| anyhow::anyhow!("Set a system time zone"))?;
    let raw=client.call("Calendar/get",json!({"accountId":account,"properties":["id","name","color","isDefault","isSubscribed","isVisible","myRights"]}))?;
    let mut calendars = vec![];
    for cal in list(&raw)? {
        let r = &cal["myRights"];
        if r["mayReadItems"] != true {
            continue;
        }
        let write = !read_only && (r["mayWriteAll"] == true || r["mayWriteOwn"] == true);
        let reply = !read_only && (r["mayRSVP"] == true || r["mayWriteAll"] == true);
        calendars.push(json!({"id":id(cal)?,"name":display(&cal["name"],96),"color":color(&cal["color"]),
            "write":write,"reply":reply,"all":!read_only && r["mayWriteAll"]==true,
            "default":cal["isDefault"]==true,"visible":cal["isSubscribed"]!=false && cal["isVisible"]!=false}));
    }
    ensure!(calendars.len() <= 256, "Too many calendars");
    calendars.sort_by_key(|c| {
        (
            c["default"] != true,
            c["name"].as_str().unwrap_or_default().to_lowercase(),
        )
    });
    let saved = p.calendars.get(account);
    for cal in &mut calendars {
        let active = match saved {
            None => cal["visible"] == true || cal["default"] == true,
            Some(ids) => ids.iter().any(|k| cal["id"] == *k),
        };
        cal["selected"] = json!(if op == "select" {
            req["selected"]
                .as_array()
                .context("Select calendars")?
                .contains(&cal["id"])
        } else {
            active
        });
    }
    let ids: Vec<_> = calendars
        .iter()
        .filter(|c| c["selected"] == true)
        .map(id)
        .collect::<Result<_>>()?;
    ensure!(ids.len() <= 32, "Select at most 32 calendars");
    if op == "select" {
        p.calendars
            .insert(account.clone(), ids.iter().map(|s| s.to_string()).collect());
    }
    let identities = client
        .call("ParticipantIdentity/get", json!({"accountId":account}))
        .ok();
    let addresses: Vec<_> = identities
        .as_ref()
        .and_then(|v| list(v).ok())
        .into_iter()
        .flatten()
        .filter_map(|i| {
            Some((
                i["isDefault"] == true,
                field(i, "calendarAddress").ok()?.to_string(),
            ))
        })
        .filter(|(_, s)| s.len() <= 320 && s.to_lowercase().starts_with("mailto:"))
        .collect();
    let sender = addresses
        .iter()
        .find(|i| i.0)
        .or_else(|| addresses.first())
        .map(|i| i.1.clone())
        .unwrap_or_default();
    let ctx = ContextData {
        account,
        zone: &zone,
        calendars: &calendars,
        addresses: &addresses,
        sender: &sender,
    };
    let from = date(field(req, "from")?)?;
    let written = match op {
        "create" | "remove" | "reply" => {
            change(client, &ctx, req)?;
            true
        }
        "sync" | "profile" | "account" | "select" => false,
        _ => bail!("Unknown operation"),
    };
    let snapshot = fetch(client, &ctx, &ids, from, client.batch());
    if written && snapshot.is_err() {
        return Ok(
            json!({"error":"Change accepted. Refresh to see the latest calendar.","written":true}),
        );
    }
    let (events, state) = snapshot?;
    Ok(
        json!({"accounts":accounts,"account":account,"calendars":calendars,"events":events,"state":state,
        "sender":sender.strip_prefix("mailto:").unwrap_or(&sender),"zone":zone,"written":written}),
    )
}

struct ContextData<'a> {
    account: &'a str,
    zone: &'a str,
    calendars: &'a [Value],
    addresses: &'a [(bool, String)],
    sender: &'a str,
}

fn fetch(
    api: &impl Jmap,
    ctx: &ContextData,
    selected: &[&str],
    from: NaiveDate,
    batch: usize,
) -> Result<(Vec<Value>, String)> {
    let mut ids = BTreeSet::new();
    let until = from + Duration::days(49);
    for calendar in selected {
        let mut position = 0;
        loop {
            let page=api.call("CalendarEvent/query",json!({"accountId":ctx.account,"timeZone":ctx.zone,
                "expandRecurrences":true,"position":position,"limit":batch,
                "filter":{"inCalendar":calendar,"after":format!("{from}T00:00:00"),"before":format!("{until}T00:00:00")}}))?;
            let rows = page["ids"].as_array().context("Missing event IDs")?;
            ensure!(
                rows.len() <= batch && position + rows.len() <= MAX_EVENTS,
                "Too many occurrences. Select fewer calendars."
            );
            for raw in rows {
                let key = raw
                    .as_str()
                    .filter(|s| !s.is_empty() && s.len() <= 512)
                    .context("Invalid event ID")?;
                ids.insert(key.to_string());
            }
            ensure!(
                ids.len() <= MAX_EVENTS,
                "Too many events. Select fewer calendars."
            );
            position += rows.len();
            if rows.len() < batch {
                break;
            }
        }
    }
    let mut events = vec![];
    let mut state = String::new();
    for chunk in ids.into_iter().collect::<Vec<_>>().chunks(batch) {
        let got = get_events(api, ctx, chunk)?;
        let next = field(&got, "state")?;
        ensure!(
            state.is_empty() || state == next,
            "Calendar changed during sync. Refresh."
        );
        state = next.into();
        let rows = list(&got)?;
        ensure!(rows.len() <= chunk.len(), "Unexpected event count");
        for raw in rows {
            ensure!(chunk.iter().any(|s| raw["id"] == *s), "Unexpected event ID");
            if let Some(e) = event(ctx, raw)? {
                events.push(e);
            }
        }
    }
    events.sort_by_key(|e| {
        (
            e["day"].as_str().unwrap_or_default().to_owned(),
            e["allDay"] != true,
            e["start"].as_i64(),
        )
    });
    Ok((events, state))
}

fn get_events(api: &impl Jmap, ctx: &ContextData, ids: &[String]) -> Result<Value> {
    api.call("CalendarEvent/get",json!({"accountId":ctx.account,"timeZone":ctx.zone,"ids":ids,
      "properties":["id","@type","calendarIds","title","start","utcStart","utcEnd","showWithoutTime",
        "status","organizerCalendarAddress","participants","locations","virtualLocations","recurrenceId","baseEventId","isOrigin","isDraft"]}))
}

fn meeting_link(raw: &Value) -> Option<Url> {
    raw["virtualLocations"].as_object()?.values().find_map(|v| {
        let text = field(v, "uri").ok()?;
        let u = Url::parse(text).ok()?;
        (text.len() <= 2048
            && u.scheme() == "https"
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none())
        .then_some(u)
    })
}
fn attendee<'a>(ctx: &ContextData, raw: &'a Value) -> Option<(&'a String, &'a Value)> {
    let organizer = raw["organizerCalendarAddress"].as_str()?;
    if raw["isOrigin"] == true
        || ctx
            .addresses
            .iter()
            .any(|(_, a)| a.eq_ignore_ascii_case(organizer))
    {
        return None;
    }
    let mut matched = raw["participants"].as_object()?.iter().filter(|(_, p)| {
        let address = p["calendarAddress"]
            .as_str()
            .map(String::from)
            .or_else(|| p["email"].as_str().map(|s| format!("mailto:{s}")))
            .unwrap_or_default();
        ctx.addresses
            .iter()
            .any(|(_, a)| a.eq_ignore_ascii_case(&address))
            && p["roles"]["owner"] != true
    });
    let first = matched.next()?;
    matched.next().is_none().then_some(first)
}
fn event(ctx: &ContextData, raw: &Value) -> Result<Option<Value>> {
    if raw["@type"] == "Task" || raw["status"] == "cancelled" {
        return Ok(None);
    }
    let Some(cal) = ctx.calendars.iter().find(|c| {
        c["selected"] == true && raw["calendarIds"][c["id"].as_str().unwrap_or_default()] == true
    }) else {
        return Ok(None);
    };
    let parse = |key| -> Result<_> {
        Ok(DateTime::parse_from_rfc3339(field(raw, key)?)
            .context("Invalid event time")?
            .with_timezone(&Local))
    };
    let start = parse("utcStart")?;
    let end = parse("utcEnd")?;
    ensure!(
        end >= start && (1900..=2201).contains(&start.year()),
        "Invalid event dates"
    );
    let all = raw["showWithoutTime"] == true;
    let day = if all {
        date(
            field(raw, "start")?
                .get(..10)
                .context("Invalid all-day event")?,
        )?
    } else {
        start.date_naive()
    };
    let last = if all {
        day + Duration::days((((end - start).num_seconds() + 43200) / 86400).clamp(1, 36525) - 1)
    } else {
        (end - Duration::milliseconds(1)).date_naive().max(day)
    };
    let me = attendee(ctx, raw);
    let org = display(&raw["organizerCalendarAddress"], 320);
    let meeting = raw["participants"]
        .as_object()
        .is_some_and(|m| !m.is_empty())
        || !org.is_empty();
    let multi = raw["calendarIds"].as_object().is_none_or(|m| m.len() != 1);
    let recurring = raw["recurrenceId"].is_string()
        || (raw["baseEventId"].is_string() && raw["baseEventId"] != raw["id"]);
    let can_remove = !multi
        && !recurring
        && cal["write"] == true
        && (!meeting || raw["isOrigin"] == true)
        && (cal["all"] == true || raw["isOrigin"] == true)
        && raw["isDraft"] != true;
    let link = meeting_link(raw);
    let location = raw["locations"]
        .as_object()
        .and_then(|m| m.values().next())
        .map(|v| display(&v["name"], 256))
        .unwrap_or_default();
    Ok(Some(
        json!({"id":id(raw)?,"title":display(&raw["title"],512),"calendar":cal["id"],"color":cal["color"],
        "name":cal["name"],"start":start.timestamp_millis(),"end":end.timestamp_millis(),"day":day.to_string(),"last":last.to_string(),
        "allDay":all,"location":location,"organizer":org.strip_prefix("mailto:").unwrap_or(&org),"meeting":meeting,
        "reply":me.is_some() && cal["reply"]==true && !multi && raw["isDraft"]!=true,"recurring":recurring,
        "response":me.map(|(_,p)|display(&p["participationStatus"],32)).unwrap_or_default(),"remove":can_remove,
        "url":link.as_ref().map(Url::as_str),"host":link.as_ref().and_then(Url::host_str)}),
    ))
}

fn create(ctx: &ContextData, req: &Value) -> Result<Value> {
    let cal = field(req, "calendar")?;
    ensure!(
        ctx.calendars
            .iter()
            .any(|c| c["id"] == cal && c["write"] == true && c["selected"] == true),
        "Choose a writable calendar"
    );
    let title = field(req, "title")?.trim();
    ensure!(
        !title.is_empty() && title.len() <= 512,
        "Enter an event title"
    );
    let d = date(field(req, "day")?)?;
    let all = req["allDay"] == true;
    let time = if all { "00:00" } else { field(req, "time")? };
    let start = NaiveDateTime::parse_from_str(&format!("{d} {time}"), "%Y-%m-%d %H:%M")
        .context("Use 24-hour time, for example 14:30")?;
    ensure!(
        all || start.and_local_timezone(Local).single().is_some(),
        "Choose an unambiguous local time"
    );
    let minutes = req["minutes"].as_u64().unwrap_or(30);
    ensure!(
        (1..=1440).contains(&minutes),
        "Duration must be 1–1440 minutes"
    );
    let mut obj = json!({"@type":"Event","uid":uuid::Uuid::new_v4().to_string(),"calendarIds":{(cal):true},"title":title,
        "start":start.format("%Y-%m-%dT%H:%M:%S").to_string(),"showWithoutTime":all,"useDefaultAlerts":false,"duration":if all{"P1D".into()}else{format!("PT{minutes}M")}});
    if !all {
        obj["timeZone"] = json!(ctx.zone);
    }
    if let Some(place) = req["place"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        ensure!(
            place.len() <= 512 && !place.contains(char::is_control),
            "Invalid location"
        );
        if place.starts_with("https://") {
            obj["virtualLocations"] = json!({"call":{"@type":"VirtualLocation","uri":place}});
            ensure!(
                meeting_link(&obj).is_some(),
                "Invalid HTTPS meeting address"
            );
        } else {
            obj["locations"] = json!({"room":{"@type":"Location","name":place}});
        }
    }
    let guests = req["guests"].as_str().unwrap_or_default().trim();
    if !guests.is_empty() {
        ensure!(
            !ctx.sender.is_empty() && req["confirmed"] == true,
            "Confirm the invitation"
        );
        let mut participants = json!({"owner":{"@type":"Participant","calendarAddress":ctx.sender,"roles":{"owner":true,"attendee":true},"participationStatus":"accepted"}});
        let mut seen = BTreeSet::new();
        for (i, mail) in guests.split(',').map(str::trim).enumerate() {
            ensure!(
                i < 20
                    && mail.len() <= 254
                    && mail
                        .split_once('@')
                        .is_some_and(|(l, r)| !l.is_empty() && !r.is_empty() && !r.contains('@'))
                    && mail
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"@._+-".contains(&b)),
                "Check guest emails (up to 20)"
            );
            let addr = format!("mailto:{mail}");
            ensure!(
                seen.insert(addr.to_lowercase())
                    && !ctx
                        .addresses
                        .iter()
                        .any(|(_, a)| a.eq_ignore_ascii_case(&addr)),
                "Check for duplicate guests or your own address"
            );
            participants[format!("guest{i}")] = json!({"@type":"Participant","calendarAddress":addr,"email":mail,"roles":{"attendee":true},"participationStatus":"needs-action","expectReply":true});
        }
        obj["participants"] = participants;
        obj["organizerCalendarAddress"] = json!(ctx.sender);
    }
    Ok(
        json!({"accountId":ctx.account,"create":{"event":obj},"sendSchedulingMessages":!guests.is_empty()}),
    )
}

fn change(api: &impl Jmap, ctx: &ContextData, req: &Value) -> Result<()> {
    let op = field(req, "op")?;
    let mut args = if op == "create" {
        create(ctx, req)?
    } else {
        let key = field(req, "id")?;
        let state = field(req, "state")?;
        ensure!(req["confirmed"] == true, "Confirmation needed");
        let got = get_events(api, ctx, &[key.into()])?;
        ensure!(
            got["state"] == state,
            "Calendar changed. Refresh before continuing."
        );
        let raw = list(&got)?
            .first()
            .filter(|r| r["id"] == key)
            .context("Event no longer available")?;
        let e = event(ctx, raw)?.context("Calendar selection changed")?;
        let mut args = json!({"accountId":ctx.account,"ifInState":state});
        if op == "remove" {
            ensure!(
                e["remove"] == true && e["meeting"] == req["meeting"],
                "Cannot remove this event"
            );
            args["destroy"] = json!([key]);
            args["sendSchedulingMessages"] = e["meeting"].clone();
        } else {
            let status = field(req, "response")?;
            ensure!(
                e["reply"] == true && matches!(status, "accepted" | "tentative" | "declined"),
                "Cannot answer this invitation"
            );
            let (pid, _) = attendee(ctx, raw).context("No unique attendee")?;
            let pointer = format!(
                "participants/{}/participationStatus",
                pid.replace('~', "~0").replace('/', "~1")
            );
            args["update"] = json!({(key):{(pointer):status}});
            args["sendSchedulingMessages"] = json!(true);
        }
        args
    };
    if op == "create" && req["state"].as_str().is_some_and(|s| !s.is_empty()) {
        args["ifInState"] = req["state"].clone();
    }
    let result = api
        .call("CalendarEvent/set", args)
        .context("Change not confirmed. Refresh before trying again.")?;
    let ok = match op {
        "create" => result["created"]["event"]["id"].is_string(),
        "remove" => result["destroyed"]
            .as_array()
            .is_some_and(|a| a.contains(&req["id"])),
        _ => result["updated"].get(field(req, "id")?).is_some(),
    };
    ensure!(
        ok,
        "Stalwart rejected the change. Refresh and check permissions."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    struct Mock<F: FnMut(&str, Value) -> Value>(RefCell<F>);
    impl<F: FnMut(&str, Value) -> Value> Jmap for Mock<F> {
        fn call(&self, name: &str, args: Value) -> Result<Value> {
            Ok(self.0.borrow_mut()(name, args))
        }
    }
    fn mock(f: impl FnMut(&str, Value) -> Value) -> impl Jmap {
        Mock(RefCell::new(f))
    }
    fn context<'a>(calendars: &'a [Value], addresses: &'a [(bool, String)]) -> ContextData<'a> {
        ContextData {
            account: "a",
            zone: "America/Toronto",
            calendars,
            addresses,
            sender: "mailto:me@example.org",
        }
    }
    fn book() -> Value {
        json!({"id":"work","selected":true,"write":true,"reply":true,"all":true})
    }
    fn appointment() -> Value {
        json!({"id":"event","@type":"Event","calendarIds":{"work":true},"title":"<img src=x>",
            "start":"2026-03-08T00:00:00","utcStart":"2026-03-08T05:00:00Z","utcEnd":"2026-03-09T04:00:00Z","showWithoutTime":true})
    }
    #[test]
    fn recurrence_query_pages_per_calendar_and_deduplicates() {
        let books = [book()];
        let ctx = context(&books, &[]);
        let mut gets = 0;
        {
            let api = mock(|method, a| {
                assert_eq!(a["accountId"], "a");
                if method == "CalendarEvent/query" {
                    assert_eq!(a["expandRecurrences"], true);
                    assert_eq!(a["timeZone"], "America/Toronto");
                    assert_eq!(a["filter"]["after"], "2026-03-01T00:00:00");
                    assert!(a["filter"]["inCalendar"].is_string());
                    if a["position"] == 0 {
                        json!({"ids":["event"]})
                    } else {
                        json!({"ids":[]})
                    }
                } else {
                    assert_eq!(method, "CalendarEvent/get");
                    gets += 1;
                    json!({"list":[appointment()],"state":"v1"})
                }
            });
            let (events, state) = fetch(
                &api,
                &ctx,
                &["work", "shared"],
                date("2026-03-01").unwrap(),
                1,
            )
            .unwrap();
            assert_eq!(state, "v1");
            assert_eq!(events.len(), 1);
            assert_eq!(events[0]["day"], events[0]["last"]);
            assert_eq!(events[0]["title"], "<img src=x>");
        }
        assert_eq!(gets, 1);
    }
    #[test]
    fn create_only_schedules_with_confirmed_guests() {
        let books = [book()];
        let ctx = context(&books, &[]);
        let mut req = json!({"title":"Review","calendar":"work","day":"2026-05-12","time":"13:15","minutes":45});
        let plain = create(&ctx, &req).unwrap();
        assert_eq!(plain["sendSchedulingMessages"], false);
        assert_eq!(plain["create"]["event"]["duration"], "PT45M");
        req["guests"] = json!("alex@example.org");
        assert!(create(&ctx, &req).is_err());
        req["confirmed"] = json!(true);
        let invite = create(&ctx, &req).unwrap();
        assert_eq!(invite["sendSchedulingMessages"], true);
        assert_eq!(
            invite["create"]["event"]["participants"]["guest0"]["calendarAddress"],
            "mailto:alex@example.org"
        );
        req["calendar"] = json!("unrelated");
        assert!(create(&ctx, &req).is_err());
    }
    #[test]
    fn stale_state_prevents_destruction() {
        let api = mock(|name, _| {
            assert_eq!(name, "CalendarEvent/get");
            json!({"state":"v2","list":[appointment()]})
        });
        let req = json!({"id":"event","op":"remove","confirmed":true,"state":"v1","meeting":false});
        assert!(
            change(&api, &context(&[book()], &[]), &req)
                .unwrap_err()
                .to_string()
                .contains("changed")
        );
    }
    #[test]
    fn recurring_and_multicalendar_removal_is_disabled() {
        let mut item = appointment();
        item["recurrenceId"] = json!("2026-03-08T00:00:00");
        assert_eq!(
            event(&context(&[book()], &[]), &item).unwrap().unwrap()["remove"],
            false
        );
        item["recurrenceId"] = Value::Null;
        item["calendarIds"]["another"] = json!(true);
        assert_eq!(
            event(&context(&[book()], &[]), &item).unwrap().unwrap()["remove"],
            false
        );
    }
    #[test]
    fn reply_only_for_matching_participant_and_exact_id() {
        let mut item = appointment();
        item["organizerCalendarAddress"] = json!("mailto:host@example.org");
        item["participants"] = json!({"p/a~b":{"calendarAddress":"mailto:ME@example.org"}});
        let api = mock(|method, a| {
            if method == "CalendarEvent/get" {
                return json!({"state":"v","list":[item]});
            }
            assert_eq!(method, "CalendarEvent/set");
            assert_eq!(a["ifInState"], "v");
            assert_eq!(a["sendSchedulingMessages"], true);
            assert_eq!(
                a["update"]["event"],
                json!({"participants/p~1a~0b/participationStatus":"tentative"})
            );
            json!({"updated":{"event":null}})
        });
        let req =
            json!({"op":"reply","id":"event","state":"v","confirmed":true,"response":"tentative"});
        assert!(change(&api, &context(&[book()], &[]), &req).is_err());
        change(
            &api,
            &context(&[book()], &[(true, "mailto:me@example.org".into())]),
            &req,
        )
        .unwrap();
    }
    #[test]
    fn failed_set_is_not_success() {
        let api = mock(|_, _| json!({"notCreated":{"event":{"type":"forbidden"}}}));
        let req = json!({"op":"create","title":"Test","calendar":"work","day":"2026-05-12","time":"13:15"});
        assert!(change(&api, &context(&[book()], &[]), &req).is_err());
    }
    #[test]
    fn only_https_conferences() {
        for uri in [
            "file:///tmp/x",
            "javascript:alert(1)",
            "https://site@evil.test",
            "http://example.org",
        ] {
            assert!(meeting_link(&json!({"virtualLocations":{"link":{"uri":uri}}})).is_none());
        }
        assert!(
            meeting_link(
                &json!({"virtualLocations":{"link":{"uri":"https://meet.example.org/test"}}})
            )
            .is_some()
        );
    }
}
