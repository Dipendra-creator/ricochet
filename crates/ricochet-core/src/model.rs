//! The request model shared by the app, the CLI and the file format.

use serde::{Deserialize, Serialize};

/// HTTP methods offered in the method picker. Any other token in a `.http`
/// file is kept as written.
pub const METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

/// A header or query parameter row. Disabled rows stay in the file but are not sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    pub enabled: bool,
}

impl KeyValue {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            enabled: true,
        }
    }

    pub fn disabled(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            enabled: false,
        }
    }
}

/// One saved request. On disk this is one `.http` file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub name: String,
    pub description: String,
    pub method: String,
    pub url: String,
    pub headers: Vec<KeyValue>,
    pub body: String,
    /// Checks on the response, one per line, such as `status == 201` or `$.id exists`.
    /// Written as `# @expect …` lines in the file.
    #[serde(default)]
    pub expects: Vec<String>,
    /// Values to save from the response for later requests, such as `token = $.access_token`.
    /// Written as `# @set …` lines in the file.
    #[serde(default)]
    pub sets: Vec<(String, String)>,
}

impl Default for Request {
    fn default() -> Self {
        Self {
            name: "New request".into(),
            description: String::new(),
            method: "GET".into(),
            url: String::new(),
            headers: Vec::new(),
            body: String::new(),
            expects: Vec::new(),
            sets: Vec::new(),
        }
    }
}

impl Request {
    pub fn new(name: impl Into<String>, method: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            method: method.into(),
            url: url.into(),
            ..Default::default()
        }
    }

    pub fn with_header(mut self, key: &str, value: &str) -> Self {
        self.headers.push(KeyValue::new(key, value));
        self
    }

    pub fn with_body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }

    pub fn expect(mut self, check: impl Into<String>) -> Self {
        self.expects.push(check.into());
        self
    }

    pub fn set(mut self, name: impl Into<String>, from: impl Into<String>) -> Self {
        self.sets.push((name.into(), from.into()));
        self
    }

    /// Checks and saved values as editable lines: checks as written, saved values as `set name = from`.
    pub fn checks_text(&self) -> String {
        let mut lines: Vec<String> = self.expects.clone();
        lines.extend(self.sets.iter().map(|(n, f)| format!("set {n} = {f}")));
        lines.join("\n")
    }

    /// The reverse of [`Request::checks_text`]. Blank lines and `#` comments are skipped.
    pub fn set_checks_text(&mut self, text: &str) {
        self.expects.clear();
        self.sets.clear();
        for line in text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            match line.strip_prefix("set ").and_then(|r| r.split_once('=')) {
                Some((n, f)) if !n.trim().is_empty() && !n.trim().contains(' ') => {
                    self.sets.push((n.trim().to_string(), f.trim().to_string()))
                }
                _ => self.expects.push(line.to_string()),
            }
        }
    }

    /// First enabled header with this name, case-insensitive.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|h| h.enabled && h.key.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str())
    }

    /// Query parameters parsed out of the URL, in order. `{{vars}}` are left as written.
    pub fn query_params(&self) -> Vec<KeyValue> {
        let Some((_, query)) = self.url.split_once('?') else {
            return Vec::new();
        };
        let query = query.split('#').next().unwrap_or("");
        query
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((k, v)) => KeyValue::new(k, v),
                None => KeyValue::new(pair, ""),
            })
            .collect()
    }

    /// Rewrite the URL's query string from rows. Disabled and empty rows are dropped.
    pub fn set_query_params(&mut self, params: &[KeyValue]) {
        let base = self.url.split('?').next().unwrap_or("").to_string();
        let query: Vec<String> = params
            .iter()
            .filter(|p| p.enabled && !p.key.is_empty())
            .map(|p| {
                if p.value.is_empty() {
                    p.key.clone()
                } else {
                    format!("{}={}", p.key, p.value)
                }
            })
            .collect();
        self.url = if query.is_empty() {
            base
        } else {
            format!("{base}?{}", query.join("&"))
        };
    }
}

/// What came back from a request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Response {
    pub status: u16,
    pub status_text: String,
    pub elapsed_ms: u128,
    pub size_bytes: usize,
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// The URL that was actually called, after variables were filled in.
    pub final_url: String,
}

impl Response {
    pub fn content_type(&self) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
            .map(|(_, v)| v.as_str())
    }

    pub fn is_json(&self) -> bool {
        self.content_type()
            .map(|c| c.contains("json"))
            .unwrap_or(false)
            || matches!(self.body.trim_start().chars().next(), Some('{') | Some('['))
    }

    /// Body formatted for reading: pretty JSON when it parses, the raw text otherwise.
    pub fn pretty_body(&self) -> String {
        if self.is_json() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&self.body) {
                if let Ok(s) = serde_json::to_string_pretty(&v) {
                    return s;
                }
            }
        }
        self.body.clone()
    }

    pub fn status_class(&self) -> StatusClass {
        match self.status {
            200..=299 => StatusClass::Success,
            300..=399 => StatusClass::Redirect,
            400..=499 => StatusClass::ClientError,
            _ => StatusClass::ServerError,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusClass {
    Success,
    Redirect,
    ClientError,
    ServerError,
}

/// Human-readable byte size: 512 B, 1.4 KB, 2.0 MB.
pub fn format_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_params_round_trip() {
        let mut r = Request::new("x", "GET", "{{base}}/users?page=2&limit=10&flag");
        let mut p = r.query_params();
        assert_eq!(p.len(), 3);
        assert_eq!(p[0], KeyValue::new("page", "2"));
        assert_eq!(p[2], KeyValue::new("flag", ""));
        p[1].enabled = false;
        p.push(KeyValue::new("q", "{{term}}"));
        r.set_query_params(&p);
        assert_eq!(r.url, "{{base}}/users?page=2&flag&q={{term}}");
        r.set_query_params(&[]);
        assert_eq!(r.url, "{{base}}/users");
    }

    #[test]
    fn pretty_json() {
        let resp = Response {
            status: 200,
            status_text: "OK".into(),
            elapsed_ms: 1,
            size_bytes: 9,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: r#"{"a":1}"#.into(),
            final_url: String::new(),
        };
        assert_eq!(resp.pretty_body(), "{\n  \"a\": 1\n}");
        assert_eq!(format_size(2048), "2.0 KB");
    }
}
