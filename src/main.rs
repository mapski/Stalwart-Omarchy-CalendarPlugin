mod auth;
mod calendar;
mod desktop;
mod jmap;
mod unified;

use anyhow::{Context, Result, bail, ensure};
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::PathBuf,
};

#[derive(Default, Serialize, Deserialize)]
struct Config {
    active: String,
    profiles: BTreeMap<String, Profile>,
}
#[derive(Default, Serialize, Deserialize)]
struct Profile {
    server: String,
    key: String,
    webmail: Option<String>,
    account: String,
    calendars: BTreeMap<String, Vec<String>>,
    method: String,
    #[serde(default)]
    accounts: BTreeMap<String, Account>,
}

#[derive(Default, Serialize, Deserialize)]
struct Account {
    name: String,
    enabled: bool,
    colors: BTreeMap<String, String>,
}

fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 16384 && !s.contains(char::is_control))
        .with_context(|| format!("Invalid {key}"))
}

fn directory() -> Result<PathBuf> {
    let root = env::var_os("XDG_CONFIG_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or(PathBuf::from(env::var("HOME")?).join(".config"))
        .join("stalwart-calendar");
    fs::create_dir_all(&root)?;
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
    Ok(root)
}
impl Config {
    fn read() -> Result<(Self, File)> {
        let root = directory()?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(root.join("lock"))?;
        lock.try_lock()
            .context("Calendar is busy. Refresh shortly.")?;
        let file = root.join("profiles.json");
        let c = if file.try_exists()? {
            serde_json::from_slice(&fs::read(file)?)?
        } else {
            Self::default()
        };
        Ok((c, lock))
    }
    fn save(&self) -> Result<()> {
        let root = directory()?;
        let path = root.join("profiles.new");
        let mut f = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&path)?;
        serde_json::to_writer_pretty(&mut f, self)?;
        f.sync_all()?;
        fs::rename(path, root.join("profiles.json"))?;
        Ok(())
    }
}

fn prompt(label: &str) -> Result<String> {
    print!("{label}: ");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_string())
}

fn login(args: &[String]) -> Result<()> {
    let method = args.get(2).context("Choose oauth or app")?.to_string();
    let arg = |i: usize, label: &str| args.get(i).cloned().map_or_else(|| prompt(label), Ok);
    let name = arg(3, "Local profile name")?;
    ensure!(
        !name.is_empty() && name.len() <= 36 && !name.contains(char::is_control),
        "Choose a short profile name"
    );
    let server = auth::origin(&arg(4, "Stalwart HTTPS origin")?)?;
    let webmail = arg(5, "Bulwark HTTPS origin (optional)")?;
    let p = Profile {
        server,
        webmail: if webmail.is_empty() {
            None
        } else {
            Some(auth::origin(&webmail)?)
        },
        key: uuid::Uuid::new_v4().to_string(),
        method: method.clone(),
        ..Profile::default()
    };
    auth::login(&p, &method)?;
    let (mut c, _lock) = Config::read()?;
    let previous = c.profiles.insert(name.clone(), p);
    if c.active.is_empty() {
        c.active = name;
    }
    c.save()?;
    if let Some(old) = previous {
        auth::clear(&old)?;
    }
    println!("Signed in. Refresh the calendar to see your accounts.");
    Ok(())
}

fn rpc(req: &Value) -> Result<Value> {
    let (mut c, _lock) = Config::read()?;
    let before = serde_json::to_vec(&c)?;
    if c.profiles.is_empty() {
        return Ok(json!({"setup":true}));
    }
    let out = unified::run(&mut c, req, auth::connect)?;
    if before != serde_json::to_vec(&c)? {
        match c.save() {
            Err(_) if out["written"] == true => {
                return Ok(
                    json!({"written":true,"error":"Change accepted. Local settings could not be saved. Refresh."}),
                );
            }
            result => result?,
        }
    }
    Ok(out)
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("replace-clock") => desktop::apply(true),
        Some("restore-clock") => desktop::apply(false),
        Some("login") => {
            let result = login(&args);
            if args.len() == 3 {
                if let Err(ref e) = result {
                    eprintln!("{e}");
                }
                let _ = prompt("Press Enter to return");
            }
            result
        }
        Some("forget") => {
            let name = args.get(2).context("Specify a profile")?;
            let (mut c, _lock) = Config::read()?;
            let p = c.profiles.remove(name).context("Unknown profile")?;
            auth::clear(&p)?;
            if c.active == *name {
                c.active = c.profiles.keys().next().cloned().unwrap_or_default();
            }
            c.save()
        }
        Some("rpc") | Some("check") => {
            let check = args[1] == "check";
            let req: Value = if check {
                json!({"op":"sync","from":Local::now().date_naive() .to_string()})
            } else {
                serde_json::from_reader(io::stdin().lock().take(16384))?
            };
            let out = match rpc(&req) {
                Ok(v) if check => {
                    ensure!(v["setup"] != true, "Sign in first");
                    if let Some(msg) = v["error"].as_str() {
                        bail!("{msg}")
                    }
                    let accounts = v["accounts"].as_array().context("No accounts")?;
                    let failed = accounts.iter().filter(|a| a["error"].is_string()).count();
                    ensure!(
                        failed == 0,
                        "{failed} accounts unavailable. Open Calendars for details."
                    );
                    let enabled = accounts.iter().filter(|a| a["enabled"] == true).count();
                    ensure!(enabled > 0, "Enable an account first");
                    println!(
                        "Calendar access verified. {} active accounts, {} calendars, {} occurrences.",
                        enabled,
                        accounts
                            .iter()
                            .map(|a| a["calendars"].as_array().map_or(0, Vec::len))
                            .sum::<usize>(),
                        v["events"].as_array().map_or(0, Vec::len)
                    );
                    return Ok(());
                }
                Err(e) if check => return Err(e),
                Err(e) => json!({"error":e.to_string()}),
                Ok(v) => v,
            };
            println!("{out}");
            Ok(())
        }
        _ => bail!("Use login oauth|app [PROFILE SERVER WEBMAIL], check, or forget PROFILE"),
    }
}
