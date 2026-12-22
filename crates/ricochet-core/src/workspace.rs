//! A workspace is a folder (usually a Git repo) of `.http` files.
//!
//! ```text
//! my-api/
//!   ricochet.toml            name and sync settings
//!   environments/
//!     dev.env                shared values, committed
//!     dev.local.env          your secrets, git-ignored
//!   users/
//!     list-users.http
//!     create-user.http
//! ```

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::httpfile;
use crate::model::Request;

pub const CONFIG_FILE: &str = "ricochet.toml";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SyncConfig {
    /// Pull teammates' changes automatically when nothing local would conflict.
    pub auto_pull: bool,
    /// Commit and push each save straight away.
    pub auto_push: bool,
    /// How often to check the remote, in seconds.
    pub interval_secs: u64,
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            auto_pull: true,
            auto_push: false,
            interval_secs: 10,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub name: String,
    pub default_environment: Option<String>,
    pub sync: SyncConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            name: "My API".into(),
            default_environment: None,
            sync: SyncConfig::default(),
        }
    }
}

/// A file or folder in the sidebar tree.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Folder {
        name: String,
        path: PathBuf,
        children: Vec<Node>,
    },
    Request {
        name: String,
        method: String,
        path: PathBuf,
    },
}

impl Node {
    pub fn path(&self) -> &Path {
        match self {
            Node::Folder { path, .. } | Node::Request { path, .. } => path,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Workspace {
    pub root: PathBuf,
    pub config: Config,
}

const SKIP_DIRS: &[&str] = &[
    ".git",
    ".ricochet",
    "environments",
    "target",
    "node_modules",
];

impl Workspace {
    /// Open a folder. A folder without `ricochet.toml` still opens; its name comes from the folder.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root: PathBuf = root.into();
        if !root.is_dir() {
            bail!("{} is not a folder", root.display());
        }
        let root = root.canonicalize().unwrap_or(root);
        let config = match std::fs::read_to_string(root.join(CONFIG_FILE)) {
            Ok(t) => toml::from_str(&t).with_context(|| format!("Couldn't read {CONFIG_FILE}"))?,
            Err(_) => Config {
                name: root
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                ..Default::default()
            },
        };
        Ok(Self { root, config })
    }

    /// Make a new workspace with a config, a .gitignore and a few example requests.
    pub fn create(root: impl Into<PathBuf>, name: &str, with_examples: bool) -> Result<Self> {
        let root: PathBuf = root.into();
        std::fs::create_dir_all(root.join("environments"))?;
        let config = Config {
            name: name.to_string(),
            default_environment: Some("dev".into()),
            ..Default::default()
        };
        let ws = Self {
            root: root.canonicalize().unwrap_or(root),
            config,
        };
        ws.save_config()?;
        let gi = ws.root.join(".gitignore");
        if !gi.exists() {
            std::fs::write(&gi, "# Ricochet: your private values and local history stay on your machine\n*.local.env\n.ricochet/\n")?;
        }
        let ga = ws.root.join(".gitattributes");
        if !ga.exists() {
            // Same line endings for everyone, so Windows and Mac teammates don't see whole-file diffs.
            std::fs::write(
                &ga,
                "*.http text eol=lf\n*.rest text eol=lf\n*.env text eol=lf\nricochet.toml text eol=lf\n",
            )?;
        }
        if with_examples {
            ws.write_examples()?;
        }
        Ok(ws)
    }

    fn write_examples(&self) -> Result<()> {
        let envs = self.root.join("environments");
        std::fs::write(envs.join("dev.env"), "baseUrl=https://httpbin.org\n# Put your real token in dev.local.env (git-ignored)\ntoken=CHANGE_ME\n")?;
        std::fs::write(envs.join("dev.local.env"), "token=my-secret-token\n")?;
        std::fs::write(
            envs.join("prod.env"),
            "baseUrl=https://httpbin.org\ntoken=CHANGE_ME\n",
        )?;
        let examples = [
            Request::new("Get my IP", "GET", "{{baseUrl}}/ip")
                .with_header("Accept", "application/json"),
            Request::new(
                "Query params",
                "GET",
                "{{baseUrl}}/get?page=2&search=ricochet",
            ),
            Request::new("Create user", "POST", "{{baseUrl}}/post")
                .with_header("Content-Type", "application/json")
                .with_header("Authorization", "Bearer {{token}}")
                .with_body(
                    "{\n  \"name\": \"Asha\",\n  \"role\": \"admin\",\n  \"id\": \"{{$uuid}}\"\n}",
                ),
            Request::new("Update user", "PUT", "{{baseUrl}}/put")
                .with_header("Content-Type", "application/json")
                .with_body("{\n  \"role\": \"viewer\"\n}"),
            Request::new("Delete user", "DELETE", "{{baseUrl}}/delete"),
            Request::new("Server error", "GET", "{{baseUrl}}/status/503"),
        ];
        for (i, r) in examples.iter().enumerate() {
            let folder = if i < 2 {
                "basics"
            } else if i < 5 {
                "users"
            } else {
                "errors"
            };
            let dir = self.root.join(folder);
            std::fs::create_dir_all(&dir)?;
            std::fs::write(
                dir.join(format!("{}.http", slug(&r.name))),
                httpfile::serialize(r),
            )?;
        }
        Ok(())
    }

    pub fn save_config(&self) -> Result<()> {
        std::fs::write(
            self.root.join(CONFIG_FILE),
            toml::to_string_pretty(&self.config)?,
        )?;
        Ok(())
    }

    /// The sidebar tree: folders first, then requests, each sorted by name.
    pub fn tree(&self) -> Vec<Node> {
        scan(&self.root, true)
    }

    /// Every request path, depth first.
    pub fn request_paths(&self) -> Vec<PathBuf> {
        fn walk(nodes: &[Node], out: &mut Vec<PathBuf>) {
            for n in nodes {
                match n {
                    Node::Folder { children, .. } => walk(children, out),
                    Node::Request { path, .. } => out.push(path.clone()),
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.tree(), &mut out);
        out
    }

    pub fn relative<'a>(&self, path: &'a Path) -> &'a Path {
        path.strip_prefix(&self.root).unwrap_or(path)
    }

    /// Load the first request in a file.
    pub fn load(&self, path: &Path) -> Result<Request> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("Couldn't open {}", path.display()))?;
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        httpfile::parse(&text, &stem)
            .requests
            .into_iter()
            .next()
            .with_context(|| format!("No request in {}", self.relative(path).display()))
    }

