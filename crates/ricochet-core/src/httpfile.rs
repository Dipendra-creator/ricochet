//! Reading and writing `.http` files.
//!
//! The format is the plain-text one used by the VS Code REST Client and
//! JetBrains HTTP Client, so files work in those tools too:
//!
//! ```text
//! # @name Create user
//! # @description Makes a new user in the dev database
//! POST {{baseUrl}}/users
//! Content-Type: application/json
//! # @off X-Debug: 1
//!
//! {"name": "Asha"}
//! ```
//!
//! Ricochet writes one request per file, which keeps Git diffs small and
//! merge conflicts rare when a team edits the same collection. It reads files
//! with several requests separated by `###` lines too.

use crate::model::{KeyValue, Request, METHODS};

/// A parsed `.http` file: file-level `@name = value` variables plus requests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpFile {
    pub variables: Vec<(String, String)>,
    pub requests: Vec<Request>,
}

fn comment_body(line: &str) -> Option<&str> {
    let t = line.trim_start();
    t.strip_prefix('#')
        .or_else(|| t.strip_prefix("//"))
        .map(|s| s.trim())
}

fn is_request_line(line: &str) -> bool {
    let t = line.trim();
    if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("{{") {
        return true;
    }
    let Some((first, rest)) = t.split_once(char::is_whitespace) else {
        return false;
    };
    !rest.trim().is_empty()
        && (METHODS.contains(&first)
            || first.chars().all(|c| c.is_ascii_uppercase()) && first.len() >= 3)
}

/// Parse a `.http` file. `fallback_name` names a request that has no `@name`
/// (usually the file stem).
pub fn parse(text: &str, fallback_name: &str) -> HttpFile {
    let mut file = HttpFile::default();
    let text = text.replace("\r\n", "\n");

    // Split on ### separators; the text after ### can name the request.
    let mut blocks: Vec<(Option<String>, Vec<&str>)> = vec![(None, Vec::new())];
    for line in text.lines() {
        if let Some(rest) = line.trim_start().strip_prefix("###") {
            let title = rest.trim();
            blocks.push(((!title.is_empty()).then(|| title.to_string()), Vec::new()));
        } else {
            blocks.last_mut().unwrap().1.push(line);
        }
    }

    let total_blocks = blocks
        .iter()
        .filter(|(_, l)| l.iter().any(|x| is_request_line(x)))
        .count();

    for (sep_title, lines) in blocks {
        let mut name = sep_title;
        let mut description: Vec<String> = Vec::new();
        let mut pending_expects: Vec<String> = Vec::new();
        let mut pending_sets: Vec<(String, String)> = Vec::new();
        let mut request: Option<Request> = None;
        let mut in_body = false;
        let mut body: Vec<&str> = Vec::new();

        for line in lines {
            if in_body {
                body.push(line);
                continue;
            }
            match request.as_mut() {
                None => {
                    if line.trim().is_empty() {
                        continue;
                    }
                    if let Some(c) = comment_body(line) {
                        if let Some(n) = c.strip_prefix("@name") {
                            name = Some(n.trim().to_string());
                        } else if let Some(d) = c.strip_prefix("@description") {
                            description.push(d.trim().to_string());
                        } else if let Some(e) = c.strip_prefix("@expect") {
                            pending_expects.push(e.trim().to_string());
                        } else if let Some(st) = c.strip_prefix("@set") {
                            if let Some((n, f)) = st.split_once('=') {
                                pending_sets.push((n.trim().to_string(), f.trim().to_string()));
                            }
                        }
                        continue;
                    }
                    if let Some(var) = line.trim().strip_prefix('@') {
                        if let Some((k, v)) = var.split_once('=') {
                            file.variables
                                .push((k.trim().to_string(), v.trim().to_string()));
                            continue;
                        }
                    }
                    if is_request_line(line) {
                        let t = line.trim();
                        let (method, rest) = match t.split_once(char::is_whitespace) {
                            Some((m, rest)) if !t.starts_with("http") && !t.starts_with("{{") => {
                                (m.to_string(), rest.trim())
                            }
                            _ => ("GET".to_string(), t),
                        };
                        // Drop a trailing HTTP version.
                        let url = match rest.rsplit_once(' ') {
                            Some((u, v)) if v.starts_with("HTTP/") => u.trim(),
                            _ => rest,
                        };
                        request = Some(Request {
                            name: String::new(),
                            method,
                            url: url.to_string(),
                            ..Default::default()
                        });
                    }
                }
                Some(req) => {
                    let t = line.trim();
                    if t.is_empty() {
                        in_body = true;
                        continue;
                    }
                    if let Some(c) = comment_body(line) {
                        if let Some(h) = c.strip_prefix("@off") {
                            if let Some((k, v)) = h.trim().split_once(':') {
                                req.headers.push(KeyValue::disabled(k.trim(), v.trim()));
                            }
                        } else if let Some(e) = c.strip_prefix("@expect") {
                            req.expects.push(e.trim().to_string());
                        } else if let Some(st) = c.strip_prefix("@set") {
                            if let Some((n, f)) = st.split_once('=') {
                                req.sets.push((n.trim().to_string(), f.trim().to_string()));
                            }
                        }
                        continue;
                    }
                    // Multi-line query strings: lines starting with ? or &.
                    if t.starts_with('?') || t.starts_with('&') {
                        req.url.push_str(t);
                        continue;
                    }
                    if let Some((k, v)) = t.split_once(':') {
                        req.headers.push(KeyValue::new(k.trim(), v.trim()));
                    }
                }
            }
        }

        if let Some(mut req) = request {
            while body.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
                body.pop();
            }
            req.body = body.join("\n");
            req.description = description.join("\n");
            pending_expects.append(&mut req.expects);
            req.expects = pending_expects;
            pending_sets.append(&mut req.sets);
            req.sets = pending_sets;
            req.name = name.unwrap_or_else(|| {
                if total_blocks > 1 {
                    format!("{fallback_name} {}", file.requests.len() + 1)
                } else {
                    fallback_name.to_string()
                }
            });
            file.requests.push(req);
        }
    }
    file
}

