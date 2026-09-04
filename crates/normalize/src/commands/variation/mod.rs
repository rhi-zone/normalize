//! `normalize variation`: count, per group, which values appear and list
//! the minority ones.
//!
//! The counting is [`normalize_surprisal::report`], which takes
//! `(key, value, site)` observations and knows nothing about where they came
//! from. Everything in this module is glue that produces such observations
//! for one caller (this cli): a few readings of source code ([`code`]), one
//! of directory layout ([`layout`]), and a reader for observations someone
//! else produced ([`facts`]). None of them is privileged; they are listed in
//! [`sources`], every one runs by default, and each gets its own labelled
//! section of the report.

pub mod code;
pub mod facts;
pub mod layout;

use std::path::Path;

use normalize_surprisal::{GroupReport, Observation};
use serde::{Deserialize, Serialize};

use crate::output::OutputFormatter;

/// A group key. By convention the first element says what the rest is
/// about (a grammar name, `fs`, or whatever the producer chose).
pub type Key = Vec<String>;

/// One observation: a value under a key, at a site (`path:line:col`, a
/// directory path, or anything the producer wants to show).
pub type Obs = Observation<Key, String, String>;

/// One way of producing observations from a root path.
pub struct Source {
    pub name: &'static str,
    pub describe: &'static str,
    pub produce: fn(&Path) -> Result<Vec<Obs>, String>,
}

/// The sources bundled with this command, in display order. Not a
/// complete list of anything; a source is a function.
pub fn sources() -> Vec<Source> {
    vec![
        Source {
            name: "position",
            describe: "key: grammar, parent kind, field; value: node kind or labelled token",
            produce: code::position,
        },
        Source {
            name: "tokens",
            describe: "key: grammar, the previous two leaf tokens; value: the next leaf token",
            produce: code::tokens,
        },
        Source {
            name: "names",
            describe: "key: grammar, parent kind, field; value: identifier text",
            produce: code::names,
        },
        Source {
            name: "shapes",
            describe: "key: grammar; value: subtree shape (kinds only, no leaf text)",
            produce: code::shapes,
        },
        Source {
            name: "layout",
            describe: "key: fs, depth, parent directory's layout; value: directory layout",
            produce: layout::layout,
        },
    ]
}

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
/// from that file; otherwise every bundled source runs on `root`, or the one
/// named by `only`.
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
        let chosen: Vec<Source> = match only {
            None => sources(),
            Some(name) => {
                let all = sources();
                let known: Vec<&str> = all.iter().map(|s| s.name).collect();
                let hit = all.into_iter().find(|s| s.name == name);
                vec![hit.ok_or_else(|| {
                    format!(
                        "unknown source '{name}': expected one of {}",
                        known.join(", ")
                    )
                })?]
            }
        };
        for source in chosen {
            let obs = (source.produce)(root)?;
            sections.push(section(source.name, source.describe, obs, display));
        }
    }

    Ok(VariationReport {
        root: root.display().to_string(),
        sections,
    })
}

fn section(name: &str, describe: &str, obs: Vec<Obs>, display: &Display) -> VariationSection {
    let observations = obs.len();
    let mut groups: Vec<GroupReport<Key, String, String>> = normalize_surprisal::report(&obs);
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
