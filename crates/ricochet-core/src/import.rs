//! Bring requests in from Postman and OpenAPI.
//!
//! - Postman collections (v2.0 and v2.1 JSON): folders, requests, headers, bodies,
//!   descriptions and collection variables.
//! - Postman environments (JSON): become an environment file.
//! - OpenAPI 3 and Swagger 2 (JSON or YAML): one request per operation, grouped by tag,
//!   with path and query parameters as `{{variables}}` and an example JSON body.
//!
//! Postman already writes variables as `{{name}}`, so they keep working.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::{Map, Value};

use crate::env::{self, Vars};
use crate::model::{KeyValue, Request};
use crate::workspace::{slug, Workspace};

#[derive(Clone, Debug, Default)]
pub struct Imported {
    /// What the file was, for messages: "Postman collection", "OpenAPI 3.0.3", …
    pub kind: String,
    /// A name for the folder to put requests in (the collection or API title).
    pub title: String,
    /// Requests with their folder path (relative), in order.
    pub requests: Vec<(PathBuf, Request)>,
    /// Environments to create or add to.
    pub environments: Vec<(String, Vars)>,
}

/// Work out what a file is and read it.
pub fn parse(text: &str) -> Result<Imported> {
    let value: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => serde_yaml::from_str(text).context("That file isn't JSON or YAML")?,
    };
    if value.get("openapi").is_some() || value.get("swagger").is_some() {
        return openapi(&value);
    }
    if value
        .pointer("/info/schema")
        .and_then(Value::as_str)
        .map(|s| s.contains("getpostman.com"))
        .unwrap_or(false)
        || (value.get("item").is_some() && value.get("info").is_some())
    {
        return postman_collection(&value);
    }
    if value.get("values").and_then(Value::as_array).is_some() && value.get("name").is_some() {
        return postman_environment(&value);
    }
    bail!("Ricochet can import Postman collections, Postman environments and OpenAPI or Swagger specs, and this doesn't look like any of them")
}

pub fn parse_file(path: &Path) -> Result<Imported> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("Couldn't open {}", path.display()))?;
    parse(&text)
}

fn s(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

// ----- Postman -----

fn postman_description(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(o)) => s(o.get("content")),
        _ => String::new(),
    }
}

fn postman_url(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(o)) => {
            if let Some(raw) = o.get("raw").and_then(Value::as_str) {
                return raw.to_string();
            }
            let host = match o.get("host") {
                Some(Value::Array(a)) => a.iter().map(|x| s(Some(x))).collect::<Vec<_>>().join("."),
                other => s(other),
            };
            let path = match o.get("path") {
                Some(Value::Array(a)) => a.iter().map(|x| s(Some(x))).collect::<Vec<_>>().join("/"),
                other => s(other),
            };
            let proto = o
                .get("protocol")
                .and_then(Value::as_str)
                .map(|p| format!("{p}://"))
                .unwrap_or_default();
            let mut url = format!("{proto}{host}/{path}");
            if let Some(Value::Array(q)) = o.get("query") {
                let parts: Vec<String> = q
                    .iter()
                    .filter(|p| !p.get("disabled").and_then(Value::as_bool).unwrap_or(false))
                    .map(|p| format!("{}={}", s(p.get("key")), s(p.get("value"))))
                    .collect();
                if !parts.is_empty() {
                    url.push('?');
                    url.push_str(&parts.join("&"));
                }
            }
            url
        }
        _ => String::new(),
    }
}

