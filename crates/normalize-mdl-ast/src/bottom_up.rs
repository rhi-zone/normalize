//! Bottom-up subtree-shape encoder: finds structural duplication.
//!
//! Each named subtree (tree-sitter's `is_named()`, so punctuation/operator
//! bookkeeping nodes are excluded -- see `docs/design/
//! ast-compressibility-study.md` finding 3: punctuation ate 39% of surprise
//! in the unfiltered measurement and it's a grammar artifact, not real
//! structure) gets a hash of its *shape* -- node kinds only, no leaf text --
//! computed leaves-up, so two subtrees with the same shape hash identically
//! no matter where they sit in the tree or what identifiers/literals they
//! contain.
//!
//! The shape hash is the `symbol`; the file's language grammar is the
//! `context` (per-language baseline -- see finding 5, shape-reuse rates
//! differ by an order of magnitude between e.g. HTML and Rust). A shape that
//! recurs often costs few bits per occurrence under the corpus model; the
//! total bits spent across all its occurrences is a real measure of how much
//! of the corpus's encoding budget that repeated pattern consumes -- i.e.
//! how much a shared abstraction for it would save.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;

use normalize_mdl_core::{Model, Observation};
use tree_sitter::Node;

use crate::extract::{Location, ParsedFile};

/// Only report/observe subtrees with at least this many named descendant
/// nodes (inclusive of the subtree root). Below this, shape hashes are
/// dominated by trivial single-token subtrees that duplicate constantly and
/// carry no interesting signal.
pub const MIN_SUBTREE_NODES: usize = 4;

/// A subtree shape's hash and the number of named nodes it covers.
struct ShapeHash {
    hash: u64,
    size: usize,
}

/// Recursively hash a subtree's *shape*: every named node's `kind()`, in
/// tree order, ignoring all leaf text.
fn hash_shape(node: Node) -> ShapeHash {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut count = 0usize;
    hash_shape_into(node, &mut hasher, &mut count);
    ShapeHash {
        hash: hasher.finish(),
        size: count,
    }
}

fn hash_shape_into(node: Node, hasher: &mut impl Hasher, count: &mut usize) {
    node.kind().hash(hasher);
    *count += 1;
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        hash_shape_into(child, hasher, count);
    }
}

/// One subtree observation: its shape hash/size, plus where it came from.
pub struct SubtreeObservation {
    pub location: Location,
    pub grammar: &'static str,
    pub hash: u64,
    pub size: usize,
}

/// Walk every named node in `file` and record subtree-shape observations for
/// every node whose subtree has at least [`MIN_SUBTREE_NODES`] named nodes.
pub fn collect_observations(file: &ParsedFile) -> Vec<SubtreeObservation> {
    let mut out = Vec::new();
    collect_observations_into(file.tree.root_node(), &file.path, file.grammar, &mut out);
    out
}

/// `node` is always named here: entry points are the tree root and
/// `named_children()` of an already-named node, so unnamed (punctuation)
/// nodes are never walked into or hashed -- matches finding 3 (punctuation
/// is grammar bookkeeping, not structure).
fn collect_observations_into(
    node: Node,
    path: &Path,
    grammar: &'static str,
    out: &mut Vec<SubtreeObservation>,
) {
    let ShapeHash { hash, size } = hash_shape(node);
    if size >= MIN_SUBTREE_NODES {
        out.push(SubtreeObservation {
            location: Location::from_node(path, &node),
            grammar,
            hash,
            size,
        });
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_observations_into(child, path, grammar, out);
    }
}

/// A group of subtrees sharing the same shape (within one language), with at
/// least one repeat -- i.e. a real duplication candidate.
pub struct DuplicateGroup {
    pub grammar: &'static str,
    pub hash: u64,
    /// Named-node count of one occurrence (all occurrences share this by
    /// construction -- same shape hash implies same node count).
    pub size: usize,
    pub occurrences: Vec<Location>,
    /// Bits to encode one occurrence of this shape under the corpus model
    /// (identical for every occurrence -- the model only sees the pair
    /// `(grammar, hash)`, not which occurrence it is).
    pub bits_per_occurrence: f64,
    /// `occurrences.len() as f64 * bits_per_occurrence` -- total bits this
    /// repeated shape consumes across the whole corpus. Ranking on this
    /// answers "which repeated pattern, if factored into a shared
    /// abstraction, would save the corpus the most encoding cost."
    pub total_bits: f64,
    /// `(occurrences.len() - 1) * size` -- node count that could be removed
    /// by deduplicating every occurrence but one. A more intuitive
    /// "how much duplicate code is this" number alongside `total_bits`.
    pub redundant_node_volume: usize,
}

/// Score every file's subtree shapes against a corpus-wide (per-language)
/// model built from all of `files`, then group into duplicate candidates
/// (shapes occurring 2+ times), sorted by `total_bits` descending.
pub fn find_duplicate_shapes(files: &[ParsedFile]) -> Vec<DuplicateGroup> {
    let observations: Vec<_> = files.iter().flat_map(collect_observations).collect();

    let core_observations: Vec<Observation<&'static str, u64, usize>> = observations
        .iter()
        .enumerate()
        .map(|(i, o)| Observation::new(i, o.grammar, o.hash))
        .collect();

    let mut model: Model<&'static str, u64> = Model::new();
    for obs in &core_observations {
        model.observe(obs.context, obs.symbol);
    }
    model.finalize();

    let mut groups: HashMap<(&'static str, u64), Vec<usize>> = HashMap::new();
    for (i, obs) in observations.iter().enumerate() {
        groups.entry((obs.grammar, obs.hash)).or_default().push(i);
    }

    let mut result: Vec<DuplicateGroup> = groups
        .into_iter()
        .filter(|(_, idxs)| idxs.len() >= 2)
        .map(|((grammar, hash), idxs)| {
            let bits_per_occurrence = model.bits(&grammar, &hash);
            let size = observations[idxs[0]].size;
            let occurrences: Vec<Location> = idxs
                .iter()
                .map(|&i| observations[i].location.clone())
                .collect();
            let total_bits = occurrences.len() as f64 * bits_per_occurrence;
            let redundant_node_volume = (occurrences.len() - 1) * size;
            DuplicateGroup {
                grammar,
                hash,
                size,
                occurrences,
                bits_per_occurrence,
                total_bits,
                redundant_node_volume,
            }
        })
        .collect();

    result.sort_by(|a, b| b.total_bits.total_cmp(&a.total_bits));
    result
}
