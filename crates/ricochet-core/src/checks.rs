//! Checks on a response, and values saved from it for later requests.
//!
//! A check is one line: a target, an operator and (usually) an expected value.
//!
//! ```text
//! status == 201
//! status < 300
//! time < 500                      milliseconds
//! size < 10000                    bytes
//! header Content-Type contains json
//! $.status == "succeeded"
//! $.items.length >= 1
//! $.items[0].id exists
//! $.error !exists
//! body contains "ok"
//! ```
//!
//! A saved value is `name = target`, for example `token = $.access_token` or
//! `requestId = header X-Request-Id`. It's kept on this computer and used as
//! `{{token}}` by the next requests.

use std::path::Path;

use serde_json::Value;

use crate::env::Vars;
use crate::model::Response;

#[derive(Clone, Debug, PartialEq)]
pub struct CheckResult {
    /// The check as written.
    pub check: String,
    pub passed: bool,
    /// What the response actually had, for the message.
    pub actual: String,
    /// Why it failed, or a short note when it couldn't be read.
    pub message: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
    Contains,
    NotContains,
    Exists,
    NotExists,
}

const OPS: &[(&str, Op)] = &[
    ("not contains", Op::NotContains),
    ("!contains", Op::NotContains),
    ("contains", Op::Contains),
    ("not exists", Op::NotExists),
    ("!exists", Op::NotExists),
    ("exists", Op::Exists),
    ("==", Op::Eq),
    ("!=", Op::Ne),
    (">=", Op::Ge),
    ("<=", Op::Le),
    (">", Op::Gt),
    ("<", Op::Lt),
];

/// Split a check into target, operator and expected value.
fn split(check: &str) -> Option<(String, Op, String)> {
    let check = check.trim();
    // Find the earliest operator that sits between spaces (or at the end for exists).
    let mut best: Option<(usize, &str, Op)> = None;
    for (tok, op) in OPS {
        let mut from = 0;
        while let Some(i) = check[from..].find(tok) {
            let at = from + i;
            let before_ok = at > 0 && check[..at].ends_with(' ');
            let after = &check[at + tok.len()..];
            let after_ok = after.is_empty() || after.starts_with(' ');
            // Don't match inside a quoted string or a JSON path bracket.
            let quotes = check[..at].matches('"').count() % 2 == 1;
            if before_ok && after_ok && !quotes {
                if best
                    .map(|(b, t, _)| at < b || (at == b && tok.len() > t.len()))
                    .unwrap_or(true)
                {
                    best = Some((at, tok, *op));
                }
                break;
            }
            from = at + tok.len();
        }
    }
    let (at, tok, op) = best?;
    let target = check[..at].trim().to_string();
    let expected = check[at + tok.len()..].trim().to_string();
    if target.is_empty() {
        return None;
    }
    Some((target, op, expected))
}

/// Read a target from the response: `status`, `time`, `size`, `body`,
/// `header Name`, or a JSON path starting with `$`.
pub fn read_target(target: &str, resp: &Response) -> Result<Option<Value>, String> {
    let t = target.trim();
    match t {
        "status" => return Ok(Some(Value::from(resp.status))),
        "time" | "duration" => return Ok(Some(Value::from(resp.elapsed_ms as u64))),
        "size" => return Ok(Some(Value::from(resp.size_bytes as u64))),
        "body" => return Ok(Some(Value::String(resp.body.clone()))),
        _ => {}
    }
    if let Some(name) = t
        .strip_prefix("header ")
        .or_else(|| t.strip_prefix("headers."))
    {
        let name = name.trim();
        return Ok(resp
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| Value::String(v.clone())));
    }
    if t.starts_with('$') {
        let json: Value =
            serde_json::from_str(&resp.body).map_err(|_| "the body isn't JSON".to_string())?;
        return json_path(&json, t);
    }
    Err(format!(
        "don't know how to read `{t}`; use status, time, size, body, header Name or $.path"
    ))
}

