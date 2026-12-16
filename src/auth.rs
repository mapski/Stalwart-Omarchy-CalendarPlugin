//! Stalwart device grants and app passwords. No secrets cross the QML boundary.
use crate::{Profile, field};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use url::Url;

const SCOPE: &str = "urn:ietf:params:oauth:scope:calendars";
const DEVICE: &str = "urn:ietf:params:oauth:grant-type:device_code";
const APP: &str = "io.github.mapski.stalwart-calendar";

#[derive(Serialize, Deserialize)]
enum Credential {
    App {
        user: String,
        password: String,
    },
    OAuth {
        client: String,
        token: String,
        refresh: String,
        expires: i64,
        endpoint: String,
    },
}

pub fn origin(input: &str) -> Result<String> {
    let url = Url::parse(input)?;
    ensure!(
        url.path() == "/" && url.query().is_none() && url.fragment().is_none(),
        "Enter an HTTPS origin without a path"
    );
    endpoint(&url.origin().ascii_serialization(), input)?;
    Ok(url.origin().ascii_serialization())
}

pub fn endpoint(origin: &str, input: &str) -> Result<String> {
    let url = Url::parse(input)?;
    ensure!(
        url.scheme() == "https"
            && url.has_host()
            && url.origin().ascii_serialization() == origin
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none(),
        "Untrusted server address"
    );
    Ok(url.to_string())
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .into()
}

pub fn body(mut r: ureq::http::Response<ureq::Body>) -> Result<Value> {
    ensure!(
        r.status().is_success(),
        "Stalwart returned HTTP {}",
        r.status().as_u16()
    );
    Ok(r.body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_json()?)
}

fn form(agent: &ureq::Agent, address: &str, data: &[(&str, &str)]) -> Result<Value> {
    let mut r = agent.post(address).send_form(data.iter().copied())?;
    ensure!(
        r.status().is_success() || r.status().as_u16() == 400,
        "OAuth endpoint returned HTTP {}",
        r.status().as_u16()
    );
    Ok(r.body_mut().with_config().limit(65536).read_json()?)
}

fn grant(v: &Value, client: String, endpoint: String) -> Result<Credential> {
    ensure!(v["error"].is_null(), "Authorization failed. Sign in again.");
    if let Some(scope) = v["scope"].as_str() {
        ensure!(
            scope.trim() == SCOPE,
            "Server granted a different OAuth scope"
        );
    }
    Ok(Credential::OAuth {
        client,
        endpoint,
        token: field(v, "access_token")?.into(),
        refresh: field(v, "refresh_token")?.into(),
        expires: Utc::now().timestamp() + v["expires_in"].as_i64().unwrap_or(300).clamp(1, 86400),
    })
}

fn device(agent: &ureq::Agent, origin: &str) -> Result<Credential> {
    let metadata = body(
        agent
            .get(format!("{origin}/.well-known/oauth-authorization-server"))
            .call()?,
    )?;
    let address = |key| endpoint(origin, field(&metadata, key)?);
    let token = address("token_endpoint")?;
    let registration=body(agent.post(address("registration_endpoint")?).send_json(json!({
        "client_name":"Omarchy Stalwart Calendar","redirect_uris":["http://127.0.0.1/callback"],
        "token_endpoint_auth_method":"none","grant_types":["authorization_code","refresh_token",DEVICE],
        "response_types":["code"],"scope":SCOPE
    }))?)?;
    let client = field(&registration, "client_id")?;
    let auth = form(
        agent,
        &address("device_authorization_endpoint")?,
        &[("client_id", client), ("scope", SCOPE)],
    )?;
    let url = endpoint(origin, field(&auth, "verification_uri")?)?;
    let code = field(&auth, "user_code")?;
    ensure!(
        code.len() <= 32 && code.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
        "Invalid device code"
    );
    let device = field(&auth, "device_code")?;
    println!(
        "Open {url} and verify code {code} for Omarchy Stalwart Calendar.\nApprove only calendar access."
    );
    let complete = endpoint(
        origin,
        auth["verification_uri_complete"].as_str().unwrap_or(&url),
    )?;
    let _ = Command::new("xdg-open")
        .arg(complete)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let until =
        Instant::now() + Duration::from_secs(auth["expires_in"].as_u64().unwrap_or(300).min(900));
    let mut delay = auth["interval"].as_u64().unwrap_or(5).clamp(5, 60);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_secs(delay));
        let answer = form(
            agent,
            &token,
            &[
                ("client_id", client),
                ("device_code", device),
                ("grant_type", DEVICE),
            ],
        )?;
        match answer["error"].as_str() {
            Some("authorization_pending") => continue,
            Some("slow_down") => delay += 5,
            Some(_) => bail!("Device authorization denied or expired"),
            None => return grant(&answer, client.into(), token),
        }
    }
    bail!("Sign-in expired")
}