    /// `@name = value` variables at the top of a request file. Environments override them.
    pub fn file_variables(&self, path: &Path) -> crate::env::Vars {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        httpfile::parse(&text, "").variables.into_iter().collect()
    }

    /// Variables for a request, later layers winning: its file's `@name = value` lines,
    /// the environment, then values saved from earlier responses (`# @set`).
    pub fn variables_for(&self, path: Option<&Path>, env: Option<&str>) -> crate::env::Vars {
        let mut vars = path.map(|p| self.file_variables(p)).unwrap_or_default();
        vars.extend(crate::env::load_environment(&self.root, env));
        vars.extend(crate::checks::load_saved(&self.local_dir(), env));
        vars
    }

    /// Save a request. In a file that also holds variables or other requests
    /// (as VS Code REST Client files often do), only the first request is replaced
    /// and everything else is kept.
    pub fn save(&self, path: &Path, req: &Request) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let existing = std::fs::read_to_string(path)
            .ok()
            .map(|t| httpfile::parse(&t, ""));
        let text = match existing {
            Some(mut f) if f.requests.len() > 1 || !f.variables.is_empty() => {
                f.requests[0] = req.clone();
                httpfile::serialize_file(&f)
            }
            _ => httpfile::serialize(req),
        };
        std::fs::write(path, text)?;
        Ok(())
    }

    /// Save a request as a new file in `folder` (relative to the root), named after the request.
    pub fn create_request(&self, folder: &Path, req: &Request) -> Result<PathBuf> {
        let dir = if folder.is_absolute() {
            folder.to_path_buf()
        } else {
            self.root.join(folder)
        };
        let path = unique_path(&dir, &slug(&req.name), "http");
        self.save(&path, req)?;
        Ok(path)
    }

    pub fn create_folder(&self, parent: &Path, name: &str) -> Result<PathBuf> {
        let dir = if parent.is_absolute() {
            parent.to_path_buf()
        } else {
            self.root.join(parent)
        };
        let path = unique_path(&dir, &slug(name), "");
        std::fs::create_dir_all(&path)?;
        Ok(path)
    }

    /// Rename the file to match a new request name. Returns the new path.
    pub fn rename_file_for(&self, path: &Path, new_name: &str) -> Result<PathBuf> {
        let dir = path.parent().unwrap_or(&self.root);
        let wanted = dir.join(format!("{}.http", slug(new_name)));
        if wanted == path {
            return Ok(path.to_path_buf());
        }
        let target = unique_path(dir, &slug(new_name), "http");
        std::fs::rename(path, &target)?;
        Ok(target)
    }

    pub fn duplicate(&self, path: &Path) -> Result<PathBuf> {
        let mut req = self.load(path)?;
        req.name = format!("{} copy", req.name);
        self.create_request(path.parent().unwrap_or(&self.root), &req)
    }

    pub fn delete(&self, path: &Path) -> Result<()> {
        if !path.starts_with(&self.root) {
            bail!("That file is outside the workspace");
        }
        if path.is_dir() {
            std::fs::remove_dir_all(path)?;
        } else {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    /// Ricochet's local folder (history, UI state). Git-ignored.
    pub fn local_dir(&self) -> PathBuf {
        self.root.join(".ricochet")
    }
}

fn scan(dir: &Path, top: bool) -> Vec<Node> {
    let mut folders = Vec::new();
    let mut requests = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') && name != ".github" {
            continue;
        }
        if path.is_dir() {
            if top && SKIP_DIRS.contains(&name.as_str()) || SKIP_DIRS[..2].contains(&name.as_str())
            {
                continue;
            }
            let children = scan(&path, false);
            folders.push(Node::Folder {
                name,
                path,
                children,
            });
        } else if path
            .extension()
            .map(|e| e == "http" || e == "rest")
            .unwrap_or(false)
        {
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            let (title, method) = std::fs::read_to_string(&path)
                .ok()
                .and_then(|t| httpfile::parse(&t, &stem).requests.into_iter().next())
                .map(|r| (r.name, r.method))
                .unwrap_or((stem, "GET".into()));
            requests.push(Node::Request {
                name: title,
                method,
                path,
            });
        }
    }
    folders.sort_by_key(|n| match n {
        Node::Folder { name, .. } => name.to_lowercase(),
        _ => String::new(),
    });
    requests.sort_by_key(|n| match n {
        Node::Request { name, .. } => name.to_lowercase(),
        _ => String::new(),
    });
    folders.extend(requests);
    folders
}