/// Write one request as a `.http` file.
pub fn serialize(req: &Request) -> String {
    let mut out = String::new();
    out.push_str(&format!("# @name {}\n", req.name.trim()));
    for line in req.description.lines().filter(|l| !l.trim().is_empty()) {
        out.push_str(&format!("# @description {}\n", line.trim()));
    }
    for e in req.expects.iter().filter(|e| !e.trim().is_empty()) {
        out.push_str(&format!("# @expect {}\n", e.trim()));
    }
    for (n, f) in &req.sets {
        out.push_str(&format!("# @set {} = {}\n", n.trim(), f.trim()));
    }
    out.push_str(&format!("{} {}\n", req.method.trim(), req.url.trim()));
    for h in &req.headers {
        if h.key.trim().is_empty() {
            continue;
        }
        if h.enabled {
            out.push_str(&format!("{}: {}\n", h.key.trim(), h.value.trim()));
        } else {
            out.push_str(&format!("# @off {}: {}\n", h.key.trim(), h.value.trim()));
        }
    }
    let body = req.body.trim_end();
    if !body.is_empty() {
        out.push('\n');
        out.push_str(body);
        out.push('\n');
    }
    out
}

/// Write a whole file: `@name = value` variables first, then requests separated by `###`.
pub fn serialize_file(file: &HttpFile) -> String {
    let mut out = String::new();
    for (k, v) in &file.variables {
        out.push_str(&format!("@{k} = {v}\n"));
    }
    for (i, req) in file.requests.iter().enumerate() {
        if i > 0 || !file.variables.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str("###\n");
        }
        out.push_str(&serialize(req));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_single() {
        let req = Request::new("Create user", "POST", "{{baseUrl}}/users")
            .with_header("Content-Type", "application/json")
            .with_body("{\n  \"name\": \"Asha\"\n}");
        let mut req = req;
        req.headers.push(KeyValue::disabled("X-Debug", "1"));
        req.description = "Makes a user".into();
        req.expects = vec!["status == 201".into(), "$.id exists".into()];
        req.sets = vec![("userId".into(), "$.id".into())];
        let text = serialize(&req);
        assert!(
            text.contains("# @expect status == 201\n# @expect $.id exists\n# @set userId = $.id\n")
        );
        let parsed = parse(&text, "file");
        assert_eq!(parsed.requests, vec![req]);
    }

    #[test]
    fn parses_rest_client_files() {
        let text = "@baseUrl = https://api.example.com\n\n### List users\nGET {{baseUrl}}/users\n  ?page=1\n  &limit=5\nAccept: application/json\n\n###\n# @name Create\nPOST {{baseUrl}}/users HTTP/1.1\nContent-Type: application/json\n\n{\"a\": 1}\n\n\n### \nhttps://example.com/health\n";
        let f = parse(text, "users");
        assert_eq!(
            f.variables,
            vec![("baseUrl".into(), "https://api.example.com".into())]
        );
        assert_eq!(f.requests.len(), 3);
        assert_eq!(f.requests[0].name, "List users");
        assert_eq!(f.requests[0].url, "{{baseUrl}}/users?page=1&limit=5");
        assert_eq!(f.requests[0].header("accept"), Some("application/json"));
        assert_eq!(f.requests[1].name, "Create");
        assert_eq!(f.requests[1].url, "{{baseUrl}}/users");
        assert_eq!(f.requests[1].body, "{\"a\": 1}");
        assert_eq!(f.requests[2].method, "GET");
        assert_eq!(f.requests[2].name, "users 3");
    }

    #[test]
    fn whole_file_round_trip() {
        let text = "@baseUrl = https://x.dev\n\n### One\nGET {{baseUrl}}/a\n\n### Two\nPOST {{baseUrl}}/b\nContent-Type: text/plain\n\nhello\n";
        let f = parse(text, "f");
        let again = parse(&serialize_file(&f), "f");
        assert_eq!(f, again);
    }

    #[test]
    fn plain_url_only() {
        let f = parse("https://httpbin.org/get\n", "health");
        assert_eq!(f.requests[0].name, "health");
        assert_eq!(f.requests[0].method, "GET");
    }
}