fn postman_request(name: &str, r: &Value) -> Request {
    let mut req = Request {
        name: name.to_string(),
        ..Default::default()
    };
    if let Value::String(url) = r {
        req.url = url.clone();
        return req;
    }
    req.method = r
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("GET")
        .to_uppercase();
    req.url = postman_url(r.get("url"));
    req.description = postman_description(r.get("description"));
    if let Some(Value::Array(hs)) = r.get("header") {
        for h in hs {
            let disabled = h.get("disabled").and_then(Value::as_bool).unwrap_or(false);
            req.headers.push(KeyValue {
                key: s(h.get("key")),
                value: s(h.get("value")),
                enabled: !disabled,
            });
        }
    }
    // Postman keeps auth separately; turn the common kinds into headers.
    if let Some(auth) = r.get("auth") {
        let kind = s(auth.get("type"));
        let find = |list: &str, key: &str| -> String {
            auth.get(list)
                .and_then(Value::as_array)
                .and_then(|a| a.iter().find(|x| s(x.get("key")) == key))
                .map(|x| s(x.get("value")))
                .unwrap_or_default()
        };
        match kind.as_str() {
            "bearer" => req.headers.push(KeyValue::new(
                "Authorization",
                format!("Bearer {}", find("bearer", "token")),
            )),
            "apikey" => {
                let key = find("apikey", "key");
                if !key.is_empty() && find("apikey", "in") != "query" {
                    req.headers
                        .push(KeyValue::new(key, find("apikey", "value")));
                }
            }
            "basic" => {
                let user = find("basic", "username");
                let pass = find("basic", "password");
                req.headers.push(KeyValue::new(
                    "Authorization",
                    format!(
                        "Basic {}",
                        crate::curl::base64_pub(&format!("{user}:{pass}"))
                    ),
                ));
            }
            _ => {}
        }
    }
    if let Some(body) = r.get("body") {
        match s(body.get("mode")).as_str() {
            "raw" => {
                req.body = s(body.get("raw"));
                let lang = body
                    .pointer("/options/raw/language")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if lang == "json" && req.header("content-type").is_none() {
                    req.headers
                        .push(KeyValue::new("Content-Type", "application/json"));
                }
            }
            "urlencoded" => {
                if let Some(Value::Array(ps)) = body.get("urlencoded") {
                    req.body = ps
                        .iter()
                        .filter(|p| !p.get("disabled").and_then(Value::as_bool).unwrap_or(false))
                        .map(|p| format!("{}={}", s(p.get("key")), s(p.get("value"))))
                        .collect::<Vec<_>>()
                        .join("&");
                    if req.header("content-type").is_none() {
                        req.headers.push(KeyValue::new(
                            "Content-Type",
                            "application/x-www-form-urlencoded",
                        ));
                    }
                }
            }
            "graphql" => {
                let q = s(body.pointer("/graphql/query"));
                let vars: Value = serde_json::from_str(&s(body.pointer("/graphql/variables")))
                    .unwrap_or(Value::Object(Map::new()));
                req.body = serde_json::to_string_pretty(
                    &serde_json::json!({"query": q, "variables": vars}),
                )
                .unwrap_or_default();
                if req.header("content-type").is_none() {
                    req.headers
                        .push(KeyValue::new("Content-Type", "application/json"));
                }
            }
            _ => {}
        }
    }
    req
}

fn postman_items(items: &[Value], folder: &Path, out: &mut Vec<(PathBuf, Request)>) {
    for item in items {
        let name = s(item.get("name"));
        if let Some(Value::Array(children)) = item.get("item") {
            let sub = folder.join(slug(if name.is_empty() { "folder" } else { &name }));
            postman_items(children, &sub, out);
        } else if let Some(r) = item.get("request") {
            let mut req = postman_request(if name.is_empty() { "Request" } else { &name }, r);
            if req.description.is_empty() {
                req.description = postman_description(item.get("description"));
            }
            out.push((folder.to_path_buf(), req));
        }
    }
}

fn postman_collection(v: &Value) -> Result<Imported> {
    let title = s(v.pointer("/info/name"));
    let mut requests = Vec::new();
    if let Some(Value::Array(items)) = v.get("item") {
        postman_items(items, Path::new(""), &mut requests);
    }
    let mut globals = Vars::new();
    if let Some(Value::Array(vars)) = v.get("variable") {
        for x in vars {
            let k = s(x.get("key"));
            if !k.is_empty() {
                globals.insert(k, s(x.get("value")));
            }
        }
    }
    let environments = if globals.is_empty() {
        Vec::new()
    } else {
        vec![("global".to_string(), globals)]
    };
    Ok(Imported {
        kind: "Postman collection".into(),
        title,
        requests,
        environments,
    })
}

