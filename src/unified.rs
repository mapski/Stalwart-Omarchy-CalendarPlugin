//! Merge independent JMAP namespaces for display. A mutation always has one destination.
use crate::{
    Account, Config, Profile, calendar, field,
    jmap::{CAL, Session},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const TOO_MANY: &str = "Too many events. Select fewer calendars.";
const PALETTE: [&str; 10] = [
    "#52b6f7", "#67caa4", "#f4ad59", "#a899ff", "#ed7896", "#46c6cb", "#df8edf", "#acca60",
    "#ff856c", "#879aff",
];

fn prepare(c: &mut Config, req: &Value) -> Result<()> {
    let op = field(req, "op")?;
    if op == "sync" {
        return Ok(());
    }
    let name = field(req, "profile")?;
    let id = field(req, "account")?;
    let p = c
        .profiles
        .get_mut(name)
        .filter(|p| req["key"] == p.key)
        .context("Sign-in changed. Refresh first.")?;
    let a = p.accounts.get_mut(id).context("Unknown calendar account")?;
    ensure!(
        a.enabled || op == "account",
        "Account disabled. Refresh first."
    );
    match op {
        "account" => {
            a.enabled = req["enabled"]
                .as_bool()
                .context("Choose account visibility")?
        }
        "default" => {
            c.active = name.to_string();
            p.account = id.to_string();
        }
        "color" => {
            let color = calendar::color(&req["color"]).to_ascii_lowercase();
            let book = a
                .colors
                .get_mut(field(req, "calendar")?)
                .context("Unknown calendar")?;
            ensure!(!color.is_empty(), "Invalid colour");
            *book = color;
        }
        "select" | "create" | "remove" | "reply" => {}
        _ => bail!("Unknown operation"),
    }
    Ok(())
}

fn discover(p: &mut Profile, session: &Value) -> Result<BTreeSet<String>> {
    let all = session["accounts"]
        .as_object()
        .context("Missing accounts")?;
    let available: BTreeSet<String> = all
        .iter()
        .filter(|(k, a)| {
            !k.is_empty()
                && k.len() <= 256
                && !k.contains(char::is_control)
                && a["accountCapabilities"][CAL].is_object()
        })
        .map(|(k, _)| k.clone())
        .collect();
    ensure!(
        !available.is_empty() && available.len() <= 128,
        "Check calendar account access"
    );
    if p.account.is_empty() {
        let primary = session["primaryAccounts"][CAL].as_str().unwrap_or_default();
        p.account = available
            .get(primary)
            .or_else(|| available.first())
            .unwrap()
            .clone();
    }
    // Preserve the 0.1 choice. Additional shared accounts require explicit opt-in.
    for id in &available {
        let a = p.accounts.entry(id.clone()).or_insert_with(|| Account {
            enabled: *id == p.account,
            ..Account::default()
        });
        a.name = calendar::display(&all[id]["name"], 96);
        if a.name.is_empty() {
            a.name = id.clone();
        }
    }
    Ok(available)
}

fn profile<S: Session>(
    name: &str,
    p: &mut Profile,
    req: &Value,
    sync: &Value,
    connect: &impl Fn(&Profile) -> Result<S>,
) -> Result<Vec<Value>> {
    let needs_connection =
        p.accounts.is_empty() || p.accounts.values().any(|a| a.enabled) || req["discover"] == true;
    let result = if needs_connection {
        connect(p).and_then(|client| {
            let available = discover(p, client.session())?;
            Ok((client, available))
        })
    } else {
        Err(anyhow::anyhow!("Disabled"))
    };
    let mut ids: Vec<_> = p.accounts.keys().cloned().collect();
    ids.sort_by_key(|id| id != &p.account);
    if ids.is_empty() {
        return Ok(vec![json!({"profile":name,"name":name,"method":p.method,
            "enabled":true,"error":result.err().context("Missing calendar account")?.to_string()})]);
    }
    let mut rows = Vec::new();
    let mut remaining = calendar::MAX_EVENTS;
    for id in ids {
        let a = &p.accounts[&id];
        let mut row = json!({"id":id,"name":a.name,"profile":name,"key":p.key,
            "method":p.method,"enabled":a.enabled,"webmail":p.webmail});
        if a.enabled {
            let target = req["profile"] == name
                && req["account"] == id
                && matches!(
                    req["op"].as_str(),
                    Some("create" | "remove" | "reply" | "select")
                );
            let load = match &result {
                Ok((client, available)) if available.contains(&id) => {
                    let read_only = client.session()["accounts"][&id]["isReadOnly"] == true;
                    calendar::run(
                        client,
                        p,
                        &id,
                        read_only,
                        if target { req } else { sync },
                        client.batch(),
                    )
                }
                Ok(_) => Err(anyhow::anyhow!("Account no longer available")),
                Err(e) => Err(anyhow::anyhow!(e.to_string())),
            };
            match load {
                Ok(Value::Object(mut data)) => {
                    let count = data
                        .get("events")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len);
                    if count > remaining {
                        data.remove("events");
                        data.insert("error".into(), json!(TOO_MANY));
                    } else {
                        remaining -= count;
                    }
                    row.as_object_mut().unwrap().extend(data);
                }
                Ok(_) => bail!("Invalid calendar response"),
                Err(e) if target => return Err(e),
                Err(e) => row["error"] = json!(e.to_string()),
            }
        }
        rows.push(row);
    }
    Ok(rows)
}

