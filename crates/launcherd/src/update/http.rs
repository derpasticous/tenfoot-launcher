//! The updater's GET (`Fetch`) over HTTPS with ureq: the Windows certificate
//! store (native TLS), HTTPS only (a redirect to plain HTTP is refused), a
//! byte limit on every body, and timeouts so a stalled download ends.

use std::io::{Read, Write};
use std::time::Duration;

use super::{Fetch, FetchError};

pub struct UreqFetch {
    agent: ureq::Agent,
}

impl UreqFetch {
    pub fn new() -> UreqFetch {
        UreqFetch::with_https_only(true)
    }

    /// `https_only: false` only for tests against a local server.
    pub fn with_https_only(https_only: bool) -> UreqFetch {
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .https_only(https_only)
            .max_redirects(5)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(Duration::from_secs(60)))
            .tls_config(
                TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build(),
            )
            .user_agent("tenfoot-launcher-updater")
            .build()
            .into();
        UreqFetch { agent }
    }
}

impl Default for UreqFetch {
    fn default() -> UreqFetch {
        UreqFetch::new()
    }
}

fn classify(e: ureq::Error) -> FetchError {
    match e {
        ureq::Error::StatusCode(404 | 410) => FetchError::NotFound,
        ureq::Error::BodyExceedsLimit(_) => FetchError::TooLarge,
        ureq::Error::StatusCode(code) => FetchError::Offline(format!("the server answered {code}")),
        other => FetchError::Offline(other.to_string()),
    }
}

impl Fetch for UreqFetch {
    fn get(
        &self,
        url: &str,
        limit: u64,
        sink: &mut dyn Write,
        progress: &mut dyn FnMut(u64),
    ) -> Result<u64, FetchError> {
        let response = self.agent.get(url).call().map_err(classify)?;
        let mut body = response.into_body().into_with_config().limit(limit.saturating_add(1)).reader();
        let mut buffer = vec![0u8; 64 * 1024];
        let mut got: u64 = 0;
        loop {
            let n = match body.read(&mut buffer) {
                Ok(n) => n,
                Err(e) => {
                    // ureq reports its own errors (the limit among them) inside io errors.
                    return Err(match e.into_inner().and_then(|i| i.downcast::<ureq::Error>().ok()) {
                        Some(inner) if matches!(*inner, ureq::Error::BodyExceedsLimit(_)) => FetchError::TooLarge,
                        Some(inner) => FetchError::Broken(inner.to_string()),
                        None => FetchError::Broken("the connection broke off".into()),
                    });
                }
            };
            if n == 0 {
                return Ok(got);
            }
            got += n as u64;
            if got > limit {
                return Err(FetchError::TooLarge);
            }
            sink.write_all(&buffer[..n]).map_err(|e| FetchError::Write(e.to_string()))?;
            progress(got);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A one-shot HTTP server on 127.0.0.1 that answers with `head` and
    /// `body`, then closes (no network beyond this PC).
    fn serve(head: String, body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 4096];
                let _ = stream.read(&mut request);
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        format!("http://127.0.0.1:{port}/file")
    }

    fn get(url: &str, limit: u64) -> Result<Vec<u8>, FetchError> {
        let mut out = Vec::new();
        UreqFetch::with_https_only(false).get(url, limit, &mut out, &mut |_| {}).map(|_| out)
    }

    #[test]
    fn a_whole_body_arrives() {
        let url = serve("HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\n".into(), b"hello".to_vec());
        assert_eq!(get(&url, 10).unwrap(), b"hello");
    }

    #[test]
    fn a_body_that_breaks_off_is_an_error_not_a_short_file() {
        // Says 1000 bytes, sends 10 and closes the connection.
        let url = serve("HTTP/1.1 200 OK\r\nContent-Length: 1000\r\nConnection: close\r\n\r\n".into(), vec![7; 10]);
        let result = get(&url, 2000);
        assert!(matches!(result, Err(FetchError::Broken(_))), "{result:?}");
    }

    #[test]
    fn more_than_the_limit_is_refused() {
        let url = serve("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".into(), vec![1; 5000]);
        assert_eq!(get(&url, 100), Err(FetchError::TooLarge));
    }

    #[test]
    fn missing_files_and_no_server_are_told_apart() {
        let url = serve("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(), vec![]);
        assert_eq!(get(&url, 100), Err(FetchError::NotFound));
        // Nothing listens on this port any more.
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(matches!(get(&format!("http://127.0.0.1:{port}/x"), 100), Err(FetchError::Offline(_))));
    }

    #[test]
    fn plain_http_is_refused_by_the_real_fetcher() {
        let mut out = Vec::new();
        let result = UreqFetch::new().get("http://127.0.0.1:9/x", 10, &mut out, &mut |_| {});
        assert!(matches!(result, Err(FetchError::Offline(_))), "{result:?}");
    }
}
