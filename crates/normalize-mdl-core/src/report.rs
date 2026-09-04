//! Per-group report over `(context, symbol)` observations.
//!
//! This is the mechanism from `docs/design/strict-validation-and-context-
//! surfacing.md` section 1, stated once: group the observations by context,
//! tally the symbols within each group, cost each symbol at `-log2` of its
//! share of the group, and report every group with the sites of each
//! minority symbol. No threshold anywhere; the numbers are the report.
//!
//! Groups are ordered by how many bits their minority symbols cost in
//! total, so the groups most worth reading come first. Within a group,
//! symbols are ordered by count, most common first. Both orders break ties
//! on the context / symbol themselves so the output is deterministic.

use std::collections::HashMap;
use std::hash::Hash;

use crate::Observation;

/// One symbol's tally within a group.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueReport<S, Id> {
    pub symbol: S,
    pub count: u64,
    /// `count / group total`.
    pub share: f64,
    /// `-log2(share)`.
    pub bits: f64,
    /// Every site where this symbol was observed in this group, in
    /// observation order.
    pub sites: Vec<Id>,
}

/// One context and everything observed in it.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupReport<C, S, Id> {
    pub context: C,
    pub total: u64,
    /// Most common symbol first.
    pub values: Vec<ValueReport<S, Id>>,
}

impl<C, S, Id> GroupReport<C, S, Id> {
    /// Total bits spent by every symbol other than the most common one:
    /// `sum(count * bits)` over `values[1..]`. Zero for a group with one
    /// symbol.
    pub fn minority_bits(&self) -> f64 {
        self.values
            .iter()
            .skip(1)
            .map(|v| v.count as f64 * v.bits)
            .sum()
    }

    /// Number of distinct symbols in the group.
    pub fn form_count(&self) -> usize {
        self.values.len()
    }

    /// Number of sites carrying a symbol other than the most common one.
    pub fn minority_sites(&self) -> u64 {
        self.values.iter().skip(1).map(|v| v.count).sum()
    }

    /// [`Self::minority_bits`] per minority site: how rare the minority
    /// symbols are on average, independent of group size. Zero for a group
    /// with one symbol.
    pub fn average_minority_bits(&self) -> f64 {
        let sites = self.minority_sites();
        if sites == 0 {
            0.0
        } else {
            self.minority_bits() / sites as f64
        }
    }
}

/// Group `observations` by context, tally symbols, cost them, and return
/// every group ordered by [`GroupReport::minority_bits`] descending.
///
/// One pass over the observations plus a sort over the groups.
pub fn report<C, S, Id>(observations: &[Observation<C, S, Id>]) -> Vec<GroupReport<C, S, Id>>
where
    C: Eq + Hash + Clone + Ord,
    S: Eq + Hash + Clone + Ord,
    Id: Clone,
{
    // context -> symbol -> sites (insertion-ordered per symbol)
    let mut groups: HashMap<C, HashMap<S, Vec<Id>>> = HashMap::new();
    for obs in observations {
        groups
            .entry(obs.context.clone())
            .or_default()
            .entry(obs.symbol.clone())
            .or_default()
            .push(obs.id.clone());
    }

    let mut out: Vec<GroupReport<C, S, Id>> = groups
        .into_iter()
        .map(|(context, symbols)| {
            let total: u64 = symbols.values().map(|sites| sites.len() as u64).sum();
            let mut values: Vec<ValueReport<S, Id>> = symbols
                .into_iter()
                .map(|(symbol, sites)| {
                    let count = sites.len() as u64;
                    let share = count as f64 / total as f64;
                    ValueReport {
                        symbol,
                        count,
                        share,
                        bits: -share.log2(),
                        sites,
                    }
                })
                .collect();
            values.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.symbol.cmp(&b.symbol)));
            GroupReport {
                context,
                total,
                values,
            }
        })
        .collect();

    out.sort_by(|a, b| {
        b.minority_bits()
            .total_cmp(&a.minority_bits())
            .then_with(|| a.context.cmp(&b.context))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obs(
        id: usize,
        ctx: &'static str,
        sym: &'static str,
    ) -> Observation<&'static str, &'static str, usize> {
        Observation::new(id, ctx, sym)
    }

    #[test]
    fn groups_tally_and_cost_by_share() {
        let observations = vec![
            obs(0, "default", "??"),
            obs(1, "default", "??"),
            obs(2, "default", "??"),
            obs(3, "default", "||"),
            obs(4, "export", "function"),
        ];
        let groups = report(&observations);
        assert_eq!(groups.len(), 2);

        // the group with a minority comes first
        let default = &groups[0];
        assert_eq!(default.context, "default");
        assert_eq!(default.total, 4);
        assert_eq!(default.values[0].symbol, "??");
        assert_eq!(default.values[0].count, 3);
        assert_eq!(default.values[1].symbol, "||");
        assert_eq!(default.values[1].count, 1);
        assert!((default.values[1].share - 0.25).abs() < 1e-12);
        assert!((default.values[1].bits - 2.0).abs() < 1e-12);
        assert_eq!(default.values[1].sites, vec![3]);
        assert!((default.minority_bits() - 2.0).abs() < 1e-12);

        // a single-form group costs nothing and sorts last
        let export = &groups[1];
        assert_eq!(export.form_count(), 1);
        assert_eq!(export.minority_bits(), 0.0);
        assert_eq!(export.values[0].bits, 0.0);
    }

    #[test]
    fn empty_input_is_an_empty_report() {
        let observations: Vec<Observation<&str, &str, usize>> = Vec::new();
        assert!(report(&observations).is_empty());
    }

    #[test]
    fn order_is_deterministic_on_ties() {
        let observations = vec![
            obs(0, "b", "x"),
            obs(1, "b", "y"),
            obs(2, "a", "x"),
            obs(3, "a", "y"),
        ];
        let groups = report(&observations);
        assert_eq!(groups[0].context, "a");
        assert_eq!(groups[1].context, "b");
        // equal counts: symbols ordered by name
        assert_eq!(groups[0].values[0].symbol, "x");
        assert_eq!(groups[0].values[1].symbol, "y");
    }
}
