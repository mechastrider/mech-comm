mod names;
pub use names::VoiceNameMatcher;

use mech_comm_application::dialogue::*;
use serde::Deserialize;
use std::{error::Error, fs, io::Read, net::SocketAddr, path::PathBuf, time::Duration};

pub struct LocalConnection(pub PathBuf);

fn endpoint(server: &str) -> Result<String, Failure> {
    let raw = server
        .strip_prefix("http://")
        .ok_or("endpoint")?
        .trim_end_matches('/');
    let numeric = raw
        .strip_prefix("localhost:")
        .map(|port| format!("127.0.0.1:{port}"));
    let addr: SocketAddr = numeric
        .as_deref()
        .unwrap_or(raw)
        .parse()
        .map_err(|_| "endpoint")?;
    if !addr.ip().is_loopback() || addr.port() == 0 {
        return Err("endpoint".into());
    }
    Ok(format!("http://{addr}"))
}
fn vault(server: &str) -> Result<keyring::Entry, Failure> {
    keyring::Entry::new("mech-comm.comm-relay", server).map_err(|_| "credentials".into())
}
impl Connection for LocalConnection {
    fn load(&self) -> Settings {
        fs::read(&self.0)
            .ok()
            .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
            .filter(|s| endpoint(&s.server).is_ok() && s.keyword.chars().any(char::is_alphanumeric))
            .unwrap_or_default()
    }
    fn save(&self, s: &Settings, token: &str) -> Result<(), Failure> {
        let server = endpoint(&s.server)?;
        if !token.is_empty() {
            if !token
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            {
                return Err("invalid_token".into());
            }
            vault(&server)?
                .set_password(token)
                .map_err(|_| "credentials")?;
        }
        let tmp = self.0.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(s).map_err(|_| "storage")?)
            .and_then(|_| fs::rename(tmp, &self.0))
            .map_err(|_| "storage".into())
    }
    fn connect(&self, s: &Settings) -> Result<Box<dyn CommRelayClient>, Failure> {
        let server = endpoint(&s.server)?;
        let token = vault(&server)?.get_password().map_err(|e| {
            if matches!(e, keyring::Error::NoEntry) {
                "missing_token"
            } else {
                "credentials"
            }
        })?;
        Ok(Box::new(HttpClient::new(
            server,
            token,
            Duration::from_millis(900),
        )))
    }
}

struct HttpClient {
    server: String,
    token: String,
    agent: ureq::Agent,
}
#[derive(Deserialize)]
struct Accepted {
    status: String,
    job_id: String,
    character_id: String,
}
#[derive(Deserialize)]
struct Rejection {
    code: String,
    retry_after_ms: Option<u64>,
}

fn transport(e: &(dyn Error + 'static)) -> Failure {
    if e.downcast_ref::<std::io::Error>().is_some_and(|e| {
        matches!(
            e.kind(),
            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
        )
    }) {
        return "timeout".into();
    }
    e.source()
        .map(transport)
        .unwrap_or_else(|| "offline".into())
}
impl HttpClient {
    fn new(server: String, token: String, timeout: Duration) -> Self {
        Self {
            server,
            token,
            agent: ureq::AgentBuilder::new()
                .try_proxy_from_env(false)
                .redirects(0)
                .timeout(timeout)
                .build(),
        }
    }
    fn request<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        address: Option<&Address>,
    ) -> Result<T, Failure> {
        let url = format!("{}/api/external/{path}", self.server);
        let req = self
            .agent
            .request(if address.is_some() { "POST" } else { "GET" }, &url)
            .set("Authorization", &format!("Bearer {}", self.token));
        let result = match address {
            Some(a) => req
                .set("Content-Type", "application/json")
                .send_bytes(&serde_json::to_vec(a).map_err(|_| "invalid_text")?),
            None => req.call(),
        };
        let response = match result {
            Ok(r) | Err(ureq::Error::Status(_, r)) => r,
            Err(e) => return Err(transport(&e)),
        };
        let status = response.status();
        let success = status == if address.is_some() { 202 } else { 200 };
        let mut bytes = Vec::new();
        if let Err(e) = response
            .into_reader()
            .take(1024 * 1024)
            .read_to_end(&mut bytes)
        {
            return Err(if success {
                transport(&e)
            } else {
                "unavailable".into()
            });
        }
        if !success {
            let rejection =
                serde_json::from_slice::<Rejection>(&bytes).map_err(|_| "incompatible")?;
            let code = [
                "invalid_text",
                "invalid_token",
                "integration_disabled",
                "character_unavailable",
                "request_conflict",
                "paused",
                "cooldown",
                "hourly_limit",
                "queue_full",
                "provider_unavailable",
                "unavailable",
                "local_only",
            ]
            .into_iter()
            .find(|c| *c == rejection.code)
            .unwrap_or("unavailable");
            return Err(Failure {
                code,
                retry_after_ms: rejection.retry_after_ms,
            });
        }
        serde_json::from_slice(&bytes).map_err(|_| "incompatible".into())
    }
}
impl CommRelayClient for HttpClient {
    fn status(&self) -> Result<Status, Failure> {
        self.request("status", None)
    }
    fn characters(&self) -> Result<Catalogue, Failure> {
        self.request("characters", None)
    }
    fn address(&self, a: &Address) -> Result<(), Failure> {
        let ack: Accepted = self.request("address", Some(a))?;
        if ack.status != "accepted" || ack.character_id != a.character_id || ack.job_id.is_empty() {
            return Err("incompatible".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