/// A file-name-safe version of a request or folder name.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "request".into()
    } else {
        out
    }
}

fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let make = |s: &str| {
        if ext.is_empty() {
            dir.join(s)
        } else {
            dir.join(format!("{s}.{ext}"))
        }
    };
    let mut p = make(stem);
    let mut n = 2;
    while p.exists() {
        p = make(&format!("{stem}-{n}"));
        n += 1;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_and_scan() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::create(dir.path().join("api"), "Pet API", true).unwrap();
        let ws = Workspace::open(&ws.root).unwrap();
        assert_eq!(ws.config.name, "Pet API");
        let tree = ws.tree();
        let names: Vec<_> = tree
            .iter()
            .map(|n| match n {
                Node::Folder { name, .. } => name.clone(),
                Node::Request { name, .. } => name.clone(),
            })
            .collect();
        assert_eq!(names, vec!["basics", "errors", "users"]);
        assert_eq!(ws.request_paths().len(), 6);
        let p = ws.request_paths()[0].clone();
        let req = ws.load(&p).unwrap();
        assert_eq!(req.name, "Get my IP");
    }

    #[test]
    fn saving_keeps_other_requests_and_variables() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::create(dir.path(), "x", false).unwrap();
        let p = dir.path().join("multi.http");
        std::fs::write(
            &p,
            "@host = http://h\n\n### First\nGET {{host}}/1\n\n### Second\nGET {{host}}/2\n",
        )
        .unwrap();
        let mut r = ws.load(&p).unwrap();
        r.url = "{{host}}/one".into();
        ws.save(&p, &r).unwrap();
        let f = httpfile::parse(&std::fs::read_to_string(&p).unwrap(), "m");
        assert_eq!(f.variables.len(), 1);
        assert_eq!(f.requests.len(), 2);
        assert_eq!(f.requests[0].url, "{{host}}/one");
        assert_eq!(f.requests[1].url, "{{host}}/2");
    }

    #[test]
    fn file_variables_are_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::create(dir.path(), "x", true).unwrap();
        let p = dir.path().join("vars.http");
        std::fs::write(
            &p,
            "@baseUrl = http://file\n@only = here\n\nGET {{baseUrl}}/{{only}}\n",
        )
        .unwrap();
        let v = ws.variables_for(Some(&p), Some("dev"));
        assert_eq!(v["only"], "here");
        assert_eq!(v["baseUrl"], "https://httpbin.org");
        assert_eq!(ws.variables_for(Some(&p), None)["baseUrl"], "http://file");
    }

    #[test]
    fn create_rename_duplicate_delete() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::create(dir.path(), "x", false).unwrap();
        let p = ws
            .create_request(
                Path::new("orders"),
                &Request::new("List orders!", "GET", "/o"),
            )
            .unwrap();
        assert!(p.ends_with("orders/list-orders.http"));
        let p2 = ws
            .create_request(
                Path::new("orders"),
                &Request::new("List orders", "GET", "/o"),
            )
            .unwrap();
        assert!(p2.ends_with("orders/list-orders-2.http"));
        let p3 = ws.rename_file_for(&p2, "All orders").unwrap();
        assert!(p3.ends_with("orders/all-orders.http"));
        let d = ws.duplicate(&p3).unwrap();
        assert_eq!(ws.load(&d).unwrap().name, "List orders copy");
        ws.delete(&d).unwrap();
        assert_eq!(ws.request_paths().len(), 2);
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("  Get  user / by ID "), "get-user-by-id");
        assert_eq!(slug("!!!"), "request");
    }
}
