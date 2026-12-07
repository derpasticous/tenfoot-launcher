//! A fake network for tests: a scripted connection and Wi-Fi networks in
//! reach. It records every call (passwords included, so a test can check
//! what was sent) and changes its own status the way Windows would: joining
//! makes it the Wi-Fi connection, forgetting drops the profile.
//!
//! The network agent's file (slint-rebuild, owner's request).

use std::sync::Mutex;

use launcher_core::protocol::{ConnectionKind, NetworkStatus, WifiNetwork};

use crate::platform::{NetworkControl, WifiError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetCall {
    Status,
    Scan,
    Networks,
    Connect { ssid: String, password: Option<String> },
    Forget { ssid: String },
    Disconnect,
}

/// The fake's state; tests reach it through [`FakeNetwork::with`].
#[derive(Clone, Debug, Default)]
pub struct FakeNet {
    pub status: NetworkStatus,
    /// The networks in reach.
    pub networks: Vec<WifiNetwork>,
    /// The passwords that join each secured network: (ssid, password).
    pub passwords: Vec<(String, String)>,
    /// The next `connect` answers this instead.
    pub refuse_next: Option<WifiError>,
    pub calls: Vec<NetCall>,
}

#[derive(Default)]
pub struct FakeNetwork(Mutex<FakeNet>);

impl FakeNetwork {
    pub fn new(state: FakeNet) -> FakeNetwork {
        FakeNetwork(Mutex::new(state))
    }

    /// A wired PC with a Wi-Fi adapter and three networks in reach (made-up names).
    pub fn sample() -> FakeNetwork {
        let net = |ssid: &str, signal, secure, known| WifiNetwork {
            ssid: ssid.into(),
            signal,
            secure,
            known,
            connected: false,
        };
        FakeNetwork::new(FakeNet {
            status: NetworkStatus {
                kind: ConnectionKind::Wired,
                internet: true,
                wifi_adapter: true,
                ..Default::default()
            },
            networks: vec![
                net("Cafe-Guest", 30, false, false),
                net("Home-5G", 82, true, true),
                net("Upstairs", 55, true, false),
            ],
            passwords: vec![("Home-5G".into(), "saved".into()), ("Upstairs".into(), "correct horse".into())],
            ..FakeNet::default()
        })
    }

    pub fn with<T>(&self, f: impl FnOnce(&mut FakeNet) -> T) -> T {
        let mut guard = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut guard)
    }

    pub fn calls(&self) -> Vec<NetCall> {
        self.with(|n| n.calls.clone())
    }

    fn adapter(n: &FakeNet) -> Result<(), WifiError> {
        if n.status.wifi_adapter { Ok(()) } else { Err(WifiError::NoAdapter) }
    }
}

impl NetworkControl for FakeNetwork {
    fn status(&self) -> NetworkStatus {
        self.with(|n| {
            n.calls.push(NetCall::Status);
            n.status.clone()
        })
    }

    fn scan(&self) -> Result<Vec<WifiNetwork>, WifiError> {
        self.with(|n| {
            n.calls.push(NetCall::Scan);
            Self::adapter(n)?;
            Ok(n.networks.clone())
        })
    }

    fn networks(&self) -> Result<Vec<WifiNetwork>, WifiError> {
        self.with(|n| {
            n.calls.push(NetCall::Networks);
            Self::adapter(n)?;
            Ok(n.networks.clone())
        })
    }

    fn connect(&self, ssid: &str, password: Option<&str>) -> Result<(), WifiError> {
        self.with(|n| {
            n.calls.push(NetCall::Connect { ssid: ssid.into(), password: password.map(str::to_owned) });
            Self::adapter(n)?;
            if let Some(e) = n.refuse_next.take() {
                return Err(e);
            }
            let Some(network) = n.networks.iter().find(|w| w.ssid == ssid).cloned() else {
                return Err(WifiError::NotFound);
            };
            if network.secure && !network.known {
                let Some(given) = password else { return Err(WifiError::NeedsPassword) };
                if !n.passwords.iter().any(|(s, p)| s == ssid && p == given) {
                    return Err(WifiError::WrongPassword);
                }
            }
            for w in &mut n.networks {
                w.connected = w.ssid == ssid;
                if w.ssid == ssid {
                    w.known = true;
                }
            }
            // A cable stays the connection Windows uses.
            if n.status.kind != ConnectionKind::Wired {
                n.status = NetworkStatus {
                    kind: ConnectionKind::Wifi,
                    internet: true,
                    ssid: Some(ssid.into()),
                    signal: Some(network.signal),
                    wifi_adapter: true,
                };
            }
            Ok(())
        })
    }

    fn forget(&self, ssid: &str) -> Result<(), WifiError> {
        self.with(|n| {
            n.calls.push(NetCall::Forget { ssid: ssid.into() });
            Self::adapter(n)?;
            let Some(w) = n.networks.iter_mut().find(|w| w.ssid == ssid && w.known) else {
                return Err(WifiError::NotFound);
            };
            w.known = false;
            Ok(())
        })
    }

    fn disconnect(&self) -> Result<(), WifiError> {
        self.with(|n| {
            n.calls.push(NetCall::Disconnect);
            Self::adapter(n)?;
            n.networks.iter_mut().for_each(|w| w.connected = false);
            if n.status.kind == ConnectionKind::Wifi {
                n.status = NetworkStatus { wifi_adapter: true, ..NetworkStatus::default() };
            }
            n.status.ssid = None;
            n.status.signal = None;
            Ok(())
        })
    }
}
