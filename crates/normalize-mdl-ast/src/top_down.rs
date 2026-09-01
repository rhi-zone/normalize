//! Top-down positional encoder: finds convention/positional violations.
//!
//! Different failure class from [`crate::bottom_up`]: this doesn't care
//! whether a shape recurs anywhere else in the corpus, only whether *this
//! kind of node* is expected *in this position*. The context is the parent
//! node's kind; the symbol is the node's own kind. Per `docs/design/
//! ast-compressibility-study.md` finding 2, parent-type conditioning alone
//! removes 57% of structural entropy in the study corpus, so a plain
//! (parent-kind -> child-kind) order-1 model is already most of the way to
//! the achievable structural regularity -- deeper ancestor chains or field
//! names are a possible future refinement, not required for this to work.
//!
//! Like the bottom-up encoder, only named nodes are observed (punctuation/
//! operator nodes are grammar bookkeeping, not decisions -- finding 3), and
//! the model is partitioned per-language (finding 5).

use std::path::Path;

use normalize_mdl_core::{Cost, Model, Observation};
use tree_sitter::Node;

use crate::extract::{Location, ParsedFile};

/// `(grammar, parent_kind)`. The root node's parent is the sentinel
/// `"<root>"` kind.
pub type Context = (&'static str, &'static str);

const ROOT_PARENT_KIND: &str = "<root>";

pub struct PositionObservation {
    pub location: Location,
    pub context: Context,
    pub symbol: &'static str,
}

/// Walk every named node in `file`, recording `(parent_kind -> node_kind)`
/// observations.
pub fn collect_observations(file: &ParsedFile) -> Vec<PositionObservation> {
    let mut out = Vec::new();
    collect_observations_into(
        file.tree.root_node(),
        &file.path,
        file.grammar,
        ROOT_PARENT_KIND,
        &mut out,
    );
    out
}

/// `node` is always named here: the only entry points are the tree root and
/// `named_children()` of an already-named node, so an unnamed (punctuation/
/// operator) node never reaches this function -- it's simply not walked
/// into, matching finding 3 (punctuation is grammar bookkeeping, not a
/// decision).
fn collect_observations_into(
    node: Node,
    path: &Path,
    grammar: &'static str,
    parent_kind: &'static str,
    out: &mut Vec<PositionObservation>,
) {
    out.push(PositionObservation {
        location: Location::from_node(path, &node),
        context: (grammar, parent_kind),
        symbol: node.kind(),
    });
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_observations_into(child, path, grammar, node.kind(), out);
    }
}

/// A single node scored for how unexpected its kind is given its position
/// (parent kind), relative to every other node in the same position across
/// the corpus.
pub struct PositionalAnomaly {
    pub location: Location,
    pub parent_kind: &'static str,
    pub node_kind: &'static str,
    pub bits: f64,
    pub expected_bits: f64,
}

impl PositionalAnomaly {
    /// `bits - expected_bits`. Positive = this node's kind is rarer than
    /// what's typical in this position; sort descending to rank anomalies.
    pub fn residual(&self) -> f64 {
        self.bits - self.expected_bits
    }
}

/// Score every named node in `files` against a corpus-wide
/// (grammar, parent_kind) -> node_kind model, sorted by residual bits
/// descending (most positionally unexpected first).
pub fn find_positional_anomalies(files: &[ParsedFile]) -> Vec<PositionalAnomaly> {
    let observations: Vec<_> = files.iter().flat_map(collect_observations).collect();

    let core_observations: Vec<Observation<Context, &'static str, usize>> = observations
        .iter()
        .enumerate()
        .map(|(i, o)| Observation::new(i, o.context, o.symbol))
        .collect();

    let mut model: Model<Context, &'static str> = Model::new();
    for obs in &core_observations {
        model.observe(obs.context, obs.symbol);
    }
    model.finalize();

    let costs: Vec<Cost<usize>> = normalize_mdl_core::score(&model, &core_observations);

    let mut result: Vec<PositionalAnomaly> = costs
        .into_iter()
        .map(|cost| {
            let obs = &observations[cost.id];
            PositionalAnomaly {
                location: obs.location.clone(),
                parent_kind: obs.context.1,
                node_kind: obs.symbol,
                bits: cost.bits,
                expected_bits: cost.expected_bits,
            }
        })
        .collect();

    result.sort_by(|a, b| b.residual().total_cmp(&a.residual()));
    result
}
