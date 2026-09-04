//! Surprisal over grouped observations.
//!
//! This crate doesn't know what its input is about. It doesn't parse code,
//! doesn't walk filesystems, doesn't know about tree-sitter or `Path`. It
//! knows one thing: given observations of the form `(context, symbol)`,
//! count how often each symbol appears in each context and cost a symbol at
//! `-log2` of its share of its context. That number is the symbol's
//! surprisal (its self-information) under the corpus's own frequencies.
//! (This is not minimum description length: nothing here compares models or
//! charges for a model's own length. It is the code length of the data
//! under the corpus's empirical distribution, and nothing more.)
//!
//! The corpus is its own reference (no external spec, no hand-authored
//! rules). A site is "unusual" when it costs many bits relative to what the
//! corpus itself does elsewhere in the same context -- i.e. relative to what
//! the corpus itself says is normal for that
//! context.
//!
//! Callers own the meaning of `context` and `symbol`:
//! - a bottom-up AST encoder might use `symbol` = a normalized subtree hash,
//!   `context` = language (so identical subtree shapes anywhere in the
//!   corpus get the same code, independent of where they sit in the tree).
//! - a top-down AST encoder might use `symbol` = a node's `kind()`,
//!   `context` = its parent's `kind()` (so a node's expected shape depends
//!   on where it sits, not on what else looks like it).
//! - a filesystem encoder might use `symbol` = a generalized directory
//!   layout signature, `context` = the parent directory's own signature.
//!
//! # Two-pass usage
//!
//! 1. `observe()` every node in the corpus (this *is* the model -- there is
//!    no separate training corpus, the codebase trains on itself).
//! 2. call `finalize()` once, then `bits()`/`expected_bits()` per node.
//!
//! Observing after finalizing (or merging) invalidates the derived counts;
//! call `finalize()` again before scoring.

use std::collections::HashMap;
use std::hash::Hash;

pub mod report;
pub use report::{GroupReport, ValueReport, report};

/// A corpus-derived frequency model over `(context, symbol)` observations.
///
/// Uses Laplace (add-one) smoothing, so a symbol that never occurred in a
/// given context (but the context itself is known) doesn't cost infinite
/// bits -- it costs roughly `log2(context_alphabet_size)` bits, the same as
/// "one of the symbols we've never seen here before."
#[derive(Debug, Clone)]
pub struct Model<C, S>
where
    C: Eq + Hash + Clone,
    S: Eq + Hash + Clone,
{
    counts: HashMap<(C, S), u64>,
    // Derived by `finalize()`. Stale until finalize() is called again after
    // any observe()/merge().
    context_totals: HashMap<C, u64>,
    context_alphabet: HashMap<C, u64>,
    context_symbols: HashMap<C, Vec<S>>,
    finalized: bool,
}

impl<C, S> Default for Model<C, S>
where
    C: Eq + Hash + Clone,
    S: Eq + Hash + Clone,
{
    fn default() -> Self {
        Self {
            counts: HashMap::new(),
            context_totals: HashMap::new(),
            context_alphabet: HashMap::new(),
            context_symbols: HashMap::new(),
            finalized: true, // an empty model is trivially finalized
        }
    }
}