fn assign_colors(row: &mut Value, a: &mut Account, used: &mut BTreeSet<String>) {
    for book in row["calendars"].as_array_mut().into_iter().flatten() {
        let Some(id) = book["id"].as_str() else {
            continue;
        };
        let suggested = calendar::color(&book["color"]).to_ascii_lowercase();
        let count = a.colors.len();
        let current = a.colors.entry(id.to_string()).or_default();
        if !calendar::valid_color(current) {
            *current = if !suggested.is_empty() && !used.contains(&suggested) {
                suggested.clone()
            } else {
                PALETTE
                    .iter()
                    .find(|&&c| !used.contains(c))
                    .unwrap_or(&PALETTE[count % PALETTE.len()])
                    .to_string()
            };
            used.insert(current.clone());
        }
        book["serverColor"] = json!(suggested);
        book["color"] = json!(current);
    }
}

fn merge_events(events: &mut Vec<Value>, row: &mut Value, source: usize, a: &Account) {
    let Some(Value::Array(items)) = row.as_object_mut().unwrap().remove("events") else {
        return;
    };
    if events.len() + items.len() > calendar::MAX_EVENTS {
        row["error"] = json!(TOO_MANY);
        return;
    }
    for mut e in items {
        e["source"] = json!(source);
        if let Some(color) = e["calendar"].as_str().and_then(|k| a.colors.get(k)) {
            e["color"] = json!(color);
        }
        events.push(e);
    }
}

// With events in start order only the furthest running interval needs to be tracked.
fn order(events: &mut [Value]) {
    events.sort_by(|a, b| {
        a["day"]
            .as_str()
            .cmp(&b["day"].as_str())
            .then_with(|| (b["allDay"] == true).cmp(&(a["allDay"] == true)))
            .then_with(|| a["start"].as_i64().cmp(&b["start"].as_i64()))
    });
    let mut end = i64::MIN;
    let mut longest = 0;
    for i in 0..events.len() {
        let e = &events[i];
        let (Some(start), Some(stop)) = (e["start"].as_i64(), e["end"].as_i64()) else {
            continue;
        };
        if e["allDay"] == true || stop <= start {
            continue;
        }
        if start < end {
            events[longest]["overlap"] = json!(true);
            events[i]["overlap"] = json!(true);
        }
        if stop > end {
            longest = i;
            end = stop;
        }
    }
}

