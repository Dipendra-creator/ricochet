//! `rico`: run Ricochet requests from a terminal or CI.
//!
//! ```text
//! rico init my-api                 make a workspace with examples
//! rico ls                          list requests
//! rico send users/create-user      send a request (path, with or without .http)
//! rico send --env prod users/list  pick an environment
//! rico run basics                  send every request in a folder, fail on any 4xx/5xx
//! rico curl users/create-user      print it as a curl command
//! rico import "curl https://…"     save a curl command as a request
//! rico status | rico sync          team sharing through Git
//! ```

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, Context, Result};
use ricochet_core::{checks, curl, env, exec, import, runner, snippets, sync, Node, Workspace};

const HELP: &str = "rico: run Ricochet API requests from the terminal

USAGE:
  rico init <folder> [--name NAME]     Make a workspace with example requests
  rico ls                              List requests
  rico send <request> [-v]             Send one request, show the response and its checks
  rico run [folder] [--junit FILE]     Run every request in a folder in order (exit 1 if any fails)
  rico code <request> [--lang LANG]    Print a request as code: curl, js, python, go or httpie
  rico curl <request>                  Same as code with curl
  rico import <file> [--to DIR]        Import a Postman collection or environment, or an OpenAPI spec
  rico import \"<curl …>\" [--to DIR]  Save a curl command as a request
  rico forget                          Clear values saved by # @set for the environment
  rico envs                            List environments
  rico status                          Show what's shared and what's new from your team
  rico sync [-m MESSAGE]               Commit, pull your team's changes and push

OPTIONS:
  -w, --workspace DIR   Workspace folder (default: current folder or a parent with ricochet.toml)
  -e, --env NAME        Environment to use (default: the workspace's default)
  -v, --verbose         Show response headers
  -l, --lang LANG       Language for `code`
      --junit FILE      Write a JUnit XML report from `run`, for CI test summaries
";

struct Opts {
    workspace: Option<PathBuf>,
    env: Option<String>,
    verbose: bool,
    message: Option<String>,
    name: Option<String>,
    to: Option<PathBuf>,
    lang: Option<String>,
    junit: Option<PathBuf>,
    rest: Vec<String>,
}

fn parse(args: Vec<String>) -> Result<Opts> {
    let mut o = Opts {
        workspace: None,
        env: None,
        verbose: false,
        message: None,
        name: None,
        to: None,
        lang: None,
        junit: None,
        rest: Vec::new(),
    };
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-w" | "--workspace" => {
                o.workspace = Some(it.next().context("--workspace needs a folder")?.into())
            }
            "-e" | "--env" => o.env = Some(it.next().context("--env needs a name")?),
            "-m" | "--message" => o.message = Some(it.next().context("--message needs text")?),
            "--name" => o.name = Some(it.next().context("--name needs text")?),
            "--to" => o.to = Some(it.next().context("--to needs a folder")?.into()),
            "-v" | "--verbose" => o.verbose = true,
            "-l" | "--lang" => o.lang = Some(it.next().context("--lang needs a language")?),
            "--junit" => o.junit = Some(it.next().context("--junit needs a file")?.into()),
            _ => o.rest.push(a),
        }
    }
    Ok(o)
}

fn find_workspace(start: Option<PathBuf>) -> Result<Workspace> {
    if let Some(p) = start {
        return Workspace::open(p);
    }
    let cwd = std::env::current_dir()?;
    let mut dir: &Path = &cwd;
    loop {
        if dir.join(ricochet_core::workspace::CONFIG_FILE).exists() {
            return Workspace::open(dir);
        }
        match dir.parent() {
            Some(p) => dir = p,
            None => return Workspace::open(cwd),
        }
    }
}

fn resolve_request_path(ws: &Workspace, name: &str) -> Result<PathBuf> {
    let candidates = [
        PathBuf::from(name),
        ws.root.join(name),
        ws.root.join(format!("{name}.http")),
    ];
    for c in candidates {
        if c.is_file() {
            return Ok(c);
        }
    }
    // Match by request name too.
    for p in ws.request_paths() {
        if let Ok(r) = ws.load(&p) {
            if r.name.eq_ignore_ascii_case(name) {
                return Ok(p);
            }
        }
    }
    bail!("No request called {name}. Try `rico ls`.")
}

