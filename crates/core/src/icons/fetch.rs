//! Downloads for icon discovery (plan §4.2: reqwest with rustls, 15-second
//! timeout). Every download has a size cap; only http and https are fetched.

use std::io::Read;
use std::time::Duration;

/// The page itself.
pub const PAGE_LIMIT: usize = 2 * 1024 * 1024;
/// A web app manifest.
pub const MANIFEST_LIMIT: usize = 512 * 1024;
/// One icon picture.
pub const IMAGE_LIMIT: usize = 5 * 1024 * 1024;
/// Plan §4.2.
pub const TIMEOUT: Duration = Duration::from_secs(15);

/// A finished download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    /// The address after redirects (relative links resolve against it).
    pub final_url: String,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

/// Downloads one address, refusing bodies over `max_bytes`. The tests use a
/// fake that serves fixtures; the daemon uses `HttpFetcher`.
pub trait Fetcher {
    fn get(&self, url: &str, max_bytes: usize) -> Result<Fetched, String>;
}

/// The real network client.
pub struct HttpFetcher {
    client: reqwest::blocking::Client,
}

impl HttpFetcher {
    pub fn new() -> Result<HttpFetcher, String> {
        // reqwest is built without a crypto provider (no aws-lc build step);
        // install ring once. A second install fails harmlessly. rustls marks
        // ring's provider deprecated only for lacking post-quantum key exchange,
        // which icon downloads do not need.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::blocking::Client::builder()
            .timeout(TIMEOUT)
            .connect_timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::limited(5))
            .user_agent(concat!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) TV-Launcher/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| format!("the network client could not start ({e})"))?;
        Ok(HttpFetcher { client })
    }
}

impl Fetcher for HttpFetcher {
    fn get(&self, url: &str, max_bytes: usize) -> Result<Fetched, String> {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(format!("{url} is not a web address"));
        }
        let response = self.client.get(url).send().map_err(|e| format!("{url} could not be reached ({e})"))?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!("{url} answered {status}"));
        }
        if response.content_length().is_some_and(|n| n > max_bytes as u64) {
            return Err(format!("{url} is too large"));
        }
        let final_url = response.url().to_string();
        let content_type =
            response.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).map(str::to_owned);
        let body = read_capped(response, max_bytes).map_err(|e| format!("{url}: {e}"))?;
        Ok(Fetched { final_url, content_type, body })
    }
}

/// Reads at most `max_bytes`; a longer body is an error, not a cut-off picture.
pub fn read_capped(reader: impl Read, max_bytes: usize) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    reader.take(max_bytes as u64 + 1).read_to_end(&mut body).map_err(|e| format!("the download stopped ({e})"))?;
    if body.len() > max_bytes {
        return Err("the download is too large".into());
    }
    Ok(body)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::*;

    /// Serves fixtures by address and records every request, in order.
    #[derive(Default)]
    pub(crate) struct FakeFetcher {
        pub pages: HashMap<String, Vec<u8>>,
        pub redirects: HashMap<String, String>,
        pub asked: RefCell<Vec<String>>,
    }

    impl FakeFetcher {
        pub(crate) fn serve(mut self, url: &str, body: impl Into<Vec<u8>>) -> FakeFetcher {
            self.pages.insert(url.into(), body.into());
            self
        }
        pub(crate) fn redirect(mut self, from: &str, to: &str) -> FakeFetcher {
            self.redirects.insert(from.into(), to.into());
            self
        }
    }

    impl Fetcher for FakeFetcher {
        fn get(&self, url: &str, max_bytes: usize) -> Result<Fetched, String> {
            self.asked.borrow_mut().push(url.to_owned());
            let target = self.redirects.get(url).cloned().unwrap_or_else(|| url.to_owned());
            let body = self.pages.get(&target).ok_or_else(|| format!("{url} answered 404"))?;
            let body = read_capped(body.as_slice(), max_bytes)?;
            Ok(Fetched { final_url: target, content_type: None, body })
        }
    }

    #[test]
    fn size_cap_is_exact() {
        assert_eq!(read_capped(&b"12345"[..], 5).unwrap().len(), 5);
        assert!(read_capped(&b"123456"[..], 5).is_err());
    }

    #[test]
    fn real_client_refuses_other_schemes_without_network() {
        let fetcher = HttpFetcher::new().unwrap();
        assert!(fetcher.get("file:///c:/windows/win.ini", 10).is_err());
        assert!(fetcher.get("javascript:alert(1)", 10).is_err());
    }
}