pub fn run<S: Session>(
    c: &mut Config,
    req: &Value,
    connect: impl Fn(&Profile) -> Result<S> + Sync,
) -> Result<Value> {
    prepare(c, req)?;
    let sync = json!({"op":"sync","from":field(req,"from")?});
    let mut used: BTreeSet<_> = c
        .profiles
        .values()
        .flat_map(|p| p.accounts.values())
        .flat_map(|a| a.colors.values().cloned())
        .collect();
    let mut accounts = Vec::new();
    let mut events = Vec::new();
    let mut profiles: Vec<_> = c.profiles.iter_mut().collect();
    profiles.sort_by_key(|(name, _)| **name != c.active);
    let mut out = json!({"profile":c.active,"palette":PALETTE,"written":false});
    // Bound parallel HTTPS sessions. Each worker owns one login and reuses its connection.
    for batch in profiles.chunks_mut(3) {
        let results = std::thread::scope(|s| {
            let workers: Vec<_> = batch
                .iter_mut()
                .map(|(name, p)| {
                    let (connect, sync) = (&connect, &sync);
                    s.spawn(move || profile(name, p, req, sync, connect))
                })
                .collect();
            workers
                .into_iter()
                .map(|w| {
                    w.join().unwrap_or_else(|_| {
                        Err(anyhow::anyhow!(
                            "Sync interrupted. Refresh before retrying any changes."
                        ))
                    })
                })
                .collect::<Vec<_>>()
        });
        for ((name, p), result) in batch.iter_mut().zip(results) {
            for mut row in result? {
                let default = **name == c.active && row["id"] == p.account;
                row["default"] = json!(default);
                if default || out["webmail"].is_null() {
                    out["webmail"] = json!(p.webmail);
                }
                if row["written"] == true {
                    out["written"] = json!(true);
                }
                if let Some(zone) = row.as_object_mut().unwrap().remove("zone") {
                    out["zone"] = zone;
                }
                if let Some(a) = row["id"].as_str().and_then(|id| p.accounts.get_mut(id)) {
                    assign_colors(&mut row, a, &mut used);
                    merge_events(&mut events, &mut row, accounts.len(), a);
                }
                accounts.push(row);
            }
        }
    }
    order(&mut events);
    out["events"] = Value::Array(events);
    out["accounts"] = Value::Array(accounts);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jmap::Jmap;
    use std::sync::Mutex;

    // Three independent logins intentionally reuse the same account, book, event and state.
    struct Fixture<'a> {
        key: String,
        session: Value,
        writes: &'a Mutex<Vec<(String, Value)>>,
        meeting: bool,
    }
    impl<'a> Fixture<'a> {
        fn new(p: &Profile, writes: &'a Mutex<Vec<(String, Value)>>) -> Self {
            Self {
                key: p.key.clone(),
                writes,
                meeting: false,
                session: json!({"primaryAccounts":{(CAL):"a"},"accounts":{"a":{
                    "name":p.key,"accountCapabilities":{(CAL):{}}}}}),
            }
        }
    }
    impl Session for Fixture<'_> {
        fn session(&self) -> &Value {
            &self.session
        }
    }
    impl Jmap for Fixture<'_> {
        fn call(&self, name: &str, args: Value) -> Result<Value> {
            let address = format!("mailto:{}@example.org", self.key);
            let start = match &*self.key {
                "home" => "14:00",
                "office" => "13:45",
                _ => "14:30",
            };
            Ok(match name {
                "Calendar/get" => json!({"list":[{"id":"book","name":"Calendar","color":"#FF8040",
                    "isDefault":true,"myRights":{"mayReadItems":true,"mayWriteAll":true}}]}),
                "ParticipantIdentity/get" => {
                    json!({"list":[{"isDefault":true,"calendarAddress":address}]})
                }
                "CalendarEvent/query" => json!({"ids":["event"]}),
                "CalendarEvent/get" => {
                    let mut e = json!({"id":"event","calendarIds":{"book":true},"title":self.key,
                        "utcStart":format!("2026-12-15T{start}:00Z"),
                        "utcEnd":if self.key=="club" {"2026-12-15T15:00:00Z"}else{"2026-12-15T14:30:00Z"}});
                    if self.meeting {
                        e["organizerCalendarAddress"] = json!("mailto:host@example.org");
                        e["participants"] = json!({(self.key.clone()):{"calendarAddress":address}});
                    }
                    json!({"state":"v","list":[e]})
                }
                "CalendarEvent/set" => {
                    self.writes.lock().unwrap().push((self.key.clone(), args));
                    json!({"created":{"event":{"id":"new"}},"updated":{"event":null},"destroyed":["event"]})
                }
                _ => panic!("unexpected {name}"),
            })
        }
    }
    fn legacy() -> Config {
        let mut c = Config {
            active: "home".into(),
            ..Config::default()
        };
        for name in ["home", "office", "club"] {
            let profile=serde_json::from_value(json!({"server":"https://mail.example.org",
                "key":name,"webmail":null,"account":"a","calendars":{"a":["book"]},"method":"oauth"})).unwrap();
            c.profiles.insert(name.into(), profile);
        }
        c
    }
    fn sync() -> Value {
        json!({"op":"sync","from":"2026-11-29"})
    }
    fn target(op: &str) -> Value {
        json!({"op":op,"profile":"office","key":"office","account":"a","calendar":"book","from":"2026-11-29"})
    }

    #[test]
    fn independent_ids_colours_overlap_and_preference_survive_reload() {
        let writes = Mutex::new(vec![]);
        let connect = |p: &Profile| Ok(Fixture::new(p, &writes));
        let mut c = legacy();
        let out = run(&mut c, &sync(), connect).unwrap();
        let events = out["events"].as_array().unwrap();
        assert_eq!(events.len(), 3);
        assert_eq!(events[0]["title"], "office");
        assert_eq!(events[1]["color"], "#ff8040");
        assert_eq!(events[0]["overlap"], true);
        assert_eq!(events[1]["overlap"], true);
        assert!(events[2]["overlap"].is_null());
        let colors: BTreeSet<_> = events
            .iter()
            .map(|e| e["color"].as_str().unwrap())
            .collect();
        assert_eq!(colors.len(), 3);
        for e in events {
            assert_eq!(
                out["accounts"][e["source"].as_u64().unwrap() as usize]["profile"],
                e["title"]
            );
        }
        let mut color = target("color");
        color["color"] = json!("#c9bd12");
        run(&mut c, &color, connect).unwrap();
        run(&mut c, &target("default"), connect).unwrap();
        let mut copy = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        let out = run(&mut copy, &sync(), connect).unwrap();
        assert_eq!(out["accounts"][0]["profile"], "office");
        assert_eq!(out["events"][0]["color"], "#c9bd12");
        assert_eq!(out["events"][1]["color"], "#ff8040");
        assert!(writes.lock().unwrap().is_empty());
    }
    #[test]
    fn disabled_login_is_skipped_and_other_sources_survive_an_outage() {
        let writes = Mutex::new(vec![]);
        let mut c = legacy();
        run(&mut c, &sync(), |p| Ok(Fixture::new(p, &writes))).unwrap();
        let mut req = target("account");
        req["enabled"] = json!(false);
        let out = run(&mut c, &req, |p| {
            assert_ne!(p.key, "office");
            if p.key == "home" {
                bail!("offline")
            }
            Ok(Fixture::new(p, &writes))
        })
        .unwrap();
        assert_eq!(out["accounts"][0]["error"], "offline");
        assert_eq!(out["events"].as_array().unwrap().len(), 1);
        assert_eq!(out["events"][0]["title"], "club");
        assert!(run(&mut c, &target("remove"), |p| Ok(Fixture::new(p, &writes))).is_err());
        req["enabled"] = json!(true);
        let out = run(&mut c, &req, |p| Ok(Fixture::new(p, &writes))).unwrap();
        assert_eq!(out["events"].as_array().unwrap().len(), 3);
    }
    #[test]
    fn secondary_jmap_accounts_opt_in_and_have_separate_calendar_filters() {
        let writes = Mutex::new(vec![]);
        let mut c = legacy();
        c.profiles.retain(|n, _| n == "home");
        let connect = |p: &Profile| {
            let mut f = Fixture::new(p, &writes);
            f.session["accounts"]["b"] =
                json!({"accountCapabilities":{(CAL):{}},"isReadOnly":true});
            Ok(f)
        };
        let out = run(&mut c, &sync(), connect).unwrap();
        assert_eq!(out["accounts"][1]["enabled"], false);
        let mut req = json!({"op":"account","profile":"home","key":"home","account":"b","enabled":true,"from":"2026-11-29"});
        let out = run(&mut c, &req, connect).unwrap();
        assert_eq!(out["events"].as_array().unwrap().len(), 2);
        assert_eq!(out["accounts"][1]["calendars"][0]["write"], false);
        req["op"] = json!("select");
        req["selected"] = json!([]);
        let out = run(&mut c, &req, connect).unwrap();
        assert_eq!(out["events"].as_array().unwrap().len(), 1);
        assert_eq!(out["events"][0]["source"], 0);
        assert_eq!(out["accounts"][1]["calendars"][0]["selected"], false);
    }
    #[test]
    fn mutations_are_sent_once_to_the_captured_identity_only() {
        let writes = Mutex::new(vec![]);
        let mut c = legacy();
        let connect = |p: &Profile| Ok(Fixture::new(p, &writes));
        run(&mut c, &sync(), connect).unwrap();
        let mut req = target("create");
        req.as_object_mut().unwrap().extend(
            json!({"title":"Review","day":"2026-12-15","time":"09:45","state":"v",
            "guests":"guest@example.org","sender":"home@example.org","confirmed":true})
            .as_object()
            .unwrap()
            .clone(),
        );
        assert!(run(&mut c, &req, connect).is_err());
        req["sender"] = json!("office@example.org");
        req["key"] = json!("stale");
        assert!(run(&mut c, &req, connect).is_err());
        req["key"] = json!("office");
        assert_eq!(run(&mut c, &req, connect).unwrap()["written"], true);
        req["op"] = json!("remove");
        req["meeting"] = json!(false);
        req["id"] = json!("event");
        req["calendar"] = json!("wrong");
        assert!(run(&mut c, &req, connect).is_err());
        req["calendar"] = json!("book");
        assert_eq!(run(&mut c, &req, connect).unwrap()["written"], true);
        req["op"] = json!("reply");
        req["response"] = json!("accepted");
        let out = run(&mut c, &req, |p| {
            Ok(Fixture {
                meeting: true,
                ..Fixture::new(p, &writes)
            })
        })
        .unwrap();
        assert_eq!(out["written"], true);
        let sent = writes.lock().unwrap();
        assert_eq!(sent.len(), 3);
        assert!(sent.iter().all(|(key, args)| key == "office"
            && args["accountId"] == "a"
            && args["ifInState"] == "v"));
        assert_eq!(
            sent[0].1["create"]["event"]["organizerCalendarAddress"],
            "mailto:office@example.org"
        );
        assert_eq!(sent[1].1["destroy"], json!(["event"]));
        assert_eq!(
            sent[2].1["update"]["event"]["participants/office/participationStatus"],
            "accepted"
        );
    }
}
