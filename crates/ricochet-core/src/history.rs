//! Local history of sent requests, kept in `.ricochet/history.jsonl` (git-ignored).

use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub at: String,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub elapsed_ms: Option<u128>,
    pub error: Option<String>,
    /// The request file, relative to the workspace root, when it was a saved request.
    pub file: Option<String>,
}

const FILE: &str = "history.jsonl";
const KEEP: usize = 500;

pub fn append(local_dir: &Path, entry: &Entry) -> std::io::Result<()> {
    std::fs::create_dir_all(local_dir)?;
    let path = local_dir.join(FILE);
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;
    writeln!(f, "{}", serde_json::to_string(entry).unwrap_or_default())?;
    drop(f);
    // Trim now and then so the file stays small.
    let all = load(local_dir, usize::MAX);
    if all.len() > KEEP * 2 {
        let keep: Vec<String> = all
            .iter()
            .rev()
            .take(KEEP)
            .rev()
            .filter_map(|e| serde_json::to_string(e).ok())
            .collect();
        std::fs::write(&path, keep.join("\n") + "\n")?;
    }
    Ok(())
}

/// Up to `limit` entries, newest last.
pub fn load(local_dir: &Path, limit: usize) -> Vec<Entry> {
    let text = std::fs::read_to_string(local_dir.join(FILE)).unwrap_or_default();
    let all: Vec<Entry> = text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let skip = all.len().saturating_sub(limit);
    all.into_iter().skip(skip).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_and_load() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..3 {
            append(
                d.path(),
                &Entry {
                    at: i.to_string(),
                    method: "GET".into(),
                    url: "u".into(),
                    status: Some(200),
                    elapsed_ms: Some(1),
                    error: None,
                    file: None,
                },
            )
            .unwrap();
        }
        let l = load(d.path(), 2);
        assert_eq!(l.len(), 2);
        assert_eq!(l[1].at, "2");
    }
}
