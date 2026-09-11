//! `normalize sessions` command surface — analyze Claude Code and other agent
//! session logs.
//!
//! This crate owns the `sessions` subcommand: its `#[cli]` [`service::SessionsService`],
//! all report structs, and their `OutputFormatter` impls. The main `normalize` crate
//! mounts [`service::SessionsService`] and does nothing else.

pub mod analyze;
pub mod blame;
pub mod cost;
pub mod heatmap;
pub mod list;
pub mod mark;
pub mod messages;
pub mod ngrams;
pub mod parallelization;
pub mod patterns;
pub mod plans;
#[cfg(feature = "sessions-web")]
mod serve;
pub mod service;
pub mod show;
pub mod sort;
pub mod stats;

/// Re-export of [`normalize_output`] under the `output` name so report modules can
/// refer to `crate::output::OutputFormatter` (the trait lives in `normalize-output`).
pub mod output {
    pub use normalize_output::*;
}

/// Session parsing/analysis types, re-exported under `crate::sessions` from the two
/// feature crates that own them (`normalize-chat-sessions` for parsing,
/// `normalize-session-analysis` for analysis).
pub mod sessions {
    pub use normalize_chat_sessions::{
        ClaudeCodeFormat, ContentBlock, FormatRegistry, Message, Role, Session, SessionFile,
        SessionMetadata, SessionSource, TokenUsage, Turn, detect_format, get_format, list_formats,
        list_jsonl_sessions, list_subagent_sessions, parse_session, parse_session_with_format,
        project_metadata_roots,
    };
    pub use normalize_session_analysis::*;
}

/// Resolve pretty mode from CLI flags plus the project's `[pretty]` config.
///
/// Mirrors the main crate's `resolve_pretty` but reads only the `[pretty]` section
/// (global `~/.config/normalize/config.toml` then project `.normalize/config.toml`),
/// so this crate does not depend on the main crate's full `NormalizeConfig`.
pub(crate) fn resolve_pretty(root: &std::path::Path, pretty: bool, compact: bool) -> bool {
    !compact && (pretty || load_pretty_config(root).enabled())
}

fn load_pretty_config(root: &std::path::Path) -> normalize_output::PrettyConfig {
    #[derive(serde::Deserialize, Default)]
    struct Wrapper {
        #[serde(default)]
        pretty: normalize_output::PrettyConfig,
    }
    let mut cfg = normalize_output::PrettyConfig::default();
    let global = std::env::var("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .ok()
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")))
        .map(|c| c.join("normalize").join("config.toml"));
    // Global config first, then project overrides.
    for path in [global, Some(root.join(".normalize").join("config.toml"))]
        .into_iter()
        .flatten()
    {
        if let Ok(content) = std::fs::read_to_string(&path)
            && let Ok(w) = toml::from_str::<Wrapper>(&content)
        {
            cfg = w.pretty;
        }
    }
    cfg
}

pub use blame::{BlameSessionFilter, SessionsBlameReport, build_blame_report};
pub use cost::{CostReport, build_cost_report, build_cost_report_for_session};
pub use heatmap::{HeatmapReport, build_heatmap_report, build_heatmap_report_for_session};
pub use list::{SessionListReport, build_session_list};
pub use mark::{MarkReport, load_reviewed, mark_session, unmark_session};
pub use messages::{MessagesReport, build_messages_report};
pub use ngrams::{NgramRole, NgramsReport, build_ngrams_report};
pub use parallelization::{
    ParallelizationReport, build_parallelization_report, build_parallelization_report_for_session,
};
pub use patterns::{PatternsReport, build_patterns_report};
pub use plans::{PlanContent, PlansListReport, build_plan_content, build_plans_list};
#[cfg(feature = "sessions-web")]
pub use serve::serve_sessions;
pub use show::{SessionShowReport, build_analyze_report, build_show_report};
pub use stats::{RepoStatsReport, build_repo_stats, build_stats_data, show_stats_grouped};

pub mod subagents;

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::sessions::{FormatRegistry, SessionFile, SessionSource};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher};

pub use subagents::{SubagentSummaryItem, SubagentsReport};

/// Metadata about truncation applied by `--limit`.
/// Included in reports so text/pretty output can show a notice and JSON output
/// can carry structured truncation info.
#[derive(Debug, Clone, serde::Serialize, schemars::JsonSchema)]
pub struct TruncationInfo {
    /// Number of items shown after truncation.
    pub showing: usize,
    /// Total number of items before truncation.
    pub total: usize,
}

impl TruncationInfo {
    /// Create a `TruncationInfo` only when truncation actually occurred.
    pub fn if_truncated(total: usize, limit: usize) -> Option<Self> {
        if limit > 0 && total > limit {
            Some(Self {
                showing: limit,
                total,
            })
        } else {
            None
        }
    }

