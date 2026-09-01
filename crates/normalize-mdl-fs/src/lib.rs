//! MDL-style filesystem-tree encoder, built on [`normalize_mdl_core`].
//!
//! Same generic core as the AST encoders in `normalize-mdl-ast`, but the
//! tree here is the directory/file layout itself, not code. Flags
//! directories whose *shape* (what mix of file types and subdirectories they
//! contain) is unusual relative to what similarly-placed directories in the
//! same project normally look like -- unusual nesting, an outlier file mix,
//! a directory that doesn't fit the project's own conventions.
//!
//! Unlike the AST encoders, there's no "named node" filtering step here --
//! that concern (grammar bookkeeping vs. real structure) is AST-specific.
//! Every directory entry is real structure for this encoder.
//!
//! # Model
//!
//! - `symbol` = a directory's own generalized layout signature: the
//!   multiset of its immediate children, each generalized to `dir` or
//!   `file(.ext)` (filenames are *not* part of the signature -- only shape).
//! - `context` = the *parent* directory's own signature, at a bounded depth
//!   bucket. This mirrors the AST top-down encoder's "position determines
//!   what's expected" framing: a directory's expected layout depends on
//!   what kind of directory contains it.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use normalize_mdl_core::{Model, Observation};

/// Cap on how deep the parent-signature context distinguishes directories.
/// Beyond this, depth alone stops being a meaningful discriminator and just
/// fragments the model into too many near-singleton contexts.
const MAX_DEPTH_BUCKET: usize = 6;

/// Generalize one child entry to a shape token: `"dir"` for directories,
/// `"file(.ext)"` for files (or `"file(noext)"` with no extension).
fn generalize_name(path: &Path, is_dir: bool) -> String {
    if is_dir {
        "dir".to_string()
    } else {
        match path.extension().and_then(|e| e.to_str()) {
            Some(ext) => format!("file(.{ext})"),
            None => "file(noext)".to_string(),
        }
    }
}

/// Canonical signature for a directory's children: a sorted, deduplicated
/// `"token x count"` string, so two directories with the same mix (in any
/// order) get the same signature.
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

/// One directory's observation: its own signature, its parent's signature
/// (context), and its depth.
pub struct DirObservation {
    pub path: PathBuf,
    pub depth: usize,
    pub own_signature: String,
    pub parent_signature: String,
}

/// Walk `root` (gitignore-aware -- respects `.gitignore`, skips `.git` and
/// other hidden entries, same convention as the AST encoder's directory
/// walk) and build one [`DirObservation`] per directory that has a parent
/// also inside `root` (the root directory itself has no parent to compare
/// against, so it's excluded).
pub fn collect_observations(root: &Path) -> Vec<DirObservation> {
    // First pass: group every entry by its parent directory.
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
            .push(generalize_name(&path, is_dir));
        if is_dir {
            depth_of.insert(path.clone(), entry.depth());
        }
    }

    // Second pass: for every directory we saw children for, compute its own
    // signature; then for every directory *of* those, look up its parent's
    // signature to use as context.
    let own_signature_of: HashMap<PathBuf, String> = children_of
        .iter()
        .map(|(dir, children)| (dir.clone(), signature(children)))
        .collect();

    let mut observations = Vec::new();
    for (dir, own_sig) in &own_signature_of {
        let Some(parent) = dir.parent() else { continue };
        let Some(parent_sig) = own_signature_of.get(parent) else {
            continue;
        };
        let depth = depth_of
            .get(dir)
            .copied()
            .unwrap_or(0)
            .min(MAX_DEPTH_BUCKET);
        observations.push(DirObservation {
            path: dir.clone(),
            depth,
            own_signature: own_sig.clone(),
            parent_signature: parent_sig.clone(),
        });
    }
    observations
}

/// `(depth_bucket, parent_signature)`.
pub type Context = (usize, String);

/// A directory scored for how unusual its own layout is, given what layout
/// is typical for directories in the same position (same depth bucket,
/// under a parent with the same signature).
pub struct LayoutAnomaly {
    pub path: PathBuf,
    pub own_signature: String,
    pub parent_signature: String,
    pub bits: f64,
    pub expected_bits: f64,
}

impl LayoutAnomaly {
    pub fn residual(&self) -> f64 {
        self.bits - self.expected_bits
    }
}

/// Score every directory in `root` against a corpus-wide model built from
/// the whole tree, sorted by residual bits descending (most structurally
/// inconsistent directory first).
pub fn find_layout_anomalies(root: &Path) -> Vec<LayoutAnomaly> {
    let observations = collect_observations(root);

    let core_observations: Vec<Observation<Context, String, usize>> = observations
        .iter()
        .enumerate()
        .map(|(i, o)| {
            Observation::new(
                i,
                (o.depth, o.parent_signature.clone()),
                o.own_signature.clone(),
            )
        })
        .collect();

    let mut model: Model<Context, String> = Model::new();
    for obs in &core_observations {
        model.observe(obs.context.clone(), obs.symbol.clone());
    }
    model.finalize();

    let costs = normalize_mdl_core::score(&model, &core_observations);

    let mut result: Vec<LayoutAnomaly> = costs
        .into_iter()
        .map(|cost| {
            let obs = &observations[cost.id];
            LayoutAnomaly {
                path: obs.path.clone(),
                own_signature: obs.own_signature.clone(),
                parent_signature: obs.parent_signature.clone(),
                bits: cost.bits,
                expected_bits: cost.expected_bits,
            }
        })
        .collect();

    result.sort_by(|a, b| b.residual().total_cmp(&a.residual()));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_a_directory_whose_layout_differs_from_its_siblings() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        // Three "normal" module dirs: each has a mod.rs and a test.rs.
        for name in ["mod_a", "mod_b", "mod_c"] {
            let d = root.join(name);
            std::fs::create_dir(&d).unwrap();
            std::fs::write(d.join("mod.rs"), "").unwrap();
            std::fs::write(d.join("test.rs"), "").unwrap();
        }
        // One outlier: a module dir with a completely different mix.
        let outlier = root.join("mod_weird");
        std::fs::create_dir(&outlier).unwrap();
        std::fs::write(outlier.join("data.json"), "").unwrap();
        std::fs::write(outlier.join("data.yaml"), "").unwrap();
        std::fs::create_dir(outlier.join("nested")).unwrap();

        let anomalies = find_layout_anomalies(root);
        assert!(!anomalies.is_empty());
        let top = anomalies.first().unwrap();
        assert_eq!(
            top.path, outlier,
            "expected the outlier directory to rank first, got {:?}",
            top.path
        );
    }

    #[test]
    fn uniform_tree_has_low_residuals_everywhere() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for name in ["a", "b", "c", "d"] {
            let d = root.join(name);
            std::fs::create_dir(&d).unwrap();
            std::fs::write(d.join("x.rs"), "").unwrap();
        }
        let anomalies = find_layout_anomalies(root);
        for a in &anomalies {
            assert!(
                a.residual().abs() < 1.0,
                "unexpected residual {:?}",
                a.residual()
            );
        }
    }
}