fn postman_environment(v: &Value) -> Result<Imported> {
    let name = s(v.get("name"));
    let mut vars = Vars::new();
    for x in v
        .get("values")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if x.get("enabled").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        let k = s(x.get("key"));
        if !k.is_empty() {
            vars.insert(k, s(x.get("value")));
        }
    }
    Ok(Imported {
        kind: "Postman environment".into(),
        title: name.clone(),
        requests: Vec::new(),
        environments: vec![(slug(&name), vars)],
    })
}

// ----- OpenAPI / Swagger -----

fn resolve_ref<'a>(root: &'a Value, v: &'a Value) -> &'a Value {
    let mut cur = v;
    for _ in 0..16 {
        match cur.get("$ref").and_then(Value::as_str) {
            Some(r) if r.starts_with("#/") => {
                let ptr = r[1..].replace("~1", "/");
                match root.pointer(&ptr) {
                    Some(next) => cur = next,
                    None => return cur,
                }
            }
            _ => return cur,
        }
    }
    cur
}

/// A small example value for a JSON schema.
fn example_for(root: &Value, schema: &Value, depth: usize) -> Value {
    let schema = resolve_ref(root, schema);
    if depth > 6 {
        return Value::Null;
    }
    if let Some(e) = schema.get("example") {
        return e.clone();
    }
    if let Some(d) = schema.get("default") {
        return d.clone();
    }
    if let Some(Value::Array(e)) = schema.get("enum") {
        if let Some(first) = e.first() {
            return first.clone();
        }
    }
    for key in ["allOf", "oneOf", "anyOf"] {
        if let Some(Value::Array(list)) = schema.get(key) {
            if key == "allOf" {
                let mut merged = Map::new();
                for part in list {
                    if let Value::Object(m) = example_for(root, part, depth + 1) {
                        merged.extend(m);
                    }
                }
                return Value::Object(merged);
            }
            if let Some(first) = list.first() {
                return example_for(root, first, depth + 1);
            }
        }
    }
    let ty = schema.get("type").and_then(|t| {
        t.as_str().map(str::to_string).or_else(|| {
            t.as_array()
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .map(str::to_string)
        })
    });
    match ty.as_deref() {
        Some("object") | None if schema.get("properties").is_some() => {
            let mut m = Map::new();
            if let Some(Value::Object(props)) = schema.get("properties") {
                for (k, p) in props {
                    m.insert(k.clone(), example_for(root, p, depth + 1));
                }
            }
            Value::Object(m)
        }
        Some("array") => Value::Array(
            schema
                .get("items")
                .map(|i| vec![example_for(root, i, depth + 1)])
                .unwrap_or_default(),
        ),
        Some("integer") => Value::from(0),
        Some("number") => Value::from(0.0),
        Some("boolean") => Value::Bool(true),
        Some("string") => Value::String(match schema.get("format").and_then(Value::as_str) {
            Some("date-time") => "2026-01-01T00:00:00Z".into(),
            Some("date") => "2026-01-01".into(),
            Some("email") => "user@example.com".into(),
            Some("uuid") => "{{$uuid}}".into(),
            Some("uri") | Some("url") => "https://example.com".into(),
            _ => "string".into(),
        }),
        Some("object") => Value::Object(Map::new()),
        _ => Value::Null,
    }
}

