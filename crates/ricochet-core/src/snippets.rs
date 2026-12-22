//! A request as ready-to-run code. Pass a resolved request to get real values.

use crate::model::Request;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Curl,
    JavaScript,
    Python,
    Go,
    HTTPie,
}

impl Lang {
    pub const ALL: [Lang; 5] = [
        Lang::Curl,
        Lang::JavaScript,
        Lang::Python,
        Lang::Go,
        Lang::HTTPie,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Lang::Curl => "curl",
            Lang::JavaScript => "JavaScript",
            Lang::Python => "Python",
            Lang::Go => "Go",
            Lang::HTTPie => "HTTPie",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "curl" | "sh" | "shell" => Some(Lang::Curl),
            "js" | "javascript" | "fetch" | "node" => Some(Lang::JavaScript),
            "py" | "python" | "requests" => Some(Lang::Python),
            "go" | "golang" => Some(Lang::Go),
            "httpie" | "http" => Some(Lang::HTTPie),
            _ => None,
        }
    }
}

pub fn generate(req: &Request, lang: Lang) -> String {
    match lang {
        Lang::Curl => crate::curl::to_curl(req),
        Lang::JavaScript => javascript(req),
        Lang::Python => python(req),
        Lang::Go => go(req),
        Lang::HTTPie => httpie(req),
    }
}

fn headers(req: &Request) -> Vec<(&str, &str)> {
    req.headers
        .iter()
        .filter(|h| h.enabled && !h.key.is_empty())
        .map(|h| (h.key.as_str(), h.value.as_str()))
        .collect()
}

/// A string literal that works in JavaScript, Python and Go (JSON escaping).
fn lit(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| format!("{s:?}"))
}

fn is_json(req: &Request) -> bool {
    req.header("content-type")
        .map(|c| c.contains("json"))
        .unwrap_or(false)
        && serde_json::from_str::<serde_json::Value>(&req.body).is_ok()
}

fn javascript(req: &Request) -> String {
    let mut opts = vec![format!("  method: {},", lit(&req.method))];
    let hs = headers(req);
    if !hs.is_empty() {
        let lines: Vec<String> = hs
            .iter()
            .map(|(k, v)| format!("    {}: {},", lit(k), lit(v)))
            .collect();
        opts.push(format!("  headers: {{\n{}\n  }},", lines.join("\n")));
    }
    if !req.body.is_empty() {
        if is_json(req) {
            let pretty = serde_json::to_string_pretty(
                &serde_json::from_str::<serde_json::Value>(&req.body).unwrap(),
            )
            .unwrap();
            let indented = pretty.replace('\n', "\n  ");
            opts.push(format!("  body: JSON.stringify({indented}),"));
        } else {
            opts.push(format!("  body: {},", lit(&req.body)));
        }
    }
    format!(
        "const response = await fetch({}, {{\n{}\n}});\n\nconsole.log(response.status);\nconsole.log(await response.text());\n",
        lit(&req.url),
        opts.join("\n")
    )
}

fn py_value(v: &serde_json::Value, indent: usize) -> String {
    use serde_json::Value;
    let pad = "    ".repeat(indent + 1);
    let end = "    ".repeat(indent);
    match v {
        Value::Null => "None".into(),
        Value::Bool(b) => {
            if *b {
                "True".into()
            } else {
                "False".into()
            }
        }
        Value::Number(n) => n.to_string(),
        Value::String(s) => lit(s),
        Value::Array(a) if a.is_empty() => "[]".into(),
        Value::Array(a) => format!(
            "[\n{}\n{end}]",
            a.iter()
                .map(|x| format!("{pad}{},", py_value(x, indent + 1)))
                .collect::<Vec<_>>()
                .join("\n")
        ),
        Value::Object(m) if m.is_empty() => "{}".into(),
        Value::Object(m) => format!(
            "{{\n{}\n{end}}}",
            m.iter()
                .map(|(k, x)| format!("{pad}{}: {},", lit(k), py_value(x, indent + 1)))
                .collect::<Vec<_>>()
                .join("\n")
        ),
    }
}

