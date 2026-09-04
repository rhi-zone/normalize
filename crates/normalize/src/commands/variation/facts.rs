//! Observations someone else produced, one JSON object per line:
//! `{"key": ["...", "..."], "value": "...", "site": "..."}`. This is the
//! command taking its input as data: whatever produced the lines is not
//! this command's concern.

use std::io::BufRead;
use std::path::Path;

use normalize_surprisal::Observation;
use serde::Deserialize;

use super::Obs;

#[derive(Deserialize)]
struct Line {
    key: Vec<String>,
    value: String,
    site: String,
}

pub fn read(file: &Path) -> Result<Vec<Obs>, String> {
    let f = std::fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut out = Vec::new();
    for (n, line) in std::io::BufReader::new(f).lines().enumerate() {
        let line = line.map_err(|e| format!("{}:{}: {e}", file.display(), n + 1))?;
        if line.trim().is_empty() {
            continue;
        }
        let parsed: Line = serde_json::from_str(&line)
            .map_err(|e| format!("{}:{}: {e}", file.display(), n + 1))?;
        out.push(Observation::new(parsed.site, parsed.key, parsed.value));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_jsonl_and_skips_blank_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("facts.jsonl");
        std::fs::write(
            &path,
            "{\"key\":[\"k\",\"a\"],\"value\":\"x\",\"site\":\"s1\"}\n\n{\"key\":[\"k\",\"a\"],\"value\":\"y\",\"site\":\"s2\"}\n",
        )
        .unwrap();
        let obs = read(&path).unwrap();
        assert_eq!(obs.len(), 2);
        let groups = normalize_surprisal::report(&obs);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].total, 2);
    }
}