    /// Format a human-readable notice for text/pretty output.
    pub fn notice(&self) -> String {
        format!(
            "Showing {} of {} sessions (use --limit 0 for all)",
            self.showing, self.total
        )
    }
}

/// Session files that failed to parse and were excluded from a report.
///
/// Surfaced so a report distinguishes "no data" from "some files couldn't be
/// read" — the two looked identical before this existed, since parse
/// failures were dropped with no count and no output.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct UnparseableFiles {
    /// Number of session files that failed to parse.
    pub count: usize,
    /// Paths of the failed files (bounded by callers when reporting text).
    pub paths: Vec<PathBuf>,
}

impl UnparseableFiles {
    /// Record one file that failed to parse.
    pub fn push(&mut self, path: PathBuf) {
        self.count += 1;
        self.paths.push(path);
    }

    /// Human-readable notice for text/pretty output, or `None` when nothing was dropped.
    pub fn notice(&self) -> Option<String> {
        if self.count == 0 {
            return None;
        }
        const MAX_SHOWN: usize = 5;
        let shown: Vec<String> = self
            .paths
            .iter()
            .take(MAX_SHOWN)
            .map(|p| p.display().to_string())
            .collect();
        let more = self.count.saturating_sub(shown.len());
        let suffix = if more > 0 {
            format!(" (+{more} more)")
        } else {
            String::new()
        };
        Some(format!(
            "Warning: {} session file(s) failed to parse and were skipped: {}{}",
            self.count,
            shown.join(", "),
            suffix
        ))
    }
}

/// `serde(skip_serializing_if)` predicate for an empty [`UnparseableFiles`].
pub fn is_zero_unparseable(u: &UnparseableFiles) -> bool {
    u.count == 0
}

/// Session filter mode: which kinds of sessions to include.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum SessionMode {
    /// Only top-level interactive sessions (default).
    #[default]
    Interactive,
    /// Only subagent sessions.
    Subagent,
    /// Both interactive and subagent sessions.
    All,
}

impl std::str::FromStr for SessionMode {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // Support comma-delimited: "interactive,subagent" => All
        let parts: Vec<&str> = s.split(',').map(|p| p.trim()).collect();
        let mut interactive = false;
        let mut subagent = false;
        for part in &parts {
            match *part {
                "interactive" => interactive = true,
                "subagent" | "subagents" => subagent = true,
                "all" => {
                    interactive = true;
                    subagent = true;
                }
                other => {
                    return Err(format!(
                        "Unknown mode: {} (expected interactive, subagent, or all)",
                        other
                    ));
                }
            }
        }
        if interactive && subagent {
            Ok(Self::All)
        } else if subagent {
            Ok(Self::Subagent)
        } else {
            Ok(Self::Interactive)
        }
    }
}

impl std::fmt::Display for SessionMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Interactive => write!(f, "interactive"),
            Self::Subagent => write!(f, "subagent"),
            Self::All => write!(f, "all"),
        }
    }
}

/// List sessions filtered by mode.
pub(crate) fn list_sessions_by_mode(
    source: &dyn SessionSource,
    project: Option<&Path>,
    mode: &SessionMode,
) -> Vec<SessionFile> {
    let root = source.sessions_root(project);
    let all = source.discover(&root).unwrap_or_default();
    match mode {
        SessionMode::Interactive => all
            .into_iter()
            .filter(|r| r.parent_session_id.is_none())
            .collect(),
        SessionMode::Subagent => all
            .into_iter()
            .filter(|r| r.parent_session_id.is_some())
            .collect(),
        SessionMode::All => all,
    }
}

/// Format an age in seconds to a human-readable string.
pub(crate) fn format_age(secs: u64) -> String {
    if secs < 60 {
        format!("{}s ago", secs)
    } else if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else if secs < 86400 {
        format!("{}h ago", secs / 3600)
    } else {
        format!("{}d ago", secs / 86400)
    }
}

/// Resolve a session identifier to one or more file paths.
/// Tries literal (exact/prefix) matching first, then falls back to fuzzy matching.
/// Also searches subagent directories for agent IDs (e.g. "agent-a5c5ccc9c2b61e757").
pub(crate) fn resolve_session_paths(
    session_id: &str,
    project: Option<&Path>,
    format_name: Option<&str>,
) -> Vec<PathBuf> {
    let literal = resolve_session_paths_literal(session_id, project, format_name);
    if !literal.is_empty() {
        return literal;
    }

    // Try resolving as a subagent ID
    if let Some(path) = resolve_subagent_path(session_id, project, format_name) {
        return vec![path];
    }

    // Fuzzy fallback
    if let Some((path, matched_stem)) = resolve_session_fuzzy(session_id, project, format_name) {
        eprintln!("fuzzy match: {}", matched_stem);
        return vec![path];
    }

    Vec::new()
}

