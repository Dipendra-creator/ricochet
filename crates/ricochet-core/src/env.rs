//! Environments and `{{variable}}` substitution.
//!
//! An environment is a `KEY=value` file in `environments/`. Next to it, a
//! `<name>.local.env` file holds the same keys with private values (tokens,
//! passwords). Local files are git-ignored, so a team shares the shape of an
//! environment without sharing anyone's secrets.

use std::collections::BTreeMap;
use std::path::Path;

use crate::model::{KeyValue, Request};

pub type Vars = BTreeMap<String, String>;

/// Parse `KEY=value` lines. `#` starts a comment line; quotes around a value are removed.
pub fn parse_env(text: &str) -> Vars {
    let mut vars = Vars::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let t = t.strip_prefix("export ").unwrap_or(t);
        if let Some((k, v)) = t.split_once('=') {
            let v = v.trim();
            let v = v
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .or_else(|| v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
                .unwrap_or(v);
            vars.insert(k.trim().to_string(), v.to_string());
        }
    }
    vars
}

pub fn write_env(vars: &Vars) -> String {
    vars.iter().map(|(k, v)| format!("{k}={v}\n")).collect()
}

/// Names of the environments in a workspace (file stems in `environments/`,
/// without `global` and without `.local` files), sorted.
pub fn list_environments(root: &Path) -> Vec<String> {
    let dir = root.join("environments");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".env").map(str::to_string))
        .filter(|n| !n.ends_with(".local") && n != "global")
        .collect();
    names.sort();
    names
}

fn read_vars(path: &Path) -> Vars {
    std::fs::read_to_string(path)
        .map(|t| parse_env(&t))
        .unwrap_or_default()
}

/// Variables for an environment, merged in this order (later wins):
/// `global.env`, `global.local.env`, `<env>.env`, `<env>.local.env`.
pub fn load_environment(root: &Path, env: Option<&str>) -> Vars {
    let dir = root.join("environments");
    let mut vars = read_vars(&dir.join("global.env"));
    vars.extend(read_vars(&dir.join("global.local.env")));
    if let Some(env) = env {
        vars.extend(read_vars(&dir.join(format!("{env}.env"))));
        vars.extend(read_vars(&dir.join(format!("{env}.local.env"))));
    }
    vars
}

fn dynamic(name: &str) -> Option<String> {
    match name {
        "$uuid" | "$guid" => Some(uuid::Uuid::new_v4().to_string()),
        "$timestamp" => Some(chrono::Utc::now().timestamp().to_string()),
        "$isoTimestamp" => Some(chrono::Utc::now().to_rfc3339()),
        "$randomInt" => Some((uuid::Uuid::new_v4().as_u128() % 1000).to_string()),
        _ => None,
    }
}

/// Replace every `{{name}}` in `text`. Unknown names are left in place and returned.
pub fn interpolate(text: &str, vars: &Vars) -> (String, Vec<String>) {
    let mut out = String::with_capacity(text.len());
    let mut missing = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let name = after[..end].trim();
        match vars.get(name).cloned().or_else(|| dynamic(name)) {
            Some(v) => out.push_str(&v),
            None => {
                out.push_str(&rest[start..start + 2 + end + 2]);
                if !missing.iter().any(|m| m == name) {
                    missing.push(name.to_string());
                }
            }
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    (out, missing)
}

/// A copy of the request with variables filled in, plus the names that had no value.
pub fn resolve(req: &Request, vars: &Vars) -> (Request, Vec<String>) {
    let mut missing = Vec::new();
    let mut fill = |s: &str| {
        let (v, m) = interpolate(s, vars);
        for name in m {
            if !missing.contains(&name) {
                missing.push(name);
            }
        }
        v
    };
    let resolved = Request {
        name: req.name.clone(),
        description: req.description.clone(),
        method: req.method.trim().to_uppercase(),
        url: fill(req.url.trim()),
        headers: req
            .headers
            .iter()
            .filter(|h| h.enabled && !h.key.trim().is_empty())
            .map(|h| KeyValue::new(fill(&h.key), fill(&h.value)))
            .collect(),
        body: fill(&req.body),
        expects: req.expects.iter().map(|e| fill(e)).collect(),
        sets: req.sets.clone(),
    };
    (resolved, missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolation() {
        let mut vars = Vars::new();
        vars.insert("base".into(), "https://x.dev".into());
        let (s, missing) = interpolate("{{base}}/u/{{ id }}?t={{$timestamp}}&a={{oops", &vars);
        assert!(s.starts_with("https://x.dev/u/{{ id }}?t="));
        assert!(s.ends_with("&a={{oops"));
        assert_eq!(missing, vec!["id".to_string()]);
    }

    #[test]
    fn local_overrides_shared() {
        let dir = tempfile::tempdir().unwrap();
        let envs = dir.path().join("environments");
        std::fs::create_dir_all(&envs).unwrap();
        std::fs::write(envs.join("global.env"), "app=ricochet\n").unwrap();
        std::fs::write(
            envs.join("dev.env"),
            "token=CHANGE_ME\nbase='http://localhost'\n",
        )
        .unwrap();
        std::fs::write(envs.join("dev.local.env"), "token=secret\n").unwrap();
        std::fs::write(envs.join("prod.env"), "base=https://api\n").unwrap();
        assert_eq!(list_environments(dir.path()), vec!["dev", "prod"]);
        let v = load_environment(dir.path(), Some("dev"));
        assert_eq!(v["token"], "secret");
        assert_eq!(v["base"], "http://localhost");
        assert_eq!(v["app"], "ricochet");
    }
}
