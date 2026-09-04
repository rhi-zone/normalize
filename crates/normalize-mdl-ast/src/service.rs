//! CLI service for `normalize variation`, via the server-less `#[cli]`
//! pattern.

use std::path::Path;

use normalize_output::OutputFormatter;
use serde::{Deserialize, Serialize};
use server_less::cli;

use crate::extract::{parse_directory, parse_file};
use crate::variation::variation;

/// One value within a group: a node kind or literal token, how often it
/// appears in this position, and where.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct VariationValue {
    pub value: String,
    pub count: u64,
    pub share: f64,
    pub bits: f64,
    /// `path:line:col` for each site, truncated to the `--sites` limit.
    pub sites: Vec<String>,
}

/// One position in the tree and every value observed there.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct VariationGroupOut {
    pub grammar: String,
    pub parent: String,
    pub field: String,
    pub total: u64,
    pub forms: usize,
    /// Bits spent by every value other than the most common one.
    pub minority_bits: f64,
    /// Most common first.
    pub values: Vec<VariationValue>,
}

/// Result of `normalize variation`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct VariationReport {
    pub root: String,
    pub files: usize,
    /// Number of groups in the full report (before the `--top` cutoff).
    pub group_count: usize,
    pub groups: Vec<VariationGroupOut>,
}

impl OutputFormatter for VariationReport {
    fn format_text(&self) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        let _ = writeln!(
            s,
            "{} files, {} groups (showing {})",
            self.files,
            self.group_count,
            self.groups.len()
        );
        for g in &self.groups {
            let place = if g.field.is_empty() {
                g.parent.clone()
            } else {
                format!("{}.{}", g.parent, g.field)
            };
            let _ = writeln!(
                s,
                "\n{} {}  ({} sites, {} forms, {:.1} minority bits)",
                g.grammar, place, g.total, g.forms, g.minority_bits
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
    description = "For every position in the syntax tree, count which forms appear there and list the minority ones.\nAlso known as: consistency, conventions, form choices, minority forms."
)]
impl VariationService {
    /// Count, per position in the tree, which node kinds and tokens appear
    /// there across a file or directory, and report each position's
    /// distribution with the sites of every minority form.
    ///
    /// Positions are `(grammar, parent kind, field name)`. Groups are ordered
    /// by the bits their minority forms cost, so the ones most worth reading
    /// come first. `--top` and `--sites` only cut the display; nothing in
    /// the counting has a threshold.
    #[cli(display_with = "display")]
    pub fn variation(
        &self,
        #[param(
            positional,
            help = "File or directory to count (default: current directory)"
        )]
        path: Option<String>,
        #[param(help = "How many groups to show (default: 20; 0 = all)")] top: Option<usize>,
        #[param(help = "How many sites to list per minority form (default: 5; 0 = all)")]
        sites: Option<usize>,
        #[param(
            help = "Group order: total (minority bits summed, default) or average (bits per minority site)"
        )]
        by: Option<String>,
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

        let mut groups = variation(&files);
        match by.as_deref().unwrap_or("total") {
            "total" => {}
            "average" => groups.sort_by(|a, b| {
                b.average_minority_bits()
                    .total_cmp(&a.average_minority_bits())
                    .then_with(|| a.context.cmp(&b.context))
            }),
            other => {
                return Err(format!(
                    "unknown --by value '{other}': expected total or average"
                ));
            }
        }
        let group_count = groups.len();
        let top = top.unwrap_or(20);
        let sites_limit = sites.unwrap_or(5);

        let shown = groups
            .into_iter()
            .take(if top == 0 { usize::MAX } else { top })
            .map(|g| VariationGroupOut {
                grammar: g.context.0.to_string(),
                parent: g.context.1.to_string(),
                field: g.context.2.to_string(),
                total: g.total,
                forms: g.form_count(),
                minority_bits: g.minority_bits(),
                values: g
                    .values
                    .iter()
                    .map(|v| VariationValue {
                        value: v.symbol.to_string(),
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

        Ok(VariationReport {
            root,
            files: files.len(),
            group_count,
            groups: shown,
        })
    }
}