fn keyring(action: &str, p: &Profile) -> Command {
    let mut cmd = Command::new("secret-tool");
    cmd.arg(action);
    if action == "store" {
        cmd.arg("--label=Omarchy Stalwart Calendar");
    }
    cmd.args(["application", APP, "origin", &p.server, "profile", &p.key]);
    cmd
}

fn store(p: &Profile, c: &Credential) -> Result<()> {
    let mut child = keyring("store", p).stdin(Stdio::piped()).spawn()?;
    child
        .stdin
        .take()
        .context("No keyring input")?
        .write_all(&serde_json::to_vec(c)?)?;
    ensure!(
        child.wait()?.success(),
        "Unlock Secret Service to save the sign-in"
    );
    Ok(())
}
pub fn clear(p: &Profile) -> Result<()> {
    ensure!(
        keyring("clear", p).status()?.success(),
        "Could not remove the keyring entry"
    );
    Ok(())
}

fn header(c: &Credential) -> String {
    match c {
        Credential::App { user, password } => {
            format!("Basic {}", STANDARD.encode(format!("{user}:{password}")))
        }
        Credential::OAuth { token, .. } => format!("Bearer {token}"),
    }
}

pub fn login(p: &Profile, method: &str) -> Result<()> {
    let agent = agent();
    let c = match method {
        "oauth" => device(&agent, &p.server)?,
        "app" => {
            print!("Account name or email on {}: ", p.server);
            io::stdout().flush()?;
            let mut name = String::new();
            io::stdin().read_line(&mut name)?;
            let user = name.trim().to_owned();
            ensure!(
                !user.is_empty() && !user.contains(':'),
                "Invalid account name"
            );
            let password = rpassword::prompt_password("Stalwart app password (hidden): ")?;
            ensure!(
                password.starts_with("app_"),
                "Use a separate Stalwart app password"
            );
            Credential::App { user, password }
        }
        _ => bail!("Choose oauth or app"),
    };
    crate::jmap::Client::connect(agent, &p.server, header(&c))?;
    store(p, &c)
}

pub fn connect(p: &Profile) -> Result<crate::jmap::Client> {
    let output = keyring("lookup", p).output()?;
    ensure!(
        output.status.success(),
        "Unlock the keyring or sign in again"
    );
    let mut c: Credential = serde_json::from_slice(&output.stdout)?;
    let agent = agent();
    if let Credential::OAuth {
        expires,
        client,
        refresh,
        endpoint: address,
        ..
    } = &c
        && *expires <= Utc::now().timestamp() + 60
    {
        let url = endpoint(&p.server, address)?;
        let answer = form(
            &agent,
            &url,
            &[
                ("grant_type", "refresh_token"),
                ("client_id", client),
                ("refresh_token", refresh),
            ],
        )?;
        c = grant(&answer, client.clone(), url)?;
        store(p, &c)?;
    }
    crate::jmap::Client::connect(agent, &p.server, header(&c))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_bearer_on_its_origin() {
        for url in [
            "https://mail.test.evil/",
            "http://mail.test/",
            "https://user@mail.test/",
            "https://mail.test:8000/",
        ] {
            assert!(endpoint("https://mail.test", url).is_err());
        }
        assert!(endpoint("https://mail.test", "https://mail.test/jmap/").is_ok());
    }
    #[test]
    fn rejects_broader_scope() {
        let v =
            json!({"scope":format!("{SCOPE} mail"),"access_token":"test","refresh_token":"test"});
        assert!(grant(&v, String::new(), String::new()).is_err());
    }
}
