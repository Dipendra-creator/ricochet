//! Sending a request.

use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};

use crate::env::{resolve, Vars};
use crate::model::{Request, Response};

/// Largest response body Ricochet reads into memory.
pub const MAX_BODY: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct SendOptions {
    pub timeout: Duration,
    pub follow_redirects: bool,
}

impl Default for SendOptions {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(60),
            follow_redirects: true,
        }
    }
}

/// Fill in variables and send. Fails if a variable has no value, so a request
/// never goes out with a literal `{{token}}` in it.
pub fn send(req: &Request, vars: &Vars, opts: &SendOptions) -> Result<Response> {
    let (resolved, missing) = resolve(req, vars);
    if !missing.is_empty() {
        bail!(
            "No value for {}",
            missing
                .iter()
                .map(|m| format!("{{{{{m}}}}}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    send_resolved(&resolved, opts)
}

/// Send a request whose variables are already filled in.
pub fn send_resolved(req: &Request, opts: &SendOptions) -> Result<Response> {
    let mut url = req.url.trim().to_string();
    if url.is_empty() {
        bail!("Enter a URL first");
    }
    if !url.contains("://") {
        url = format!("http://{url}");
    }
    url::Url::parse(&url).with_context(|| format!("That URL doesn't look right: {url}"))?;

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(opts.timeout))
        .max_redirects(if opts.follow_redirects { 10 } else { 0 })
        .allow_non_standard_methods(true)
        .user_agent("ricochet/0.1")
        .build()
        .into();

    let method = req.method.trim().to_uppercase();
    let body = req.body.as_bytes();
    let started = Instant::now();

    macro_rules! with_headers {
        ($b:expr) => {{
            let mut b = $b;
            for h in req.headers.iter().filter(|h| h.enabled) {
                b = b.header(h.key.as_str(), h.value.as_str());
            }
            b
        }};
    }

    let result = match method.as_str() {
        "GET" | "DELETE" | "HEAD" | "OPTIONS" | "TRACE" => {
            let b = match method.as_str() {
                "GET" => agent.get(&url),
                "DELETE" => agent.delete(&url),
                "HEAD" => agent.head(&url),
                "OPTIONS" => agent.options(&url),
                _ => agent.trace(&url),
            };
            let b = with_headers!(b);
            if body.is_empty() {
                b.call()
            } else {
                b.force_send_body().send(body)
            }
        }
        "POST" | "PUT" | "PATCH" => {
            let b = match method.as_str() {
                "POST" => agent.post(&url),
                "PUT" => agent.put(&url),
                _ => agent.patch(&url),
            };
            let b = with_headers!(b);
            if body.is_empty() {
                b.send_empty()
            } else {
                b.send(body)
            }
        }
        other => {
            let mut builder = ureq::http::Request::builder().method(other).uri(&url);
            for h in req.headers.iter().filter(|h| h.enabled) {
                builder = builder.header(h.key.as_str(), h.value.as_str());
            }
            let r = builder
                .body(body.to_vec())
                .context("Couldn't build the request")?;
            agent.run(r)
        }
    };

    let mut resp = result.map_err(|e| anyhow::anyhow!(friendly_error(&e)))?;
    let status = resp.status();
    let headers: Vec<(String, String)> = resp
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.to_string(),
                String::from_utf8_lossy(v.as_bytes()).to_string(),
            )
        })
        .collect();
    let bytes = if method == "HEAD" {
        Vec::new()
    } else {
        resp.body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_vec()
            .context("Couldn't read the response")?
    };
    let elapsed_ms = started.elapsed().as_millis();

    Ok(Response {
        status: status.as_u16(),
        status_text: status.canonical_reason().unwrap_or("").to_string(),
        elapsed_ms,
        size_bytes: bytes.len(),
        headers,
        body: String::from_utf8_lossy(&bytes).to_string(),
        final_url: url,
    })
}

fn friendly_error(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "The request timed out".into(),
        ureq::Error::HostNotFound => "Couldn't find that host".into(),
        ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::ConnectionRefused => {
            "Connection refused: is the server running?".into()
        }
        other => other.to_string(),
    }
}
