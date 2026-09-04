//! Observations from directory layout. Key: `fs`, the directory's depth
//! (capped), and its parent's layout. Value: the directory's own layout,
//! where a layout is the multiset of its children generalized to `dir` or
//! `file(.ext)` (no names). A directory whose mix of contents is unlike
//! its siblings-in-position is a minority.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use normalize_surprisal::Observation;

use super::Obs;

/// Beyond this depth, depth stops discriminating and only fragments groups.
const MAX_DEPTH: usize = 6;

fn generalize(path: &Path, is_dir: bool) -> String {
    if is_dir {
        "dir".to_string()
    } else {
        match path.extension().and_then(|e| e.to_str()) {
            Some(ext) => format!("file(.{ext})"),
            None => "file(noext)".to_string(),
        }
    }
}

fn signature(children: &[String]) -> String {
    let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
    for c in children {
        *counts.entry(c.as_str()).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .map(|(k, v)| format!("{k}x{v}"))
        .collect::<Vec<_>>()
        .join(",")
}

pub fn layout(root: &Path) -> Result<Vec<Obs>, String> {
    if !root.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }
    let mut children_of: HashMap<PathBuf, Vec<String>> = HashMap::new();
    let mut depth_of: HashMap<PathBuf, usize> = HashMap::new();
    depth_of.insert(root.to_path_buf(), 0);

    for entry in ignore::WalkBuilder::new(root)
        .build()
        .filter_map(Result::ok)
    {
        if entry.depth() == 0 {
            continue;
        }
        let path = entry.path().to_path_buf();
        let is_dir = entry.file_type().is_some_and(|t| t.is_dir());
        let Some(parent) = path.parent() else {
            continue;
        };
        children_of
            .entry(parent.to_path_buf())
            .or_default()
            .push(generalize(&path, is_dir));
        if is_dir {
            depth_of.insert(path.clone(), entry.depth());
        }
    }

    let own: HashMap<PathBuf, String> = children_of
        .iter()
        .map(|(dir, children)| (dir.clone(), signature(children)))
        .collect();

    let mut out = Vec::new();
    let mut dirs: Vec<&PathBuf> = own.keys().collect();
    dirs.sort();
    for dir in dirs {
        let Some(parent) = dir.parent() else { continue };
        let Some(parent_sig) = own.get(parent) else {
            continue;
        };
        let depth = depth_of.get(dir).copied().unwrap_or(0).min(MAX_DEPTH);
        out.push(Observation::new(
            dir.display().to_string(),
            vec!["fs".to_string(), depth.to_string(), parent_sig.clone()],
            own[dir].clone(),
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_directory_unlike_its_siblings_is_a_minority() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a", "b", "c"] {
            let d = dir.path().join(name).join("src");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("lib.rs"), "").unwrap();
            std::fs::write(dir.path().join(name).join("Cargo.toml"), "").unwrap();
        }
        let odd = dir.path().join("d");
        std::fs::create_dir_all(&odd).unwrap();
        std::fs::write(odd.join("notes.txt"), "").unwrap();

        let groups = normalize_surprisal::report(&layout(dir.path()).unwrap());
        let top_level = groups
            .iter()
            .find(|g| g.context[1] == "1")
            .expect("a depth-1 group");
        assert_eq!(top_level.total, 4);
        assert_eq!(top_level.values[0].count, 3);
        assert_eq!(top_level.values[1].count, 1);
        assert!(top_level.values[1].sites[0].ends_with("/d"));
    }
}