/// A small JSON path: `$`, `.key`, `["key"]`, `[0]`, `[-1]` and `.length`.
pub fn json_path(root: &Value, path: &str) -> Result<Option<Value>, String> {
    let mut cur = root.clone();
    let rest = path
        .trim()
        .strip_prefix('$')
        .ok_or("a JSON path starts with $")?;
    let b = rest.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'.' => {
                let start = i + 1;
                let mut end = start;
                while end < b.len() && b[end] != b'.' && b[end] != b'[' {
                    end += 1;
                }
                let key = &rest[start..end];
                if key.is_empty() {
                    return Err(format!("empty key in `{path}`"));
                }
                let next = match (&cur, key) {
                    (Value::Object(m), k) if m.contains_key(k) => m.get(k).cloned(),
                    (Value::Array(a), "length") => Some(Value::from(a.len())),
                    (Value::String(s), "length") => Some(Value::from(s.chars().count())),
                    (Value::Object(m), "length") => Some(Value::from(m.len())),
                    _ => None,
                };
                match next {
                    Some(v) => cur = v,
                    None => return Ok(None),
                }
                i = end;
            }
            b'[' => {
                let end = rest[i..]
                    .find(']')
                    .map(|e| i + e)
                    .ok_or(format!("missing ] in `{path}`"))?;
                let inner = rest[i + 1..end].trim();
                let next = if let Some(k) = inner
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .or_else(|| inner.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
                {
                    cur.get(k).cloned()
                } else if let Ok(n) = inner.parse::<i64>() {
                    match &cur {
                        Value::Array(a) => {
                            let ix = if n < 0 { a.len() as i64 + n } else { n };
                            if ix < 0 {
                                None
                            } else {
                                a.get(ix as usize).cloned()
                            }
                        }
                        _ => None,
                    }
                } else {
                    return Err(format!("can't read `[{inner}]` in `{path}`"));
                };
                match next {
                    Some(v) => cur = v,
                    None => return Ok(None),
                }
                i = end + 1;
            }
            _ => return Err(format!("can't read `{path}`")),
        }
    }
    Ok(Some(cur))
}

/// An expected value as JSON: numbers, true/false/null, "strings" or [arrays]/{objects};
/// anything else is a plain string.
fn parse_expected(s: &str) -> Value {
    let s = s.trim();
    serde_json::from_str(s).unwrap_or_else(|_| Value::String(s.to_string()))
}

fn as_number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(_) | Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