fn python(req: &Request) -> String {
    let mut out = String::from("import requests\n\n");
    let mut args = vec![lit(&req.method), lit(&req.url)];
    let json = is_json(req);
    let hs: Vec<(&str, &str)> = headers(req)
        .into_iter()
        .filter(|(k, _)| !(json && k.eq_ignore_ascii_case("content-type")))
        .collect();
    if !hs.is_empty() {
        out.push_str("headers = {\n");
        for (k, v) in &hs {
            out.push_str(&format!("    {}: {},\n", lit(k), lit(v)));
        }
        out.push_str("}\n");
        args.push("headers=headers".into());
    }
    if !req.body.is_empty() {
        if json {
            let v: serde_json::Value = serde_json::from_str(&req.body).unwrap();
            out.push_str(&format!("payload = {}\n", py_value(&v, 0)));
            args.push("json=payload".into());
        } else {
            out.push_str(&format!("payload = {}\n", lit(&req.body)));
            args.push("data=payload".into());
        }
    }
    if !hs.is_empty() || !req.body.is_empty() {
        out.push('\n');
    }
    out.push_str(&format!(
        "response = requests.request({})\n\nprint(response.status_code)\nprint(response.text)\n",
        args.join(", ")
    ));
    out
}

fn go(req: &Request) -> String {
    let body = if req.body.is_empty() {
        "nil".to_string()
    } else if req.body.contains('`') {
        format!("strings.NewReader({})", lit(&req.body))
    } else {
        format!("strings.NewReader(`{}`)", req.body)
    };
    let mut imports = vec!["\"fmt\"", "\"io\"", "\"net/http\""];
    if !req.body.is_empty() {
        imports.push("\"strings\"");
    }
    let mut out = format!(
        "package main\n\nimport (\n{}\n)\n\nfunc main() {{\n",
        imports
            .iter()
            .map(|i| format!("\t{i}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    out.push_str(&format!(
        "\treq, err := http.NewRequest({}, {}, {body})\n\tif err != nil {{\n\t\tpanic(err)\n\t}}\n",
        lit(&req.method),
        lit(&req.url)
    ));
    for (k, v) in headers(req) {
        out.push_str(&format!("\treq.Header.Set({}, {})\n", lit(k), lit(v)));
    }
    out.push_str("\n\tres, err := http.DefaultClient.Do(req)\n\tif err != nil {\n\t\tpanic(err)\n\t}\n\tdefer res.Body.Close()\n\n\tdata, _ := io.ReadAll(res.Body)\n\tfmt.Println(res.Status)\n\tfmt.Println(string(data))\n}\n");
    out
}

fn sh_quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:@=,+".contains(c))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

fn httpie(req: &Request) -> String {
    let mut parts = vec!["http".to_string()];
    if !req.body.is_empty() {
        parts.insert(0, format!("printf '%s' {} |", sh_quote(&req.body)));
    }
    parts.push(req.method.clone());
    parts.push(sh_quote(&req.url));
    for (k, v) in headers(req) {
        parts.push(sh_quote(&format!("{k}:{v}")));
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req() -> Request {
        Request::new("Create", "POST", "https://api.example.com/v1/users")
            .with_header("Content-Type", "application/json")
            .with_header("Authorization", "Bearer abc")
            .with_body("{\"name\":\"Asha\",\"admin\":true,\"tags\":[\"a\"],\"boss\":null}")
    }

    #[test]
    fn every_language() {
        for l in Lang::ALL {
            let code = generate(&req(), l);
            assert!(code.contains("api.example.com/v1/users"), "{l:?}");
            assert!(code.contains("Bearer abc"), "{l:?}");
            assert_eq!(Lang::from_name(l.name()), Some(l));
        }
        let py = generate(&req(), Lang::Python);
        assert!(py.contains("\"admin\": True"));
        assert!(py.contains("\"boss\": None"));
        assert!(py.contains("json=payload"));
        assert!(!py.contains("Content-Type"));
        let js = generate(&req(), Lang::JavaScript);
        assert!(js.contains("JSON.stringify({"));
        let go = generate(&req(), Lang::Go);
        assert!(go.contains("strings.NewReader(`{\"name\""));
        let get = Request::new("x", "GET", "https://x.dev");
        assert!(generate(&get, Lang::Go).contains("nil)"));
        assert!(!generate(&get, Lang::Go).contains("strings"));
        assert_eq!(generate(&get, Lang::HTTPie), "http GET https://x.dev");
    }
}