fn pick_env(ws: &Workspace, wanted: Option<String>) -> Option<String> {
    wanted
        .or_else(|| ws.config.default_environment.clone())
        .or_else(|| env::list_environments(&ws.root).into_iter().next())
}

fn color(code: &str, s: &str) -> String {
    if std::env::var_os("NO_COLOR").is_some() || !atty() {
        s.to_string()
    } else {
        format!("\x1b[{code}m{s}\x1b[0m")
    }
}

fn atty() -> bool {
    use std::io::IsTerminal;
    std::io::stdout().is_terminal()
}

fn status_color(status: u16) -> &'static str {
    match status {
        200..=299 => "32",
        300..=399 => "36",
        400..=499 => "33",
        _ => "31",
    }
}

fn print_item(ws: &Workspace, item: &runner::RunItem, verbose: bool, body: bool) {
    match (&item.response, &item.error) {
        (_, Some(e)) => println!(
            "{}  {:<7} {}  {}",
            color("31", "ERR "),
            item.method,
            ws.relative(&item.path).display(),
            e
        ),
        (Some(resp), None) => {
            let mark = if item.passed() {
                color("32", "PASS")
            } else {
                color("31", "FAIL")
            };
            // A run lists many requests, so it shows names; a single send shows the URL.
            let what = if body {
                resp.final_url.clone()
            } else {
                format!("{:<24}", item.name)
            };
            println!(
                "{mark}  {:<7} {}  {}  {} ms  {}",
                color("1", &item.method),
                what,
                color(
                    status_color(resp.status),
                    &format!("{} {}", resp.status, resp.status_text)
                ),
                resp.elapsed_ms,
                ricochet_core::model::format_size(resp.size_bytes)
            );
            if verbose {
                for (k, v) in &resp.headers {
                    println!("      {} {v}", color("36", &format!("{k}:")));
                }
            }
            for c in &item.checks {
                if c.passed {
                    println!("      {} {}", color("32", "✓"), c.check);
                } else {
                    let why = c
                        .message
                        .clone()
                        .unwrap_or_else(|| format!("got {}", c.actual));
                    println!(
                        "      {} {}  {}",
                        color("31", "✗"),
                        c.check,
                        color("2", &why)
                    );
                }
            }
            for (name, v) in &item.saved {
                match v {
                    Ok(v) => println!("      {} {name} = {}", color("36", "saved"), short(v)),
                    Err(e) => println!("      {} {name}: {e}", color("33", "not saved")),
                }
            }
            if body {
                println!("{}", resp.pretty_body());
            }
        }
        (None, None) => {}
    }
}

fn short(s: &str) -> String {
    if s.chars().count() > 60 {
        format!("{}…", s.chars().take(60).collect::<String>())
    } else {
        s.to_string()
    }
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A JUnit XML report, which CI systems (GitHub Actions, GitLab, Jenkins) can show as test results.
fn junit(ws: &Workspace, summary: &runner::RunSummary) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuite name=\"{}\" tests=\"{}\" failures=\"{}\" time=\"{:.3}\">\n",
        xml(&ws.config.name),
        summary.items.len(),
        summary.failed(),
        summary.total_ms() as f64 / 1000.0
    );
    for item in &summary.items {
        let time = item.response.as_ref().map(|r| r.elapsed_ms).unwrap_or(0) as f64 / 1000.0;
        out.push_str(&format!(
            "  <testcase classname=\"{}\" name=\"{}\" time=\"{time:.3}\">",
            xml(&ws
                .relative(item.path.parent().unwrap_or(&ws.root))
                .display()
                .to_string()),
            xml(&item.name)
        ));
        if !item.passed() {
            let why: Vec<String> = match (&item.error, &item.response) {
                (Some(e), _) => vec![e.clone()],
                (None, Some(r)) if item.checks.is_empty() => vec![format!("status {}", r.status)],
                _ => item
                    .checks
                    .iter()
                    .filter(|c| !c.passed)
                    .map(|c| format!("{}: {}", c.check, c.message.clone().unwrap_or_default()))
                    .collect(),
            };
            out.push_str(&format!("<failure message=\"{}\"/>", xml(&why.join("; "))));
        }
        out.push_str("</testcase>\n");
    }
    out.push_str("</testsuite>\n");
    out
}

