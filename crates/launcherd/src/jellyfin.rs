//! Jellyfin servers for the setup wizard's sign-in step: discovery on the
//! home network (Jellyfin's UDP 7359 broadcast) and checking a typed address
//! (`/System/Info/Public`). The network sits behind [`Network`], so the tests
//! use a fake.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use launcher_core::protocol::{JellyfinCheck, JellyfinServer};
use serde::Deserialize;

/// Jellyfin's discovery port and question.
pub const DISCOVERY_PORT: u16 = 7359;
pub const DISCOVERY_MESSAGE: &[u8] = b"who is JellyfinServer?";
/// How long answers are collected.
pub const DISCOVERY_WAIT: Duration = Duration::from_secs(2);
/// The address check gives up after this many seconds.
pub const CHECK_TIMEOUT_SECS: u64 = 5;

pub trait Network: Send + Sync {
    /// Broadcasts `message` to `port` and returns every answer that arrives within `wait`.
    fn broadcast(&self, message: &[u8], port: u16, wait: Duration) -> Result<Vec<Vec<u8>>, String>;
    /// One HTTP GET with a timeout in seconds.
    fn get(&self, url: &str, seconds: u64) -> Result<String, String>;
}

/// No network (the run loop's default, so tests never reach out).
pub struct NoNetwork;

impl Network for NoNetwork {
    fn broadcast(&self, _: &[u8], _: u16, _: Duration) -> Result<Vec<Vec<u8>>, String> {
        Err("no network in this build".into())
    }
    fn get(&self, _: &str, _: u64) -> Result<String, String> {
        Err("no network in this build".into())
    }
}

/// The real network: a UDP socket and `weather::http_get_within`.
pub struct RealNetwork;

impl Network for RealNetwork {
    fn broadcast(&self, message: &[u8], port: u16, wait: Duration) -> Result<Vec<Vec<u8>>, String> {
        let socket = std::net::UdpSocket::bind(("0.0.0.0", 0)).map_err(|e| e.to_string())?;
        socket.set_broadcast(true).map_err(|e| e.to_string())?;
        socket.send_to(message, ("255.255.255.255", port)).map_err(|e| e.to_string())?;
        let deadline = Instant::now() + wait;
        let mut answers = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            socket.set_read_timeout(Some(left)).map_err(|e| e.to_string())?;
            match socket.recv_from(&mut buf) {
                Ok((n, _)) => answers.push(buf[..n].to_vec()),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => break,
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(answers)
    }

    fn get(&self, url: &str, seconds: u64) -> Result<String, String> {
        launcher_core::weather::http_get_within(url, seconds)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Answer {
    address: String,
    id: String,
    name: String,
}

/// The servers that answered, each once (by `Id`), in the order they answered.
pub fn discover(net: &dyn Network) -> Result<Vec<JellyfinServer>, String> {
    let answers = net
        .broadcast(DISCOVERY_MESSAGE, DISCOVERY_PORT, DISCOVERY_WAIT)
        .map_err(|e| format!("Tenfoot could not look for Jellyfin servers ({e})."))?;
    let mut seen = BTreeSet::new();
    Ok(answers
        .iter()
        .filter_map(|bytes| serde_json::from_slice::<Answer>(bytes).ok())
        .filter(|a| seen.insert(a.id.clone()))
        .map(|a| JellyfinServer { name: a.name, address: a.address.trim_end_matches('/').to_string() })
        .collect())
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PublicInfo {
    server_name: String,
}

/// Checks a typed address. Missing `http://` is added; plain words on failure.
pub fn check(net: &dyn Network, address: &str) -> JellyfinCheck {
    let mut address = address.trim().trim_end_matches('/').to_string();
    if address.is_empty() || address.contains(char::is_whitespace) {
        return JellyfinCheck::failed("Type the server's address, for example http://192.168.1.20:8096.");
    }
    if !address.starts_with("http://") && !address.starts_with("https://") {
        address = format!("http://{address}");
    }
    let body = match net.get(&format!("{address}/System/Info/Public"), CHECK_TIMEOUT_SECS) {
        Ok(body) => body,
        Err(_) => {
            return JellyfinCheck::failed(format!(
                "No Jellyfin server answered at {address}. Check the address and that the server is switched on."
            ));
        }
    };
    match serde_json::from_str::<PublicInfo>(&body) {
        Ok(info) => JellyfinCheck::found(JellyfinServer { name: info.server_name, address }),
        Err(_) => JellyfinCheck::failed(format!("{address} answered, but it is not a Jellyfin server.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake {
        answers: Vec<&'static str>,
        page: Option<&'static str>,
        asked: Mutex<Vec<String>>,
    }

    impl Network for Fake {
        fn broadcast(&self, message: &[u8], port: u16, _: Duration) -> Result<Vec<Vec<u8>>, String> {
            self.asked.lock().unwrap().push(format!("{} {port}", String::from_utf8_lossy(message)));
            Ok(self.answers.iter().map(|a| a.as_bytes().to_vec()).collect())
        }
        fn get(&self, url: &str, seconds: u64) -> Result<String, String> {
            self.asked.lock().unwrap().push(format!("{url} {seconds}"));
            self.page.map(str::to_string).ok_or_else(|| "refused".to_string())
        }
    }

    #[test]
    fn discovery_dedupes_by_id_and_skips_junk() {
        let net = Fake {
            answers: vec![
                r#"{"Address":"http://192.168.1.20:8096/","Id":"a1","Name":"Den","EndpointAddress":null}"#,
                r#"{"Address":"http://192.168.1.20:8096","Id":"a1","Name":"Den"}"#,
                "not json",
                r#"{"Address":"http://10.0.0.5:8096","Id":"b2","Name":"Attic"}"#,
            ],
            ..Fake::default()
        };
        let found = discover(&net).unwrap();
        assert_eq!(
            found,
            [
                JellyfinServer { name: "Den".into(), address: "http://192.168.1.20:8096".into() },
                JellyfinServer { name: "Attic".into(), address: "http://10.0.0.5:8096".into() },
            ]
        );
        assert_eq!(net.asked.lock().unwrap()[0], "who is JellyfinServer? 7359");
    }

    #[test]
    fn checking_an_address() {
        let net = Fake { page: Some(r#"{"ServerName":"Den","Version":"10.10.0","Id":"a1"}"#), ..Fake::default() };
        assert_eq!(
            check(&net, " 192.168.1.20:8096/ "),
            JellyfinCheck::found(JellyfinServer { name: "Den".into(), address: "http://192.168.1.20:8096".into() })
        );
        assert_eq!(net.asked.lock().unwrap()[0], "http://192.168.1.20:8096/System/Info/Public 5");
        let other = Fake { page: Some("<html>router</html>"), ..Fake::default() };
        assert!(
            matches!(check(&other, "http://h"), JellyfinCheck::Failed { message, .. } if message.contains("not a Jellyfin"))
        );
        let down = Fake::default();
        assert!(
            matches!(check(&down, "http://h"), JellyfinCheck::Failed { message, .. } if message.contains("No Jellyfin server"))
        );
        assert!(matches!(check(&down, ""), JellyfinCheck::Failed { .. }));
    }
}