/// A value as display text: strings without quotes, everything else as compact JSON.
pub fn display(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn short(s: String) -> String {
    if s.chars().count() > 80 {
        format!("{}…", s.chars().take(80).collect::<String>())
    } else {
        s
    }
}

fn loosely_equal(a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    match (as_number(a), as_number(b)) {
        (Some(x), Some(y)) if matches!(a, Value::Number(_)) || matches!(b, Value::Number(_)) => {
            (x - y).abs() < 1e-9
        }
        _ => display(a) == display(b) && (a.is_string() || b.is_string()),
    }
}

pub fn evaluate(check: &str, resp: &Response) -> CheckResult {
    let fail = |actual: String, message: String| CheckResult {
        check: check.to_string(),
        passed: false,
        actual,
        message: Some(message),
    };
    let Some((target, op, expected)) = split(check) else {
        return fail(
            String::new(),
            "write it as: target operator value, for example status == 200".into(),
        );
    };
    let actual = match read_target(&target, resp) {
        Ok(v) => v,
        Err(e) => return fail(String::new(), e),
    };
    let actual_text = actual
        .as_ref()
        .map(|v| short(display(v)))
        .unwrap_or_else(|| "nothing".into());
    let exp = parse_expected(&expected);
    let passed = match (op, &actual) {
        (Op::Exists, a) => a.is_some(),
        (Op::NotExists, a) => a.is_none(),
        (_, None) => false,
        (Op::Eq, Some(a)) => loosely_equal(a, &exp),
        (Op::Ne, Some(a)) => !loosely_equal(a, &exp),
        (Op::Contains | Op::NotContains, Some(a)) => {
            let has = match a {
                Value::Array(items) => items.iter().any(|i| loosely_equal(i, &exp)),
                Value::Object(m) => m.contains_key(&display(&exp)),
                other => display(other)
                    .to_lowercase()
                    .contains(&display(&exp).to_lowercase()),
            };
            if op == Op::Contains {
                has
            } else {
                !has
            }
        }
        (Op::Gt | Op::Ge | Op::Lt | Op::Le, Some(a)) => match (as_number(a), as_number(&exp)) {
            (Some(x), Some(y)) => match op {
                Op::Gt => x > y,
                Op::Ge => x >= y,
                Op::Lt => x < y,
                _ => x <= y,
            },
            _ => {
                return fail(
                    actual_text,
                    format!(
                        "can't compare `{}` with `{}` as numbers",
                        short(display(a)),
                        expected
                    ),
                )
            }
        },
    };
    CheckResult {
        check: check.to_string(),
        passed,
        message: (!passed).then(|| match op {
            Op::Exists => format!("{target} isn't in the response"),
            Op::NotExists => format!("{target} is there: {actual_text}"),
            _ if actual.is_none() => format!("{target} isn't in the response"),
            _ => format!("got {actual_text}"),
        }),
        actual: actual_text,
    }
}

pub fn evaluate_all(checks: &[String], resp: &Response) -> Vec<CheckResult> {
    checks
        .iter()
        .filter(|c| !c.trim().is_empty())
        .map(|c| evaluate(c, resp))
        .collect()
}

/// Values to save: `(name, value)` for each `set` whose target is in the response.
pub fn captures(
    sets: &[(String, String)],
    resp: &Response,
) -> Vec<(String, Result<String, String>)> {
    sets.iter()
        .map(|(name, from)| {
            let v = match read_target(from, resp) {
                Ok(Some(v)) => Ok(display(&v)),
                Ok(None) => Err(format!("{from} isn't in the response")),
                Err(e) => Err(e),
            };
            (name.clone(), v)
        })
        .collect()
}

// ----- saved values, kept per environment in .ricochet/saved/<env>.env (git-ignored) -----

fn saved_file(local_dir: &Path, env: Option<&str>) -> std::path::PathBuf {
    local_dir
        .join("saved")
        .join(format!("{}.env", env.unwrap_or("_none")))
}

pub fn load_saved(local_dir: &Path, env: Option<&str>) -> Vars {
    std::fs::read_to_string(saved_file(local_dir, env))
        .map(|t| crate::env::parse_env(&t))
        .unwrap_or_default()
}

pub fn store_saved(
    local_dir: &Path,
    env: Option<&str>,
    values: &[(String, String)],
) -> std::io::Result<()> {
    if values.is_empty() {
        return Ok(());
    }
    let mut all = load_saved(local_dir, env);
    for (k, v) in values {
        // One line per value, so newlines are flattened.
        all.insert(k.clone(), v.replace(['\n', '\r'], " "));
    }
    let path = saved_file(local_dir, env);
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(path, crate::env::write_env(&all))
}

pub fn clear_saved(local_dir: &Path, env: Option<&str>) -> std::io::Result<()> {
    match std::fs::remove_file(saved_file(local_dir, env)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resp() -> Response {
        Response {
            status: 201,
            status_text: "Created".into(),
            elapsed_ms: 42,
            size_bytes: 120,
            headers: vec![("Content-Type".into(), "application/json; charset=utf-8".into()), ("X-Request-Id".into(), "abc123".into())],
            body: r#"{"id":"pay_1","status":"succeeded","amount":49900,"items":[{"id":7,"tags":["a","b"]},{"id":8}],"ok":true,"note":null}"#.into(),
            final_url: String::new(),
        }
    }

    fn pass(c: &str) -> bool {
        evaluate(c, &resp()).passed
    }

    #[test]
    fn status_time_size_headers() {
        assert!(pass("status == 201"));
        assert!(pass("status < 300"));
        assert!(!pass("status == 200"));
        assert!(pass("time < 500"));
        assert!(pass("size <= 120"));
        assert!(pass("header Content-Type contains json"));
        assert!(pass("header x-request-id == abc123"));
        assert!(pass("header X-Missing !exists"));
        assert!(pass("body contains succeeded"));
    }

    #[test]
    fn json_paths() {
        assert!(pass("$.status == \"succeeded\""));
        assert!(pass("$.status == succeeded"));
        assert!(pass("$.amount == 49900"));
        assert!(pass("$.amount > 100"));
        assert!(pass("$.items.length == 2"));
        assert!(pass("$.items[0].id == 7"));
        assert!(pass("$.items[-1].id == 8"));
        assert!(pass("$.items[0].tags contains b"));
        assert!(pass("$[\"ok\"] == true"));
        assert!(pass("$.note == null"));
        assert!(pass("$.note exists"));
        assert!(pass("$.error !exists"));
        assert!(pass("$.error not exists"));
        assert!(pass("$.status != failed"));
        assert!(pass("$.status not contains fail"));
    }

    #[test]
    fn failures_say_why() {
        let r = evaluate("$.status == \"failed\"", &resp());
        assert!(!r.passed);
        assert_eq!(r.message.as_deref(), Some("got succeeded"));
        let r = evaluate("$.missing == 1", &resp());
        assert_eq!(
            r.message.as_deref(),
            Some("$.missing isn't in the response")
        );
        let r = evaluate("status", &resp());
        assert!(!r.passed && r.message.unwrap().contains("operator"));
        let r = evaluate("$.status > 3", &resp());
        assert!(r.message.unwrap().contains("as numbers"));
    }

    #[test]
    fn values_with_spaces_and_operators_inside_quotes() {
        let mut r = resp();
        r.body = r#"{"msg":"a == b"}"#.into();
        assert!(evaluate("$.msg == \"a == b\"", &r).passed);
    }

    #[test]
    fn captures_and_saved_values() {
        let c = captures(
            &[
                ("payId".into(), "$.id".into()),
                ("rid".into(), "header X-Request-Id".into()),
                ("x".into(), "$.nope".into()),
            ],
            &resp(),
        );
        assert_eq!(c[0].1, Ok("pay_1".to_string()));
        assert_eq!(c[1].1, Ok("abc123".to_string()));
        assert!(c[2].1.is_err());
        let d = tempfile::tempdir().unwrap();
        store_saved(d.path(), Some("dev"), &[("payId".into(), "pay_1".into())]).unwrap();
        store_saved(d.path(), Some("dev"), &[("rid".into(), "abc".into())]).unwrap();
        let v = load_saved(d.path(), Some("dev"));
        assert_eq!(v.len(), 2);
        assert!(load_saved(d.path(), Some("prod")).is_empty());
        clear_saved(d.path(), Some("dev")).unwrap();
        assert!(load_saved(d.path(), Some("dev")).is_empty());
    }
}