fn openapi(v: &Value) -> Result<Imported> {
    let version = s(v.get("openapi").or_else(|| v.get("swagger")));
    let swagger2 = v.get("swagger").is_some();
    let title = s(v.pointer("/info/title"));
    let base = if swagger2 {
        let scheme = v
            .get("schemes")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .unwrap_or("https");
        let host = s(v.get("host"));
        if host.is_empty() {
            String::new()
        } else {
            format!("{scheme}://{host}{}", s(v.get("basePath")))
        }
    } else {
        let url = s(v.pointer("/servers/0/url"));
        // Fill server variables with their defaults.
        let mut url = url;
        if let Some(Value::Object(vars)) = v.pointer("/servers/0/variables") {
            for (k, d) in vars {
                url = url.replace(&format!("{{{k}}}"), &s(d.get("default")));
            }
        }
        url
    };
    let mut globals = Vars::new();
    if !base.is_empty() {
        globals.insert("baseUrl".into(), base.trim_end_matches('/').to_string());
    }

    let mut requests = Vec::new();
    let methods = ["get", "post", "put", "patch", "delete", "head", "options"];
    if let Some(Value::Object(paths)) = v.get("paths") {
        for (path, item) in paths {
            let item = resolve_ref(v, item);
            let shared_params: Vec<Value> = item
                .get("parameters")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for m in methods {
                let Some(op) = item.get(m) else { continue };
                let name = [s(op.get("summary")), s(op.get("operationId"))]
                    .into_iter()
                    .find(|n| !n.is_empty())
                    .unwrap_or_else(|| format!("{} {path}", m.to_uppercase()));
                let folder = op
                    .get("tags")
                    .and_then(Value::as_array)
                    .and_then(|t| t.first())
                    .and_then(Value::as_str)
                    .map(slug)
                    .unwrap_or_default();
                let mut req = Request::new(name, m.to_uppercase(), String::new());
                req.description = s(op.get("description"));
                // {id} -> {{id}}
                let mut url_path = String::new();
                let mut rest = path.as_str();
                while let Some(i) = rest.find('{') {
                    url_path.push_str(&rest[..i]);
                    match rest[i..].find('}') {
                        Some(j) => {
                            url_path.push_str(&format!("{{{{{}}}}}", &rest[i + 1..i + j]));
                            rest = &rest[i + j + 1..];
                        }
                        None => {
                            url_path.push_str(&rest[i..]);
                            rest = "";
                        }
                    }
                }
                url_path.push_str(rest);
                let mut query = Vec::new();
                let params: Vec<Value> = shared_params
                    .iter()
                    .chain(
                        op.get("parameters")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten(),
                    )
                    .cloned()
                    .collect();
                for p in &params {
                    let p = resolve_ref(v, p);
                    let pname = s(p.get("name"));
                    let required = p.get("required").and_then(Value::as_bool).unwrap_or(false);
                    match s(p.get("in")).as_str() {
                        "query" => {
                            // Use the spec's example or default when it has one.
                            let sample = p
                                .get("example")
                                .or_else(|| p.pointer("/schema/example"))
                                .or_else(|| p.get("default"))
                                .or_else(|| p.pointer("/schema/default"))
                                .map(|e| match e {
                                    Value::String(t) => t.clone(),
                                    other => other.to_string(),
                                });
                            let kv = KeyValue::new(
                                pname.clone(),
                                sample.unwrap_or_else(|| format!("{{{{{pname}}}}}")),
                            );
                            if required {
                                query.push(kv)
                            } else {
                                query.push(KeyValue {
                                    enabled: false,
                                    ..kv
                                })
                            }
                        }
                        "header" => req.headers.push(KeyValue {
                            key: pname.clone(),
                            value: format!("{{{{{pname}}}}}"),
                            enabled: required,
                        }),
                        "body" if swagger2 => {
                            if let Some(schema) = p.get("schema") {
                                req.body = serde_json::to_string_pretty(&example_for(v, schema, 0))
                                    .unwrap_or_default();
                                req.headers
                                    .push(KeyValue::new("Content-Type", "application/json"));
                            }
                        }
                        _ => {}
                    }
                }
                req.url = format!("{{{{baseUrl}}}}{url_path}");
                let enabled: Vec<KeyValue> = query.iter().filter(|q| q.enabled).cloned().collect();
                req.set_query_params(&enabled);
                if let Some(rb) = op.get("requestBody") {
                    let rb = resolve_ref(v, rb);
                    if let Some(Value::Object(content)) = rb.get("content") {
                        let (ct, media) = content
                            .iter()
                            .find(|(k, _)| k.contains("json"))
                            .or_else(|| content.iter().next())
                            .map(|(k, m)| (k.clone(), m.clone()))
                            .unwrap_or_default();
                        let example = media
                            .get("example")
                            .cloned()
                            .or_else(|| {
                                media
                                    .get("examples")
                                    .and_then(Value::as_object)
                                    .and_then(|e| e.values().next())
                                    .and_then(|e| resolve_ref(v, e).get("value").cloned())
                            })
                            .or_else(|| media.get("schema").map(|sch| example_for(v, sch, 0)));
                        if !ct.is_empty() {
                            req.headers.push(KeyValue::new("Content-Type", ct.clone()));
                        }
                        if let Some(ex) = example {
                            req.body = if ct.contains("json") {
                                serde_json::to_string_pretty(&ex).unwrap_or_default()
                            } else {
                                s(Some(&ex))
                            };
                        }
                    }
                }
                // A first check from the spec: the success status it documents.
                if let Some(Value::Object(responses)) = op.get("responses") {
                    if let Some(code) = responses
                        .keys()
                        .filter(|k| k.starts_with('2') && k.len() == 3)
                        .min()
                    {
                        req.expects.push(format!("status == {code}"));
                    }
                }
                let accepts_json = op
                    .get("responses")
                    .map(|r| r.to_string().contains("application/json"))
                    .unwrap_or(false)
                    || swagger2;
                if accepts_json {
                    req.headers
                        .insert(0, KeyValue::new("Accept", "application/json"));
                }
                requests.push((PathBuf::from(folder), req));
            }
        }
    }
    let kind = if swagger2 {
        format!("Swagger {version}")
    } else {
        format!("OpenAPI {version}")
    };
    Ok(Imported {
        kind,
        title,
        requests,
        environments: if globals.is_empty() {
            Vec::new()
        } else {
            vec![("global".into(), globals)]
        },
    })
}

