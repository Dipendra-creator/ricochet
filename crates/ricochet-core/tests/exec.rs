//! Sends real requests to a tiny local server.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread;

use ricochet_core::env::Vars;
use ricochet_core::exec::{send, SendOptions};
use ricochet_core::Request;

/// Echo server: replies with JSON describing what it received.
fn serve() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let mut headers = Vec::new();
            let mut len = 0usize;
            loop {
                let mut l = String::new();
                reader.read_line(&mut l).unwrap();
                let l = l.trim_end().to_string();
                if l.is_empty() {
                    break;
                }
                if let Some(v) = l.to_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                headers.push(l);
            }
            let mut body = vec![0u8; len];
            reader.read_exact(&mut body).unwrap();
            let mut parts = first.split_whitespace();
            let method = parts.next().unwrap_or("").to_string();
            let path = parts.next().unwrap_or("").to_string();
            let status = if path.starts_with("/status/404") {
                "404 Not Found"
            } else {
                "200 OK"
            };
            let auth = headers
                .iter()
                .find(|h| h.to_lowercase().starts_with("authorization:"))
                .cloned()
                .unwrap_or_default();
            let json = serde_json::json!({"method": method, "path": path, "auth": auth, "body": String::from_utf8_lossy(&body)}).to_string();
            let resp = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}", json.len());
            let mut s = stream;
            s.write_all(resp.as_bytes()).unwrap();
        }
    });
    format!("http://{addr}")
}

#[test]
fn sends_with_variables() {
    let base = serve();
    let mut vars = Vars::new();
    vars.insert("baseUrl".into(), base);
    vars.insert("token".into(), "s3cret".into());
    let req = Request::new("Create", "POST", "{{baseUrl}}/users?x=1")
        .with_header("Authorization", "Bearer {{token}}")
        .with_header("Content-Type", "application/json")
        .with_body(r#"{"name":"Asha"}"#);
    let resp = send(&req, &vars, &SendOptions::default()).unwrap();
    assert_eq!(resp.status, 200);
    assert!(resp.is_json());
    let v: serde_json::Value = serde_json::from_str(&resp.body).unwrap();
    assert_eq!(v["method"], "POST");
    assert_eq!(v["path"], "/users?x=1");
    assert_eq!(
        v["auth"].as_str().unwrap().to_lowercase(),
        "authorization: bearer s3cret"
    );
    assert_eq!(v["body"], r#"{"name":"Asha"}"#);
    assert!(resp.pretty_body().contains("\n  \"method\""));
}

#[test]
fn every_method_and_error_status() {
    let base = serve();
    let mut vars = Vars::new();
    vars.insert("b".into(), base);
    for m in ["GET", "PUT", "PATCH", "DELETE", "OPTIONS", "PURGE"] {
        let resp = send(
            &Request::new("x", m, "{{b}}/m").with_body(if m == "GET" { "" } else { "z" }),
            &vars,
            &SendOptions::default(),
        )
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&resp.body).unwrap();
        assert_eq!(v["method"], m);
    }
    let resp = send(
        &Request::new("x", "GET", "{{b}}/status/404"),
        &vars,
        &SendOptions::default(),
    )
    .unwrap();
    assert_eq!(resp.status, 404);
    assert_eq!(resp.status_text, "Not Found");
}

#[test]
fn missing_variable_is_an_error_not_a_literal() {
    let err = send(
        &Request::new("x", "GET", "{{nope}}/a"),
        &Vars::new(),
        &SendOptions::default(),
    )
    .unwrap_err();
    assert_eq!(err.to_string(), "No value for {{nope}}");
}

#[test]
fn connection_refused_is_friendly() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    let err = send(
        &Request::new("x", "GET", format!("http://127.0.0.1:{port}/")),
        &Vars::new(),
        &SendOptions::default(),
    )
    .unwrap_err();
    assert!(err.to_string().contains("refused"), "{err}");
}
