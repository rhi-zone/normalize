//! CLI service for `normalize variation`, via the server-less `#[cli]`
//! pattern.

use std::path::Path;

use normalize_output::OutputFormatter;
use serde::{Deserialize, Serialize};
use server_less::cli;

use crate::extract::{parse_directory, parse_file};
use crate::variation::{self, Grouping};

/// One value within a group, how often it appears there, and where.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct VariationValue {
    pub value: String,
    pub count: u64,
    pub share: f64,
    pub bits: f64,
    /// `path:line:col` for each site, truncated to the `--sites` limit.
    pub sites: Vec<String>,
}

/// One group and every value observed in it.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct VariationGroupOut {
    /// Which grouping produced this group.
    pub grouping: String,
    /// The group key; the first element is the grammar.
    pub key: Vec<String>,
    pub total: u64,
    pub forms: usize,
    /// Bits spent by every value other than the most common one.
    pub minority_bits: f64,
    /// Most common first.
    pub values: Vec<VariationValue>,
}

/// One grouping's section of the report.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct VariationSection {
    pub grouping: String,
    pub describe: String,
    /// Number of groups this grouping produced (before the `--top` cutoff).
    pub group_count: usize,
    pub groups: Vec<VariationGroupOut>,
}

/// Result of `normalize variation`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct VariationReport {
    pub root: String,
    pub files: usize,
    pub sections: Vec<VariationSection>,
}

impl OutputFormatter for VariationReport {
    fn format_text(&self) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        let _ = writeln!(s, "{} files", self.files);
        for section in &self.sections {
            let _ = writeln!(
                s,
                "\n== {}: {} ({} groups, showing {})",
                section.grouping,
                section.describe,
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
        }
        s
    }
}

/// CLI service implementing `normalize variation`.
pub struct VariationService;

impl VariationService {
    pub fn new() -> Self {
        Self
    }

    fn display(&self, r: &VariationReport) -> String {
        r.format_text()
    }
}

impl Default for VariationService {
    fn default() -> Self {
        Self::new()
    }
}

#[cli(
    name = "variation",
    description = "Count which forms appear in each group of a corpus, under several groupings, and list the minority ones.\nAlso known as: consistency, conventions, form choices, minority forms."
)]
impl VariationService {
    /// Count, under each grouping, which values appear in each group across
    /// a file or directory, and report every group's distribution with the
    /// sites of its minority values.
    ///
    /// Groupings are different ways of reading the same corpus (by tree
    /// position, by preceding tokens, by identifier text); none is
    /// privileged, so all run by default and each section is labelled.
    /// Groups are ordered by the bits their minority forms cost. `--top`,
    /// `--sites`, `--by`, and `--group` only change the display; nothing in
    /// the counting has a threshold.
    #[cli(display_with = "display")]
    pub fn variation(
        &self,
        #[param(
            positional,
            help = "File or directory to count (default: current directory)"
        )]
        path: Option<String>,
        #[param(help = "How many groups to show per grouping (default: 20; 0 = all)")] top: Option<
            usize,
        >,
        #[param(help = "How many sites to list per minority form (default: 5; 0 = all)")]
        sites: Option<usize>,
        #[param(
            help = "Group order: total (minority bits summed, default) or average (bits per minority site)"
        )]
        by: Option<String>,
        #[param(help = "Run one grouping only: position, tokens, or names (default: all)")]
        group: Option<String>,
    ) -> Result<VariationReport, String> {
        let root = path.unwrap_or_else(|| ".".to_string());
        let root_path = Path::new(&root);
        let files = if root_path.is_dir() {
            parse_directory(root_path)
        } else {
            parse_file(root_path).into_iter().collect()
        };
        if files.is_empty() {
            return Err(format!("no parseable files under {root}"));
        }

        let groupings: Vec<Box<dyn Grouping>> = match group.as_deref() {
            None => variation::all(),
            Some(name) => vec![variation::by_name(name).ok_or_else(|| {
                let known: Vec<_> = variation::all().iter().map(|g| g.name()).collect();
                format!(
                    "unknown grouping '{name}': expected one of {}",
                    known.join(", ")
                )
            })?],
        };
        let by = by.unwrap_or_else(|| "total".to_string());
        if by != "total" && by != "average" {
            return Err(format!(
                "unknown --by value '{by}': expected total or average"
            ));
        }
        let top = top.unwrap_or(20);
        let sites_limit = sites.unwrap_or(5);

        let sections = groupings
            .iter()
            .map(|grouping| {
                let mut groups = variation::variation(grouping.as_ref(), &files);
                if by == "average" {
                    groups.sort_by(|a, b| {
                        b.average_minority_bits()
                            .total_cmp(&a.average_minority_bits())
                            .then_with(|| a.context.cmp(&b.context))
                    });
                }
                let group_count = groups.len();
                let shown = groups
                    .into_iter()
                    .take(if top == 0 { usize::MAX } else { top })
                    .map(|g| VariationGroupOut {
                        grouping: grouping.name().to_string(),
                        key: g.context.clone(),
                        total: g.total,
                        forms: g.form_count(),
                        minority_bits: g.minority_bits(),
                        values: g
                            .values
                            .iter()
                            .map(|v| VariationValue {
                                value: v.symbol.clone(),
                                count: v.count,
                                share: v.share,
                                bits: v.bits,
                                sites: v
                                    .sites
                                    .iter()
                                    .take(if sites_limit == 0 {
                                        usize::MAX
                                    } else {
                                        sites_limit
                                    })
                                    .map(|l| {
                                        format!(
                                            "{}:{}:{}",
                                            l.path.display(),
                                            l.start_line + 1,
                                            l.start_col + 1
                                        )
                                    })
                                    .collect(),
                            })
                            .collect(),
                    })
                    .collect();
                VariationSection {
                    grouping: grouping.name().to_string(),
                    describe: grouping.describe().to_string(),
                    group_count,
                    groups: shown,
                }
            })
            .collect();

        Ok(VariationReport {
            root,
            files: files.len(),
            sections,
        })
    }
}