/// What [`apply`] wrote.
#[derive(Clone, Debug, Default)]
pub struct Applied {
    pub folder: PathBuf,
    pub files: Vec<PathBuf>,
    pub environments: Vec<String>,
}

/// Write imported requests under `into` (relative to the workspace root; a new folder named
/// after the collection if `None`) and add environment values. Existing values are kept.
pub fn apply(ws: &Workspace, imported: &Imported, into: Option<&Path>) -> Result<Applied> {
    let folder = match into {
        Some(p) => p.to_path_buf(),
        None if !imported.requests.is_empty() && !imported.title.is_empty() => {
            PathBuf::from(slug(&imported.title))
        }
        None => PathBuf::new(),
    };
    let mut out = Applied {
        folder: ws.root.join(&folder),
        ..Default::default()
    };
    for (sub, req) in &imported.requests {
        let path = ws.create_request(&folder.join(sub), req)?;
        out.files.push(path);
    }
    let env_dir = ws.root.join("environments");
    for (name, vars) in &imported.environments {
        std::fs::create_dir_all(&env_dir)?;
        let file = env_dir.join(format!("{name}.env"));
        let mut existing = std::fs::read_to_string(&file)
            .map(|t| env::parse_env(&t))
            .unwrap_or_default();
        for (k, v) in vars {
            existing.entry(k.clone()).or_insert_with(|| v.clone());
        }
        std::fs::write(&file, env::write_env(&existing))?;
        out.environments.push(name.clone());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const POSTMAN: &str = r#"{
      "info": {"name": "Shop API", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
      "variable": [{"key": "baseUrl", "value": "https://shop.example.com"}],
      "item": [
        {"name": "Orders", "item": [
          {"name": "List orders", "request": {"method": "GET", "header": [{"key": "Accept", "value": "application/json"}, {"key": "X-Old", "value": "1", "disabled": true}],
            "url": {"raw": "{{baseUrl}}/orders?limit=10", "host": ["{{baseUrl}}"], "path": ["orders"]}}},
          {"name": "Create order", "request": {"method": "POST", "auth": {"type": "bearer", "bearer": [{"key": "token", "value": "{{token}}"}]},
            "body": {"mode": "raw", "raw": "{\"sku\": \"A1\"}", "options": {"raw": {"language": "json"}}}, "url": "{{baseUrl}}/orders"}}
        ]},
        {"name": "Login", "request": {"method": "POST", "url": {"host": ["{{baseUrl}}"], "path": ["login"]},
          "body": {"mode": "urlencoded", "urlencoded": [{"key": "user", "value": "asha"}, {"key": "pass", "value": "x"}]}}}
      ]
    }"#;

    #[test]
    fn postman_collection() {
        let i = parse(POSTMAN).unwrap();
        assert_eq!(i.kind, "Postman collection");
        assert_eq!(i.requests.len(), 3);
        let (folder, list) = &i.requests[0];
        assert_eq!(folder, &PathBuf::from("orders"));
        assert_eq!(list.url, "{{baseUrl}}/orders?limit=10");
        assert!(!list.headers[1].enabled);
        let create = &i.requests[1].1;
        assert_eq!(create.header("authorization"), Some("Bearer {{token}}"));
        assert_eq!(create.header("content-type"), Some("application/json"));
        let login = &i.requests[2].1;
        assert_eq!(login.url, "{{baseUrl}}/login");
        assert_eq!(login.body, "user=asha&pass=x");
        assert_eq!(i.environments[0].1["baseUrl"], "https://shop.example.com");
    }

    #[test]
    fn postman_environment() {
        let i = parse(r#"{"name": "Staging", "values": [{"key": "token", "value": "t", "enabled": true}, {"key": "off", "value": "x", "enabled": false}]}"#).unwrap();
        assert_eq!(
            i.environments,
            vec![(
                "staging".to_string(),
                [("token".to_string(), "t".to_string())]
                    .into_iter()
                    .collect()
            )]
        );
    }

    const OPENAPI_YAML: &str = r#"
openapi: 3.0.3
info: {title: Pet Store, version: "1"}
servers:
  - url: https://{region}.pets.example.com/v1
    variables: {region: {default: eu}}
paths:
  /pets:
    get:
      summary: List pets
      tags: [pets]
      parameters:
        - {name: limit, in: query, required: true, schema: {type: integer}}
        - {name: page, in: query, required: true, schema: {type: integer, example: 2}}
        - {name: cursor, in: query, schema: {type: string}}
      responses: {"200": {description: ok, content: {application/json: {schema: {type: array}}}}}
    post:
      operationId: createPet
      tags: [pets]
      requestBody:
        content:
          application/json:
            schema: {$ref: '#/components/schemas/Pet'}
      responses: {"201": {description: created}}
  /pets/{petId}:
    parameters: [{name: petId, in: path, required: true}]
    delete:
      summary: Delete a pet
      responses: {"204": {description: gone}}
components:
  schemas:
    Pet:
      type: object
      properties:
        name: {type: string, example: Rex}
        age: {type: integer}
        tags: {type: array, items: {type: string}}
        owner: {type: string, format: email}
"#;

    #[test]
    fn openapi_yaml() {
        let i = parse(OPENAPI_YAML).unwrap();
        assert_eq!(i.kind, "OpenAPI 3.0.3");
        assert_eq!(
            i.environments[0].1["baseUrl"],
            "https://eu.pets.example.com/v1"
        );
        assert_eq!(i.requests.len(), 3);
        let list = &i.requests[0].1;
        assert_eq!(i.requests[0].0, PathBuf::from("pets"));
        assert_eq!(list.name, "List pets");
        assert_eq!(list.url, "{{baseUrl}}/pets?limit={{limit}}&page=2");
        assert_eq!(list.expects, vec!["status == 200".to_string()]);
        let create = &i.requests[1].1;
        assert_eq!(create.name, "createPet");
        let body: Value = serde_json::from_str(&create.body).unwrap();
        assert_eq!(body["name"], "Rex");
        assert_eq!(body["owner"], "user@example.com");
        assert_eq!(body["tags"], serde_json::json!(["string"]));
        let del = &i.requests[2].1;
        assert_eq!(del.url, "{{baseUrl}}/pets/{{petId}}");
        assert_eq!(i.requests[2].0, PathBuf::new());
    }

    #[test]
    fn apply_writes_files_and_keeps_existing_values() {
        let d = tempfile::tempdir().unwrap();
        let ws = Workspace::create(d.path(), "x", true).unwrap();
        std::fs::write(
            d.path().join("environments/global.env"),
            "baseUrl=http://mine\n",
        )
        .unwrap();
        let a = apply(&ws, &parse(POSTMAN).unwrap(), None).unwrap();
        assert_eq!(a.files.len(), 3);
        assert!(d.path().join("shop-api/orders/list-orders.http").exists());
        assert!(d.path().join("shop-api/login.http").exists());
        let g = std::fs::read_to_string(d.path().join("environments/global.env")).unwrap();
        assert_eq!(g, "baseUrl=http://mine\n");
    }

    #[test]
    fn rejects_other_json() {
        assert!(parse(r#"{"hello": 1}"#).is_err());
        assert!(parse("not: [valid").is_err());
    }
}
