use crate::{auth, field};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

pub const CAL: &str = "urn:ietf:params:jmap:calendars";
const CORE: &str = "urn:ietf:params:jmap:core";

pub struct Client {
    agent: ureq::Agent,
    auth: String,
    api: String,
    pub session: Value,
}

impl Client {
    pub fn connect(agent: ureq::Agent, origin: &str, auth: String) -> Result<Self> {
        let mut url = format!("{origin}/.well-known/jmap");
        for _ in 0..4 {
            let response = agent.get(&url).header("Authorization", &auth).call()?;
            if response.status().is_redirection() {
                let location = response
                    .headers()
                    .get("location")
                    .context("No JMAP location")?
                    .to_str()?;
                let next = url::Url::parse(&url)?.join(location)?;
                url = auth::endpoint(origin, next.as_str())?;
                continue;
            }
            let session = auth::body(response)?;
            ensure!(
                session["capabilities"][CAL].is_object()
                    && session["accounts"].as_object().is_some_and(|a| a
                        .values()
                        .any(|account| account["accountCapabilities"][CAL].is_object())),
                "Calendar access unavailable. Check the account and sign-in."
            );
            let api = auth::endpoint(origin, field(&session, "apiUrl")?)?;
            return Ok(Self {
                agent,
                auth,
                api,
                session,
            });
        }
        bail!("JMAP discovery redirected too often")
    }
}

pub trait Session: Jmap {
    fn session(&self) -> &Value;
    fn batch(&self) -> usize {
        self.session()["capabilities"][CORE]["maxObjectsInGet"]
            .as_u64()
            .unwrap_or(50)
            .clamp(1, 128) as usize
    }
}

impl Session for Client {
    fn session(&self) -> &Value {
        &self.session
    }
}

pub trait Jmap {
    fn call(&self, name: &str, args: Value) -> Result<Value>;
}

impl Jmap for Client {
    fn call(&self, name: &str, args: Value) -> Result<Value> {
        let account = field(&args, "accountId")?.to_owned();
        let request = json!({"using":[CORE,CAL],"methodCalls":[[name,args,"c"]]});
        let result = auth::body(
            self.agent
                .post(&self.api)
                .header("Authorization", &self.auth)
                .send_json(request)?,
        )?;
        let row = &result["methodResponses"][0];
        ensure!(row[2] == "c", "Invalid call id");
        if row[0] == "error" {
            match row[1]["type"].as_str() {
                Some("stateMismatch") => bail!("Calendar changed. Refresh before continuing."),
                Some("forbidden") => bail!("Permission denied by Stalwart"),
                Some("invalidArguments") => bail!("{name} rejected its arguments"),
                _ => bail!("{name} failed"),
            }
        }
        ensure!(
            row[0] == name && row[1]["accountId"] == account,
            "Unexpected JMAP response"
        );
        Ok(row[1].clone())
    }
}
