//! Send a list of requests in order, checking each response and passing saved
//! values on to the next request. Used by the app's folder runner and `rico run`.

use std::path::{Path, PathBuf};

use crate::checks::{self, CheckResult};
use crate::exec::{self, SendOptions};
use crate::model::Response;
use crate::workspace::Workspace;

#[derive(Clone, Debug)]
pub struct RunItem {
    pub path: PathBuf,
    pub name: String,
    pub method: String,
    pub response: Option<Response>,
    pub error: Option<String>,
    pub checks: Vec<CheckResult>,
    /// Values saved for later requests, and any that couldn't be read.
    pub saved: Vec<(String, Result<String, String>)>,
}

impl RunItem {
    /// Passed when it got a response and every check passed. A request with no
    /// checks passes on any status below 400.
    pub fn passed(&self) -> bool {
        match (&self.response, &self.error) {
            (_, Some(_)) | (None, _) => false,
            (Some(r), None) => {
                if self.checks.is_empty() {
                    r.status < 400
                } else {
                    self.checks.iter().all(|c| c.passed)
                }
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RunSummary {
    pub items: Vec<RunItem>,
}

impl RunSummary {
    pub fn passed(&self) -> usize {
        self.items.iter().filter(|i| i.passed()).count()
    }
    pub fn failed(&self) -> usize {
        self.items.len() - self.passed()
    }
    pub fn total_ms(&self) -> u128 {
        self.items
            .iter()
            .filter_map(|i| i.response.as_ref())
            .map(|r| r.elapsed_ms)
            .sum()
    }
}

/// Send one saved request: fill in variables, send, run its checks, and save its `@set` values.
pub fn run_one(ws: &Workspace, path: &Path, env: Option<&str>, opts: &SendOptions) -> RunItem {
    let req = match ws.load(path) {
        Ok(r) => r,
        Err(e) => {
            return RunItem {
                path: path.to_path_buf(),
                name: path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default(),
                method: String::new(),
                response: None,
                error: Some(e.to_string()),
                checks: Vec::new(),
                saved: Vec::new(),
            }
        }
    };
    let vars = ws.variables_for(Some(path), env);
    let mut item = RunItem {
        path: path.to_path_buf(),
        name: req.name.clone(),
        method: req.method.clone(),
        response: None,
        error: None,
        checks: Vec::new(),
        saved: Vec::new(),
    };
    match exec::send(&req, &vars, opts) {
        Ok(resp) => {
            let (resolved, _) = crate::env::resolve(&req, &vars);
            item.checks = checks::evaluate_all(&resolved.expects, &resp);
            item.saved = checks::captures(&req.sets, &resp);
            let ok: Vec<(String, String)> = item
                .saved
                .iter()
                .filter_map(|(k, v)| v.as_ref().ok().map(|v| (k.clone(), v.clone())))
                .collect();
            let _ = checks::store_saved(&ws.local_dir(), env, &ok);
            item.response = Some(resp);
        }
        Err(e) => item.error = Some(e.to_string()),
    }
    item
}

/// Every request under `folder` (the whole workspace if `None`), in sidebar order.
/// `folder` can be relative to the workspace or absolute; an absolute path is compared in the
/// same canonical form as the workspace root (on macOS `/var` is `/private/var`, on Windows `\\?\C:`).
pub fn requests_in(ws: &Workspace, folder: Option<&Path>) -> Vec<PathBuf> {
    let folder = folder.map(|f| {
        if f.is_absolute() {
            f.canonicalize().unwrap_or_else(|_| f.to_path_buf())
        } else {
            ws.root.join(f)
        }
    });
    ws.request_paths()
        .into_iter()
        .filter(|p| folder.as_ref().map(|f| p.starts_with(f)).unwrap_or(true))
        .collect()
}

/// Run requests in order; `on_item` is called after each one (for live progress).
pub fn run(
    ws: &Workspace,
    paths: &[PathBuf],
    env: Option<&str>,
    opts: &SendOptions,
    mut on_item: impl FnMut(&RunItem),
) -> RunSummary {
    let mut summary = RunSummary::default();
    for p in paths {
        let item = run_one(ws, p, env, opts);
        on_item(&item);
        summary.items.push(item);
    }
    summary
}
