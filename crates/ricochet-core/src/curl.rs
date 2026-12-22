//! Paste a curl command to make a request, or copy a request as curl.

use anyhow::{bail, Result};

use crate::model::{KeyValue, Request};

/// Build a request from a curl command line (as copied from browser dev tools or docs).
pub fn from_curl(cmd: &str) -> Result<Request> {
    // Join backslash-newline continuations (bash) and caret ones (Windows cmd).
    let joined = cmd
        .replace("\\\r\n", " ")
        .replace("\\\n", " ")
        .replace("^\n", " ");
    let words = shell_words::split(joined.trim())
        .map_err(|e| anyhow::anyhow!("Couldn't read that curl command: {e}"))?;
    let mut it = words.into_iter().peekable();
    match it.next() {
        Some(w) if w == "curl" || w.ends_with("/curl") || w == "curl.exe" => {}
        _ => bail!("That doesn't start with curl"),
    }

    let mut req = Request {
        name: "Imported request".into(),
        ..Default::default()
    };
    let mut method: Option<String> = None;
    let mut data: Vec<String> = Vec::new();
    let mut url: Option<String> = None;
    let mut get_with_data = false;

    while let Some(w) = it.next() {
        let take = |it: &mut std::iter::Peekable<std::vec::IntoIter<String>>| {
            it.next().unwrap_or_default()
        };
        match w.as_str() {
            "-X" | "--request" => method = Some(take(&mut it).to_uppercase()),
            "-H" | "--header" => {
                let h = take(&mut it);
                if let Some((k, v)) = h.split_once(':') {
                    req.headers.push(KeyValue::new(k.trim(), v.trim()));
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-ascii"
            | "--data-urlencode" => data.push(take(&mut it)),
            "--json" => {
                data.push(take(&mut it));
                if req.header("content-type").is_none() {
                    req.headers
                        .push(KeyValue::new("Content-Type", "application/json"));
                }
                if req.header("accept").is_none() {
                    req.headers
                        .push(KeyValue::new("Accept", "application/json"));
                }
            }
            "-u" | "--user" => {
                let creds = take(&mut it);
                req.headers.push(KeyValue::new(
                    "Authorization",
                    format!("Basic {}", base64(&creds)),
                ));
            }
            "-A" | "--user-agent" => req.headers.push(KeyValue::new("User-Agent", take(&mut it))),
            "-b" | "--cookie" => req.headers.push(KeyValue::new("Cookie", take(&mut it))),
            "-e" | "--referer" => req.headers.push(KeyValue::new("Referer", take(&mut it))),
            "--url" => url = Some(take(&mut it)),
            "-G" | "--get" => get_with_data = true,
            "-I" | "--head" => method = Some("HEAD".into()),
            // Flags that take a value we don't use.
            "-o" | "--output" | "-w" | "--write-out" | "-m" | "--max-time"
            | "--connect-timeout" | "--retry" | "-x" | "--proxy" | "--cacert" | "--cert"
            | "--key" | "-F" | "--form" => {
                take(&mut it);
            }
            s if s.starts_with('-') => {}
            s => {
                if url.is_none() {
                    url = Some(s.to_string());
                }
            }
        }
    }

    let Some(url) = url else {
        bail!("No URL in that curl command")
    };
    req.url = url;
    let body = data.join("&");
    if get_with_data && !body.is_empty() {
        req.url.push(if req.url.contains('?') { '&' } else { '?' });
        req.url.push_str(&body);
        req.method = method.unwrap_or_else(|| "GET".into());
    } else {
        req.method = method.unwrap_or_else(|| {
            if body.is_empty() {
                "GET".into()
            } else {
                "POST".into()
            }
        });
        req.body = body;
    }
    if let Some(path) = req
        .url
        .split("://")
        .nth(1)
        .and_then(|r| r.split_once('/'))
        .map(|(_, p)| p)
    {
        let last = path
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .trim_end_matches('/');
        let last = last.rsplit('/').next().unwrap_or("");
        if !last.is_empty() {
            req.name = format!("{} {}", req.method, last);
        }
    }
    Ok(req)
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// A curl command for a request. Pass a resolved request to get real values.
pub fn to_curl(req: &Request) -> String {
    let mut parts = vec!["curl".to_string()];
    if req.method != "GET" {
        parts.push(format!("-X {}", req.method));
    }
    parts.push(quote(&req.url));
    for h in req.headers.iter().filter(|h| h.enabled) {
        parts.push(format!("-H {}", quote(&format!("{}: {}", h.key, h.value))));
    }
    if !req.body.is_empty() {
        parts.push(format!("--data-raw {}", quote(&req.body)));
    }
    parts.join(" \\\n  ")
}

pub(crate) fn base64_pub(input: &str) -> String {
    base64(input)
}

fn base64(input: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let b = input.as_bytes();
    let mut out = String::new();
    for chunk in b.chunks(3) {
        let n = (chunk[0] as u32) << 16
            | (*chunk.get(1).unwrap_or(&0) as u32) << 8
            | *chunk.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_devtools_curl() {
        let cmd = "curl 'https://api.example.com/v1/users?page=2' \\\n  -H 'accept: application/json' \\\n  -H 'authorization: Bearer abc' \\\n  --data-raw '{\"name\":\"Asha\"}' \\\n  --compressed";
        let r = from_curl(cmd).unwrap();
        assert_eq!(r.method, "POST");
        assert_eq!(r.url, "https://api.example.com/v1/users?page=2");
        assert_eq!(r.header("Authorization"), Some("Bearer abc"));
        assert_eq!(r.body, "{\"name\":\"Asha\"}");
        assert_eq!(r.name, "POST users");
    }

    #[test]
    fn basic_auth_and_explicit_method() {
        let r = from_curl("curl -X delete -u user:pass https://x.dev/items/7").unwrap();
        assert_eq!(r.method, "DELETE");
        assert_eq!(r.header("authorization"), Some("Basic dXNlcjpwYXNz"));
    }

    #[test]
    fn round_trips_through_curl() {
        let r = Request::new("x", "PUT", "https://x.dev/a")
            .with_header("A", "it's")
            .with_body("{}");
        let back = from_curl(&to_curl(&r)).unwrap();
        assert_eq!(back.method, "PUT");
        assert_eq!(back.header("a"), Some("it's"));
        assert_eq!(back.body, "{}");
    }

    #[test]
    fn rejects_non_curl() {
        assert!(from_curl("wget https://x").is_err());
    }
}
