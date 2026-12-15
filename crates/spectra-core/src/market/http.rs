//! The injected HTTP client. Providers never open sockets themselves: they
//! build an [`HttpRequest`] and hand it to an [`HttpClient`], so tests can
//! replay recorded responses ([`super::fake::RecordedHttp`]) and the app
//! uses [`UreqClient`].

use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig};

use super::ProviderError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

impl HttpRequest {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: Method::Get,
            url: url.into(),
            headers: Vec::new(),
            body: None,
        }
    }

    pub fn post_json(url: impl Into<String>, body: Vec<u8>) -> Self {
        Self {
            method: Method::Post,
            url: url.into(),
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: Some(body),
        }
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Maps the non-success statuses every provider treats alike. `Ok` for 2xx.
    pub fn check(self) -> Result<Self, ProviderError> {
        match self.status {
            200..=299 => Ok(self),
            429 => Err(ProviderError::RateLimited {
                retry_after: self
                    .header("Retry-After")
                    .and_then(|v| v.trim().parse().ok())
                    .map(Duration::from_secs),
            }),
            401 | 403 => Err(ProviderError::Auth),
            404 => Err(ProviderError::NotFound),
            status => Err(ProviderError::Unavailable(format!("HTTP {status}"))),
        }
    }
}

/// A transport-level failure: no HTTP response at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError(pub String);

pub trait HttpClient: Send + Sync {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError>;
}

/// Sends a request, turning transport failures into [`ProviderError::Unavailable`].
pub(crate) fn send(
    client: &dyn HttpClient,
    request: HttpRequest,
) -> Result<HttpResponse, ProviderError> {
    client
        .send(request)
        .map_err(|e| ProviderError::Unavailable(e.0))
}

/// The real client: blocking `ureq` with rustls, no cookies, short timeouts.
/// It trusts the certificates the operating system trusts, not a bundled
/// list: company networks that inspect HTTPS re-sign it with their own root,
/// which is installed only there.
pub struct UreqClient {
    agent: ureq::Agent,
}

impl Default for UreqClient {
    fn default() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .tls_config(
                TlsConfig::builder()
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .build();
        Self {
            agent: config.into(),
        }
    }
}

impl HttpClient for UreqClient {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        let transport = |e: ureq::Error| TransportError(e.to_string());
        let mut response = match request.method {
            Method::Get => {
                let mut builder = self.agent.get(&request.url);
                for (name, value) in &request.headers {
                    builder = builder.header(name, value);
                }
                builder.call().map_err(transport)?
            }
            Method::Post => {
                let mut builder = self.agent.post(&request.url);
                for (name, value) in &request.headers {
                    builder = builder.header(name, value);
                }
                builder
                    .send(request.body.as_deref().unwrap_or_default())
                    .map_err(transport)?
            }
        };
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(n, v)| Some((n.to_string(), v.to_str().ok()?.to_string())))
            .collect();
        let body = response
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_vec()
            .map_err(transport)?;
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}