impl<C, S> Model<C, S>
where
    C: Eq + Hash + Clone,
    S: Eq + Hash + Clone,
{
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one occurrence of `symbol` in `context`. Call this once per
    /// node in the corpus before scoring anything.
    pub fn observe(&mut self, context: C, symbol: S) {
        *self.counts.entry((context, symbol)).or_insert(0) += 1;
        self.finalized = false;
    }

    /// Fold another model's observations into this one (e.g. per-file or
    /// per-shard partial models built in parallel, then combined). Cheaper
    /// than re-observing every node serially.
    pub fn merge(&mut self, other: Model<C, S>) {
        for (key, count) in other.counts {
            *self.counts.entry(key).or_insert(0) += count;
        }
        self.finalized = false;
    }

    /// Recompute per-context totals/alphabet/symbol lists from `counts`.
    /// Must be called (once, after all `observe`/`merge` calls) before
    /// `bits()` or `expected_bits()`.
    pub fn finalize(&mut self) {
        self.context_totals.clear();
        self.context_alphabet.clear();
        self.context_symbols.clear();
        for (context, symbol) in self.counts.keys() {
            let count = self.counts[&(context.clone(), symbol.clone())];
            *self.context_totals.entry(context.clone()).or_insert(0) += count;
            self.context_alphabet
                .entry(context.clone())
                .and_modify(|n| *n += 1)
                .or_insert(1);
            self.context_symbols
                .entry(context.clone())
                .or_default()
                .push(symbol.clone());
        }
        self.finalized = true;
    }

    fn laplace_p(&self, context: &C, symbol: &S) -> f64 {
        let total = self.context_totals.get(context).copied().unwrap_or(0) as f64;
        // A context we've never observed at all still needs an alphabet of
        // at least 1 for the smoothing math below, or an unmodeled context
        // would come out costing 0 bits (free) instead of "we know nothing,
        // treat it as a coin flip."
        let alphabet = self
            .context_alphabet
            .get(context)
            .copied()
            .unwrap_or(0)
            .max(1) as f64;
        let count = self
            .counts
            .get(&(context.clone(), symbol.clone()))
            .copied()
            .unwrap_or(0) as f64;
        // +1 smoothing in the numerator; +alphabet+1 in the denominator so
        // probabilities over the observed alphabet (plus one held-out slot
        // for "something we've never seen in this context") sum to <= 1.
        (count + 1.0) / (total + alphabet + 1.0)
    }

    /// Ideal code length in bits for `symbol` given `context`, i.e.
    /// `-log2(p(symbol | context))` under this model's smoothed empirical
    /// distribution. Never observing a context at all costs
    /// `-log2(1/2) = 1` bit -- an unmodeled context is treated as a coin
    /// flip, not free.
    ///
    /// Panics (debug only) if `finalize()` hasn't been called since the last
    /// mutation.
    pub fn bits(&self, context: &C, symbol: &S) -> f64 {
        debug_assert!(
            self.finalized,
            "Model::bits() called without finalize() after observe()/merge()"
        );
        -self.laplace_p(context, symbol).log2()
    }

    /// Expected (mean) code length in bits for a random draw from this
    /// model's distribution over `context` -- i.e. the empirical entropy of
    /// the observed alphabet for that context, under the same Laplace
    /// smoothing `bits()` uses.
    ///
    /// This is an *approximation*: it only sums over symbols actually
    /// observed in this context, so it doesn't account for the held-out
    /// "unseen symbol" probability mass the `+1` smoothing sets aside. For
    /// contexts with a large, mostly-observed alphabet the gap is small; for
    /// sparse contexts (few observations) it undercounts entropy somewhat.
    /// Good enough as a per-context baseline for ranking; not a rigorous
    /// entropy estimator.
    pub fn expected_bits(&self, context: &C) -> f64 {
        let Some(symbols) = self.context_symbols.get(context) else {
            return 0.0;
        };
        symbols
            .iter()
            .map(|s| {
                let p = self.laplace_p(context, s);
                p * -p.log2()
            })
            .sum()
    }

    /// `bits(context, symbol) - expected_bits(context)`: how many bits over
    /// what this context normally costs to encode. Positive = anomalous
    /// (rarer than the context's typical member); near zero or negative =
    /// unremarkable.
    pub fn residual_bits(&self, context: &C, symbol: &S) -> f64 {
        self.bits(context, symbol) - self.expected_bits(context)
    }

    /// Number of distinct contexts observed.
    pub fn context_count(&self) -> usize {
        self.context_totals.len()
    }

    /// Total observations folded into this model.
    pub fn observation_count(&self) -> u64 {
        self.counts.values().sum()
    }
}

/// One node's observation, tagged with a caller-chosen identity (`id`) used
/// only for reporting -- never part of the model.
#[derive(Debug, Clone)]
pub struct Observation<C, S, Id> {
    pub id: Id,
    pub context: C,
    pub symbol: S,
}

impl<C, S, Id> Observation<C, S, Id> {
    pub fn new(id: Id, context: C, symbol: S) -> Self {
        Self {
            id,
            context,
            symbol,
        }
    }
}

/// Per-node encoding cost, produced by [`encode`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cost<Id> {
    pub id: Id,
    /// Bits actually spent encoding this node under the corpus model.
    pub bits: f64,
    /// Expected bits for this node's context (the context's own entropy).
    pub expected_bits: f64,
}

impl<Id> Cost<Id> {
    /// `bits - expected_bits`. Sort descending on this to rank anomalies.
    pub fn residual(&self) -> f64 {
        self.bits - self.expected_bits
    }
}

/// Build a model from every observation, then score each one under the
/// finished model. Two-pass by construction: no observation influences its
/// own score any differently than it influences any other observation's
/// (the model is corpus-wide, not leave-one-out).
///
/// Returns costs in the same order as `observations`.
pub fn encode<C, S, Id>(observations: &[Observation<C, S, Id>]) -> Vec<Cost<Id>>
where
    C: Eq + Hash + Clone,
    S: Eq + Hash + Clone,
    Id: Clone,
{
    let mut model = Model::new();
    for obs in observations {
        model.observe(obs.context.clone(), obs.symbol.clone());
    }
    model.finalize();
    score(&model, observations)
}

/// Score observations against an already-built (finalized) model. Useful
/// when the model was built separately (e.g. merged from parallel shards, or
/// built from a broader corpus than the observations being scored -- e.g.
/// score one file's nodes against a whole-workspace model).
pub fn score<C, S, Id>(model: &Model<C, S>, observations: &[Observation<C, S, Id>]) -> Vec<Cost<Id>>
where
    C: Eq + Hash + Clone,
    S: Eq + Hash + Clone,
    Id: Clone,
{
    observations
        .iter()
        .map(|obs| Cost {
            id: obs.id.clone(),
            bits: model.bits(&obs.context, &obs.symbol),
            expected_bits: model.expected_bits(&obs.context),
        })
        .collect()
}