fn print_tree(ws: &Workspace, nodes: &[Node], depth: usize) {
    for n in nodes {
        match n {
            Node::Folder { name, children, .. } => {
                println!("{}{}/", "  ".repeat(depth), color("1", name));
                print_tree(ws, children, depth + 1);
            }
            Node::Request { name, method, path } => {
                println!(
                    "{}{:<7} {}  {}",
                    "  ".repeat(depth),
                    color("1", method),
                    name,
                    color("2", &ws.relative(path).display().to_string())
                );
            }
        }
    }
}

fn run() -> Result<ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print!("{HELP}");
        return Ok(ExitCode::SUCCESS);
    }
    if args[0] == "--version" || args[0] == "-V" {
        println!("rico {}", env!("CARGO_PKG_VERSION"));
        return Ok(ExitCode::SUCCESS);
    }
    let mut o = parse(args)?;
    if o.rest.is_empty() {
        print!("{HELP}");
        return Ok(ExitCode::SUCCESS);
    }
    let cmd = o.rest.remove(0);

    match cmd.as_str() {
        "init" => {
            let dir = o
                .rest
                .first()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let name = o.name.clone().unwrap_or_else(|| {
                dir.canonicalize()
                    .unwrap_or(dir.clone())
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "My API".into())
            });
            let ws = Workspace::create(&dir, &name, true)?;
            if sync::init(&ws.root).is_err() {
                eprintln!("(Git isn't set up here, so the workspace isn't a Git repo yet.)");
            }
            println!("Made workspace \"{name}\" in {}", ws.root.display());
            println!("Try: rico -w {} send basics/get-my-ip", dir.display());
        }
        "ls" | "list" => {
            let ws = find_workspace(o.workspace)?;
            println!(
                "{}  {}",
                color("1", &ws.config.name),
                color("2", &ws.root.display().to_string())
            );
            print_tree(&ws, &ws.tree(), 0);
        }
        "send" => {
            let ws = find_workspace(o.workspace)?;
            let name = o.rest.first().context("Which request? Try `rico ls`.")?;
            let path = resolve_request_path(&ws, name)?;
            let env = pick_env(&ws, o.env);
            let item = runner::run_one(&ws, &path, env.as_deref(), &exec::SendOptions::default());
            print_item(&ws, &item, o.verbose, true);
            return Ok(if item.passed() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            });
        }
        "run" => {
            let ws = find_workspace(o.workspace)?;
            let folder = o.rest.first().map(|f| ws.root.join(f));
            if let Some(f) = &folder {
                if !f.exists() {
                    bail!("No folder called {}", o.rest[0]);
                }
            }
            let env = pick_env(&ws, o.env);
            let paths = runner::requests_in(&ws, folder.as_deref());
            if paths.is_empty() {
                bail!("No requests to run");
            }
            let summary = runner::run(
                &ws,
                &paths,
                env.as_deref(),
                &exec::SendOptions::default(),
                |item| print_item(&ws, item, false, false),
            );
            println!(
                "\n{} of {} passed{}  ·  {} ms",
                summary.passed(),
                summary.items.len(),
                if summary.failed() > 0 {
                    color("31", &format!("  ·  {} failed", summary.failed()))
                } else {
                    String::new()
                },
                summary.total_ms()
            );
            if let Some(path) = &o.junit {
                std::fs::write(path, junit(&ws, &summary))?;
                println!("JUnit report: {}", path.display());
            }
            return Ok(if summary.failed() > 0 {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            });
        }
        "code" => {
            let ws = find_workspace(o.workspace)?;
            let path = resolve_request_path(&ws, o.rest.first().context("Which request?")?)?;
            let lang = match &o.lang {
                Some(l) => snippets::Lang::from_name(l).with_context(|| {
                    format!("No snippets for {l}. Try curl, js, python, go or httpie.")
                })?,
                None => snippets::Lang::Curl,
            };
            let vars = ws.variables_for(Some(&path), pick_env(&ws, o.env).as_deref());
            let (resolved, _) = env::resolve(&ws.load(&path)?, &vars);
            println!("{}", snippets::generate(&resolved, lang));
        }
        "forget" => {
            let ws = find_workspace(o.workspace)?;
            let env = pick_env(&ws, o.env);
            checks::clear_saved(&ws.local_dir(), env.as_deref())?;
            println!(
                "Cleared saved values for {}",
                env.unwrap_or_else(|| "no environment".into())
            );
        }
        "curl" => {
            let ws = find_workspace(o.workspace)?;
            let path = resolve_request_path(&ws, o.rest.first().context("Which request?")?)?;
            let vars = ws.variables_for(Some(&path), pick_env(&ws, o.env).as_deref());
            let (resolved, _) = env::resolve(&ws.load(&path)?, &vars);
            println!("{}", curl::to_curl(&resolved));
        }
        "import" => {
            let ws = find_workspace(o.workspace)?;
            let arg = o.rest.join(" ");
            let as_file = PathBuf::from(arg.trim());
            if o.rest.len() == 1 && as_file.is_file() {
                let imported = import::parse_file(&as_file)?;
                let applied = import::apply(&ws, &imported, o.to.as_deref())?;
                println!(
                    "Imported {} request(s) from a {}{}",
                    applied.files.len(),
                    imported.kind,
                    if applied.files.is_empty() {
                        String::new()
                    } else {
                        format!(" into {}", ws.relative(&applied.folder).display())
                    }
                );
                for e in &applied.environments {
                    println!("Added values to environments/{e}.env");
                }
            } else {
                let mut req = curl::from_curl(&arg)?;
                if let Some(n) = o.name {
                    req.name = n;
                }
                let path = ws.create_request(o.to.as_deref().unwrap_or(Path::new("")), &req)?;
                println!("Saved {}", ws.relative(&path).display());
            }
        }
        "envs" => {
            let ws = find_workspace(o.workspace)?;
            let default = pick_env(&ws, None);
            for e in env::list_environments(&ws.root) {
                println!(
                    "{} {e}",
                    if Some(&e) == default.as_ref() {
                        "*"
                    } else {
                        " "
                    }
                );
            }
        }
        "status" => {
            let ws = find_workspace(o.workspace)?;
            if !sync::is_repo(&ws.root) {
                println!("Not shared yet. Run `git init` and add a GitHub remote, or use the Team tab in the app.");
                return Ok(ExitCode::SUCCESS);
            }
            let _ = sync::fetch(&ws.root);
            let st = sync::status(&ws.root);
            println!(
                "{}  ({})",
                st.summary(),
                st.branch.clone().unwrap_or_default()
            );
            for c in &st.changes {
                println!("  {} {}", color("33", &c.state), c.path);
            }
            for c in sync::incoming(&ws.root) {
                println!(
                    "  {} {} {}: {}",
                    color("36", "new"),
                    c.author,
                    color("2", &c.when),
                    c.subject
                );
            }
        }
        "sync" => {
            let ws = find_workspace(o.workspace)?;
            let out = sync::sync(&ws.root, o.message.as_deref().unwrap_or(""))?;
            for c in &out.pulled {
                println!(
                    "Got {} from {}: {}",
                    c.files.join(", "),
                    c.author,
                    c.subject
                );
            }
            println!(
                "{}",
                match (out.committed, out.pushed) {
                    (_, true) => "Shared with your team.",
                    (true, false) => "Committed. Add a remote to share it.",
                    _ => "Already up to date.",
                }
            );
        }
        other => bail!("Unknown command `{other}`. Run `rico --help`."),
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{} {e:#}", color("31", "error:"));
            ExitCode::from(2)
        }
    }
}