/// Try to resolve a subagent ID to its JSONL path.
/// Searches through all session subdirectories for matching agent files.
fn resolve_subagent_path(
    agent_id: &str,
    project: Option<&Path>,
    format_name: Option<&str>,
) -> Option<PathBuf> {
    let registry = FormatRegistry::new();
    let source: &dyn SessionSource = match format_name {
        Some(name) => registry.get(name)?,
        None => registry.get("claude")?,
    };

    let root = source.sessions_root(project);
    let subagent_sessions: Vec<_> = source
        .discover(&root)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.parent_session_id.is_some())
        .collect();
    for s in &subagent_sessions {
        if let Some(stem) = s.path.file_stem().and_then(|os| os.to_str())
            && (stem == agent_id || stem.starts_with(agent_id))
        {
            return Some(s.path.clone());
        }
        // Also match by agent_id field
        if let Some(ref aid) = s.agent_id
            && (aid == agent_id || aid.starts_with(agent_id))
        {
            return Some(s.path.clone());
        }
    }
    None
}

/// Resolve a session identifier using exact match or prefix only.
/// Supports: full path, session ID prefix, glob pattern.
pub(crate) fn resolve_session_paths_literal(
    session_id: &str,
    project: Option<&Path>,
    format_name: Option<&str>,
) -> Vec<PathBuf> {
    let session_path = Path::new(session_id);

    // If it's a full path, use it directly
    if session_path.is_file() {
        return vec![session_path.to_path_buf()];
    }

    // If it looks like a glob pattern, expand it
    if (session_id.contains('*') || session_id.contains('?'))
        && let Ok(entries) = glob::glob(session_id)
    {
        let paths: Vec<_> = entries
            .filter_map(|e| e.ok())
            .filter(|p| p.is_file())
            .collect();
        if !paths.is_empty() {
            return paths;
        }
    }

    // Otherwise, try to find it as a session ID in the format's directory
    let registry = FormatRegistry::new();
    let source: &dyn SessionSource = match format_name {
        Some(name) => match registry.get(name) {
            Some(f) => f,
            None => return Vec::new(),
        },
        None => match registry.get("claude") {
            Some(f) => f,
            None => return Vec::new(),
        },
    };

    let root = source.sessions_root(project);
    let sessions: Vec<_> = source
        .discover(&root)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.parent_session_id.is_none())
        .collect();

    // Match by session ID prefix (file stem)
    for s in &sessions {
        if let Some(stem) = s.path.file_stem().and_then(|s| s.to_str())
            && (stem == session_id || stem.starts_with(session_id))
        {
            return vec![s.path.clone()];
        }
    }

    // No match
    Vec::new()
}

/// Fuzzy-match a session identifier against all session file stems.
/// Returns the best match (highest score) along with the matched stem.
fn resolve_session_fuzzy(
    session_id: &str,
    project: Option<&Path>,
    format_name: Option<&str>,
) -> Option<(PathBuf, String)> {
    let registry = FormatRegistry::new();
    let source: &dyn SessionSource = match format_name {
        Some(name) => registry.get(name)?,
        None => registry.get("claude")?,
    };

    let root = source.sessions_root(project);
    let sessions: Vec<_> = source
        .discover(&root)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.parent_session_id.is_none())
        .collect();
    let mut matcher = Matcher::new(Config::DEFAULT);
    let pattern = Pattern::parse(session_id, CaseMatching::Ignore, Normalization::Smart);

    let mut best: Option<(PathBuf, String, u32)> = None;

    for s in &sessions {
        if let Some(stem) = s.path.file_stem().and_then(|os| os.to_str()) {
            let mut buf = Vec::new();
            if let Some(score) =
                pattern.score(nucleo_matcher::Utf32Str::new(stem, &mut buf), &mut matcher)
                && best
                    .as_ref()
                    .is_none_or(|(_, _, best_score)| score > *best_score)
            {
                best = Some((s.path.clone(), stem.to_string(), score));
            }
        }
    }

    best.map(|(path, stem, _)| (path, stem))
}

/// Check if a session file matches a grep pattern.
/// Searches through the raw JSONL content for any match.
pub(crate) fn session_matches_grep(path: &Path, pattern: &regex::Regex) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let reader = BufReader::new(file);
    for line in reader.lines().map_while(Result::ok) {
        if pattern.is_match(&line) {
            return true;
        }
    }
    false
}