/// Build a model from many independent groups of observations in parallel
/// (e.g. one group per file), then merge + finalize once. Each group is
/// folded into its own partial [`Model`] on a worker thread; partial models
/// are combined with [`Model::merge`] afterward.
///
/// Requires the `rayon` feature.
#[cfg(feature = "rayon")]
pub fn build_model_parallel<C, S, Id, G, I>(groups: G) -> Model<C, S>
where
    C: Eq + Hash + Clone + Send,
    S: Eq + Hash + Clone + Send,
    Id: Clone,
    G: rayon::iter::IntoParallelIterator<Item = I>,
    I: IntoIterator<Item = Observation<C, S, Id>>,
{
    use rayon::iter::ParallelIterator;

    let mut model = groups
        .into_par_iter()
        .map(|group| {
            let mut partial = Model::new();
            for obs in group {
                partial.observe(obs.context, obs.symbol);
            }
            partial
        })
        .reduce(Model::new, |mut a, b| {
            a.merge(b);
            a
        });
    model.finalize();
    model
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_symbol_costs_fewer_bits_than_rare_symbol() {
        let mut model = Model::new();
        for _ in 0..100 {
            model.observe("ctx", "common");
        }
        model.observe("ctx", "rare");
        model.finalize();

        let common_bits = model.bits(&"ctx", &"common");
        let rare_bits = model.bits(&"ctx", &"rare");
        assert!(
            common_bits < rare_bits,
            "common={common_bits} rare={rare_bits}"
        );
    }

    #[test]
    fn unseen_symbol_in_known_context_is_not_free() {
        let mut model = Model::new();
        for _ in 0..10 {
            model.observe("ctx", "a");
        }
        model.finalize();
        let bits = model.bits(&"ctx", &"never seen");
        assert!(bits.is_finite() && bits > 0.0);
    }

    #[test]
    fn unknown_context_costs_one_bit() {
        let model: Model<&str, &str> = Model::new();
        let bits = model.bits(&"nope", &"nope");
        assert!((bits - 1.0).abs() < 1e-9, "bits={bits}");
    }

    #[test]
    fn residual_is_near_zero_for_typical_member_of_uniform_context() {
        let mut model = Model::new();
        for s in ["a", "b", "c", "d"] {
            for _ in 0..25 {
                model.observe("ctx", s);
            }
        }
        model.finalize();
        let residual = model.residual_bits(&"ctx", &"a");
        assert!(residual.abs() < 0.5, "residual={residual}");
    }

    #[test]
    fn residual_is_large_for_rare_member_of_skewed_context() {
        let mut model = Model::new();
        for _ in 0..1000 {
            model.observe("ctx", "common");
        }
        model.observe("ctx", "rare");
        model.finalize();
        let residual = model.residual_bits(&"ctx", &"rare");
        assert!(residual > 3.0, "residual={residual}");
    }

    #[test]
    fn encode_matches_manual_model_build() {
        let observations = vec![
            Observation::new(0, "ctx", "a"),
            Observation::new(1, "ctx", "a"),
            Observation::new(2, "ctx", "b"),
        ];
        let costs = encode(&observations);
        assert_eq!(costs.len(), 3);
        // "a" (2 occurrences) should be cheaper than "b" (1 occurrence).
        assert!(costs[0].bits < costs[2].bits);
        assert_eq!(costs[0].bits, costs[1].bits);
    }

    #[test]
    fn merge_matches_single_pass() {
        let mut a = Model::new();
        a.observe("ctx", "x");
        a.observe("ctx", "y");
        let mut b = Model::new();
        b.observe("ctx", "x");

        let mut merged = a.clone();
        merged.merge(b);
        merged.finalize();

        let mut direct = Model::new();
        direct.observe("ctx", "x");
        direct.observe("ctx", "y");
        direct.observe("ctx", "x");
        direct.finalize();

        assert_eq!(merged.bits(&"ctx", &"x"), direct.bits(&"ctx", &"x"));
    }

    #[cfg(feature = "rayon")]
    #[test]
    fn parallel_build_matches_serial_encode() {
        let groups: Vec<Vec<Observation<&str, &str, usize>>> = vec![
            vec![
                Observation::new(0, "ctx", "a"),
                Observation::new(1, "ctx", "a"),
            ],
            vec![Observation::new(2, "ctx", "b")],
        ];
        let flat: Vec<_> = groups.iter().flatten().cloned().collect();

        let serial = encode(&flat);
        let parallel_model = build_model_parallel(groups);
        let parallel = score(&parallel_model, &flat);

        for (s, p) in serial.iter().zip(parallel.iter()) {
            assert!((s.bits - p.bits).abs() < 1e-9);
        }
    }
}
