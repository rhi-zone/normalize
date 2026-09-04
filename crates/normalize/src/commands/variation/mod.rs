//! `normalize variation`: count, per group, which values appear and list
//! the minority ones.
//!
//! The counting is [`normalize_surprisal::report`], which takes
//! `(key, value, site)` observations and knows nothing about where they came
//! from. The observations come from [`normalize_observations`] (readings of
//! code and directory layout) or from a file someone else wrote
//! ([`facts`]). This module is the wiring: which readings to run, how to
//! cut and order the display, and how to print it.

pub mod facts;

use std::path::Path;

use normalize_observations::{Obs, Reading, readings};
use normalize_surprisal::GroupReport;
use serde::{Deserialize, Serialize};

use crate::output::OutputFormatter;

// ---------------------------------------------------------------------------
// Report types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct VariationValue {
    pub value: String,
    pub count: u64,
    pub share: f64,
    pub bits: f64,
    /// Sites, truncated to the `--sites` limit.
    pub sites: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct VariationGroup {
    pub key: Vec<String>,
    pub total: u64,
    /// Distinct values in the group (before the `--forms` cutoff).
    pub forms: usize,
    /// Bits spent by every value other than the most common one.
    pub minority_bits: f64,
    /// Most common first, truncated to the `--forms` limit.
    pub values: Vec<VariationValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct VariationSection {
    pub source: String,
    pub describe: String,
    pub observations: usize,
    /// Groups this source produced (before the `--top` cutoff).
    pub group_count: usize,
    pub groups: Vec<VariationGroup>,
}

/// Result of `normalize variation`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct VariationReport {
    pub root: String,
    pub sections: Vec<VariationSection>,
}

impl OutputFormatter for VariationReport {
    fn format_text(&self) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        for section in &self.sections {
            let _ = writeln!(
                s,
                "== {}: {} ({} observations, {} groups, showing {})",
                section.source,
                section.describe,
                section.observations,
                section.group_count,
                section.groups.len()
            );
            for g in &section.groups {
                let _ = writeln!(
                    s,
                    "\n{}  ({} sites, {} forms, {:.1} minority bits)",
                    g.key.join(" "),
                    g.total,
                    g.forms,
                    g.minority_bits
                );
                for (i, v) in g.values.iter().enumerate() {
                    let _ = writeln!(
                        s,
                        "  {:>7}  {:>6.3}  {:>6.2}  {}",
                        v.count, v.share, v.bits, v.value
                    );
                    if i > 0 {
                        for site in &v.sites {
                            let _ = writeln!(s, "             {site}");
                        }
                    }
                }
            }
            s.push('\n');
        }
        s
    }
}

// ---------------------------------------------------------------------------
// Run
// ---------------------------------------------------------------------------

/// Display limits and ordering. All of these only change what is shown.
pub struct Display {
    /// Groups per section; 0 = all.
    pub top: usize,
    /// Sites per minority value; 0 = all.
    pub sites: usize,
    /// Values per group; 0 = all.
    pub forms: usize,
    /// `total` (minority bits summed) or `average` (per minority site).
    pub by: String,
}

/// Run the command. With `facts`, the only section is the observations read
/// from that file; otherwise every reading runs on `root`, or the one named
/// by `only`.
pub fn run(
    root: &Path,
    facts: Option<&Path>,
    only: Option<&str>,
    display: &Display,
) -> Result<VariationReport, String> {
    if display.by != "total" && display.by != "average" {
        return Err(format!(
            "unknown --by value '{}': expected total or average",
            display.by
        ));
    }

    let mut sections = Vec::new();
    if let Some(file) = facts {
        let obs = facts::read(file)?;
        sections.push(section(
            "facts",
            &format!("observations read from {}", file.display()),
            obs,
            display,
        ));
    } else {
        let chosen: Vec<Reading> = match only {
            None => readings(),
            Some(name) => {
                let all = readings();
                let known: Vec<&str> = all.iter().map(|r| r.name).collect();
                let hit = all.into_iter().find(|r| r.name == name);
                vec![hit.ok_or_else(|| {
                    format!(
                        "unknown source '{name}': expected one of {}",
                        known.join(", ")
                    )
                })?]
            }
        };
        for reading in chosen {
            let obs = (reading.produce)(root)?;
            sections.push(section(reading.name, reading.describe, obs, display));
        }
    }

    Ok(VariationReport {
        root: root.display().to_string(),
        sections,
    })
}

fn section(name: &str, describe: &str, obs: Vec<Obs>, display: &Display) -> VariationSection {
    let observations = obs.len();
    let mut groups: Vec<GroupReport<Vec<String>, String, String>> =
        normalize_surprisal::report(&obs);
    if display.by == "average" {
        groups.sort_by(|a, b| {
            b.average_minority_bits()
                .total_cmp(&a.average_minority_bits())
                .then_with(|| a.context.cmp(&b.context))
        });
    }
    let group_count = groups.len();
    let cap = |n: usize| if n == 0 { usize::MAX } else { n };
    let shown = groups
        .into_iter()
        .take(cap(display.top))
        .map(|g| VariationGroup {
            key: g.context.clone(),
            total: g.total,
            forms: g.form_count(),
            minority_bits: g.minority_bits(),
            values: g
                .values
                .iter()
                .take(cap(display.forms))
                .map(|v| VariationValue {
                    value: v.symbol.clone(),
                    count: v.count,
                    share: v.share,
                    bits: v.bits,
                    sites: v.sites.iter().take(cap(display.sites)).cloned().collect(),
                })
                .collect(),
        })
        .collect();
    VariationSection {
        source: name.to_string(),
        describe: describe.to_string(),
        observations,
        group_count,
        groups: shown,
    }
}
