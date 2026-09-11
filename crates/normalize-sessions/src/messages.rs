//! Extract all messages across sessions into a flat, queryable form.

use super::list::project_from_path;
use super::sort::DefaultDir;
use super::stats::parse_date;
use crate::output::OutputFormatter;
use crate::sessions::{
    ContentBlock, FormatRegistry, SessionFile, SessionSource, TokenUsage, Turn, parse_session,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::str::FromStr;
use std::time::{Duration, SystemTime};

/// Filter for message roles.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RoleFilter {
    /// Show only user messages (default)
    #[default]
    User,
    /// Show only assistant messages
    Assistant,
    /// Show only tool messages
    Tool,
    /// Show only system messages
    System,
    /// Show all messages
    All,
}

impl FromStr for RoleFilter {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "user" => Ok(RoleFilter::User),
            "assistant" | "asst" => Ok(RoleFilter::Assistant),
            "tool" => Ok(RoleFilter::Tool),
            "system" | "sys" => Ok(RoleFilter::System),
            "all" => Ok(RoleFilter::All),
            _ => Err(format!(
                "invalid role '{}': expected 'user', 'assistant', 'tool', 'system', or 'all'",
                s
            )),
        }
    }
}

impl fmt::Display for RoleFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RoleFilter::User => write!(f, "user"),
            RoleFilter::Assistant => write!(f, "assistant"),
            RoleFilter::Tool => write!(f, "tool"),
            RoleFilter::System => write!(f, "system"),
            RoleFilter::All => write!(f, "all"),
        }
    }
}

// Re-export shared sort types so callers can import from here if needed.
pub use super::sort::{SortDir, SortKey, SortSpec};

/// The fields that can be sorted on for `sessions messages`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortField {
    /// Total token count for the turn (numeric, default desc). Falls back to char_count/4 when usage unavailable.
    Tokens,
    /// Raw character count of the message content (numeric, default desc).
    Chars,
    /// Message timestamp (date, default desc for cross-session, asc within session).
    Timestamp,
    /// Session ID / name (string, default asc).
    Session,
}

impl DefaultDir for SortField {
    fn default_dir(self) -> SortDir {
        match self {
            SortField::Tokens => SortDir::Descending,
            SortField::Chars => SortDir::Descending,
            SortField::Timestamp => SortDir::Descending,
            SortField::Session => SortDir::Ascending,
        }
    }
}

impl FromStr for SortField {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "tokens" | "token" => Ok(SortField::Tokens),
            "chars" | "char" | "characters" => Ok(SortField::Chars),
            "timestamp" | "time" | "ts" => Ok(SortField::Timestamp),
            "session" => Ok(SortField::Session),
            _ => Err(format!(
                "unknown sort field '{}': expected 'tokens', 'chars', 'timestamp', or 'session'",
                s
            )),
        }
    }
}

impl SortSpec<SortField> {
    /// Returns true if the spec is effectively a "sort by timestamp ascending" — meaning the only
    /// key is `timestamp` and the direction is `Ascending`. This drives the display mode that
    /// interleaves messages from all sessions chronologically.
    pub fn is_timestamp_asc(&self) -> bool {
        matches!(
            self.keys.as_slice(),
            [SortKey {
                field: SortField::Timestamp,
                dir: SortDir::Ascending
            }]
        )
    }

    /// Returns true if the spec contains a `timestamp` key (any direction), which means we
    /// produce a flat interleaved list rather than session-grouped output.
    pub fn has_timestamp(&self) -> bool {
        self.keys.iter().any(|k| k.field == SortField::Timestamp)
    }

    /// Apply this sort spec to a slice of `MessageRecord` in-place.
    pub fn sort_messages(&self, messages: &mut [MessageRecord]) {
        if self.keys.is_empty() {
            return;
        }
        messages.sort_by(|a, b| {
            for key in &self.keys {
                let ord = match key.field {
                    SortField::Tokens => {
                        let ta = a
                            .usage
                            .as_ref()
                            .map(|u| u.input + u.output)
                            .unwrap_or(a.char_count as u64 / 4);
                        let tb = b
                            .usage
                            .as_ref()
                            .map(|u| u.input + u.output)
                            .unwrap_or(b.char_count as u64 / 4);
                        ta.cmp(&tb)
                    }
                    SortField::Timestamp => {
                        let ts_a = a.timestamp.as_deref().unwrap_or("");
                        let ts_b = b.timestamp.as_deref().unwrap_or("");
                        ts_a.cmp(ts_b)
                    }
                    SortField::Chars => a.char_count.cmp(&b.char_count),
                    SortField::Session => a.session_id.cmp(&b.session_id),
                };
                let ord = if key.dir == SortDir::Descending {
                    ord.reverse()
                } else {
                    ord
                };
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            std::cmp::Ordering::Equal
        });
    }
}

/// A single message extracted from a session.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct MessageRecord {
    pub session_id: String,
    pub project: Option<String>,
    pub turn: usize,
    pub role: String,
    pub timestamp: Option<String>,
    pub text: String,
    pub char_count: usize,
    /// Token usage for this turn (present on assistant messages when available).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
    /// Line number within the message (0-based). Only set when --context is used with --grep.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_num: Option<usize>,
    /// Lines before the match. Only set when --context is used with --grep.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub context_before: Vec<String>,
    /// Lines after the match. Only set when --context is used with --grep.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub context_after: Vec<String>,
    /// True when this message begins a new sequence match group (gap in turn numbers from previous).
    /// Used by the formatter to emit a separator. Not serialized.
    #[serde(skip)]
    #[schemars(skip)]
    pub sequence_gap: bool,
}

/// Report containing all extracted messages.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct MessagesReport {
    pub messages: Vec<MessageRecord>,
    pub stats: MessagesStats,
    /// Present when `--limit` truncated the session list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<super::TruncationInfo>,
    /// Session files that failed to parse and were excluded.
    #[serde(skip_serializing_if = "super::is_zero_unparseable")]
    pub unparseable: super::UnparseableFiles,
    #[serde(skip)]
    #[schemars(skip)]
    pub(crate) show_usage: bool,
    /// Whether records are line-granularity matches (--context was set).
    #[serde(skip)]
    #[schemars(skip)]
    pub(crate) line_mode: bool,
    /// Parsed sort spec applied to this report.
    #[serde(skip)]
    #[schemars(skip)]
    pub(crate) sort_spec: SortSpec<SortField>,
}

/// Aggregate stats for the messages report.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct MessagesStats {
    pub total_messages: usize,
    pub total_sessions: usize,
    pub total_chars: usize,
    pub by_role: HashMap<String, usize>,
    /// Total input tokens across all assistant turns (when usage data available).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_input_tokens: Option<u64>,
    /// Total output tokens across all assistant turns (when usage data available).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_output_tokens: Option<u64>,
}

/// Extract the time portion (HH:MM:SS) from a timestamp string like "2026-03-15T15:50:02..."
/// or "2026-03-15 15:50:02".
fn ts_time(ts: &str) -> &str {
    // Timestamps are either ISO 8601 with T separator or space-separated.
    // We want just HH:MM:SS (positions 11..19 after the date part).
    let s = if ts.len() > 19 { &ts[..19] } else { ts };
    // Find separator (T or space)
    if let Some(sep_pos) = s.find(['T', ' ']) {
        let after = &s[sep_pos + 1..];
        // Take up to 8 chars (HH:MM:SS)
        if after.len() >= 8 { &after[..8] } else { after }
    } else {
        s
    }
}

/// Extract the date portion (YYYY-MM-DD) from a timestamp string.
fn ts_date(ts: &str) -> &str {
    if ts.len() > 10 { &ts[..10] } else { ts }
}

/// Role abbreviation for display in message lines.
fn role_abbrev(role: &str) -> &str {
    match role {
        "user" => "user",
        "assistant" => "asst",
        "tool" => "tool",
        "system" => "sys",
        other => other,
    }
}

impl OutputFormatter for MessagesReport {
    fn format_text(&self) -> String {
        let mut lines = Vec::new();

        if self.line_mode {
            // Line mode: group by (session_id, turn) — unchanged behaviour
            let mut last_header: Option<(String, usize)> = None;
            for msg in &self.messages {
                let id_short = if msg.session_id.len() > 8 {
                    &msg.session_id[..8]
                } else {
                    &msg.session_id
                };
                let ts = msg.timestamp.as_deref().unwrap_or("?");
                let ts_short = if ts.len() > 19 { &ts[..19] } else { ts };
                let ts_display = ts_short.replace('T', " ");

                let usage_suffix = if self.show_usage {
                    format_usage_text(msg.usage.as_ref())
                } else {
                    String::new()
                };

                let key = (msg.session_id.clone(), msg.turn);
                if last_header.as_ref() != Some(&key) {
                    if last_header.is_some() {
                        lines.push(String::new());
                    }
                    lines.push(format!(
                        "[{}] turn {} ({}, {}){}",
                        id_short, msg.turn, msg.role, ts_display, usage_suffix
                    ));
                    last_header = Some(key);
                }
                let line_num = msg.line_num.unwrap_or(0);
                for (i, ctx) in msg.context_before.iter().enumerate() {
                    let n = line_num - msg.context_before.len() + i;
                    lines.push(format!("  {:>4}-  {}", n + 1, ctx));
                }
                lines.push(format!("  {:>4}:  {}", line_num + 1, msg.text));
                for (i, ctx) in msg.context_after.iter().enumerate() {
                    lines.push(format!("  {:>4}-  {}", line_num + 1 + i + 1, ctx));
                }
            }
        } else if self.sort_spec.has_timestamp() {
            // Timestamp / flat mode: no session grouping; show session ID inline per message
            for (i, msg) in self.messages.iter().enumerate() {
                if i > 0 {
                    lines.push("---".to_string());
                }
                let id_short = if msg.session_id.len() > 8 {
                    &msg.session_id[..8]
                } else {
                    &msg.session_id
                };
                let ts = msg.timestamp.as_deref().unwrap_or("?");
                let ts_short = if ts.len() > 19 { &ts[..19] } else { ts };
                let ts_display = ts_short.replace('T', " ");
                let abbrev = role_abbrev(&msg.role);
                let usage_suffix = if self.show_usage {
                    format_usage_text(msg.usage.as_ref())
                } else {
                    String::new()
                };
                lines.push(format!(
                    "[{}] [{}] {}{}  {}",
                    id_short, abbrev, ts_display, usage_suffix, msg.text
                ));
            }
        } else {
            // Normal mode: group consecutive messages by session_id
            let mut last_session: Option<String> = None;
            let mut last_date: Option<String> = None;
            for msg in &self.messages {
                let id_short = if msg.session_id.len() > 8 {
                    &msg.session_id[..8]
                } else {
                    &msg.session_id
                };

                // Emit session header when session changes
                if last_session.as_deref() != Some(&msg.session_id) {
                    if last_session.is_some() {
                        lines.push(String::new());
                    }
                    let ts = msg.timestamp.as_deref().unwrap_or("?");
                    let date = ts_date(ts);
                    let project = msg.project.as_deref().unwrap_or("");
                    lines.push(format!("[{}] {}  {}", id_short, project, date));
                    last_session = Some(msg.session_id.clone());
                    last_date = Some(date.to_owned());
                } else if msg.sequence_gap {
                    // Gap between separate sequence match groups within the same session
                    lines.push(String::new());
                    lines.push("~~~ (gap) ~~~".to_string());
                } else {
                    // Separator between consecutive messages within the same session
                    lines.push("---".to_string());
                }

                let ts = msg.timestamp.as_deref().unwrap_or("?");
                let date = ts_date(ts);
                let time = ts_time(ts);
                let ts_part = if last_date.as_deref() != Some(date) {
                    last_date = Some(date.to_owned());
                    format!("{} {}", date, time)
                } else {
                    time.to_owned()
                };
                let abbrev = role_abbrev(&msg.role);
                let usage_suffix = if self.show_usage {
                    format_usage_text(msg.usage.as_ref())
                } else {
                    String::new()
                };
                lines.push(format!(
                    "  [{}] {}{}  {}",
                    abbrev, ts_part, usage_suffix, msg.text
                ));
            }
        }

        // Summary line
        let role_summary: Vec<String> = {
            let mut pairs: Vec<_> = self.stats.by_role.iter().collect();
            pairs.sort_by_key(|(k, _)| (*k).clone());
            pairs.iter().map(|(k, v)| format!("{}: {}", k, v)).collect()
        };
        let token_summary = if self.show_usage {
            match (
                self.stats.total_input_tokens,
                self.stats.total_output_tokens,
            ) {
                (Some(i), Some(o)) => format!(" | tokens: in={} out={}", i, o),
                _ => String::new(),
            }
        } else {
            String::new()
        };
        lines.push(format!(
            "--- {} messages from {} sessions ({}){} ---",
            self.stats.total_messages,
            self.stats.total_sessions,
            role_summary.join(", "),
            token_summary,
        ));
        if let Some(ref t) = self.truncated {
            lines.push(t.notice());
        }
        if let Some(notice) = self.unparseable.notice() {
            lines.push(notice);
        }

        lines.join("\n")
    }

    fn format_pretty(&self) -> String {
        let mut lines = Vec::new();

        if self.line_mode {
            // Line mode: group by (session_id, turn) — unchanged behaviour
            let mut last_header: Option<(String, usize)> = None;
            for msg in &self.messages {
                let id_short = if msg.session_id.len() > 8 {
                    &msg.session_id[..8]
                } else {
                    &msg.session_id
                };
                let ts = msg.timestamp.as_deref().unwrap_or("?");
                let ts_short = if ts.len() > 19 { &ts[..19] } else { ts };
                let ts_display = ts_short.replace('T', " ");

                let role_badge = match msg.role.as_str() {
                    "user" => "\x1b[34m[user]\x1b[0m",
                    "assistant" => "\x1b[32m[asst]\x1b[0m",
                    "system" => "\x1b[33m[sys]\x1b[0m",
                    "tool" => "\x1b[35m[tool]\x1b[0m",
                    r => r,
                };

                let project_tag = msg
                    .project
                    .as_deref()
                    .map(|p| format!(" \x1b[36m{}\x1b[0m", p))
                    .unwrap_or_default();

                let usage_tag = if self.show_usage {
                    format_usage_pretty(msg.usage.as_ref())
                } else {
                    String::new()
                };

                let key = (msg.session_id.clone(), msg.turn);
                if last_header.as_ref() != Some(&key) {
                    if last_header.is_some() {
                        lines.push(String::new());
                    }
                    lines.push(format!(
                        "\x1b[33m{}\x1b[0m {} \x1b[90m{}\x1b[0m{}{}",
                        id_short, role_badge, ts_display, project_tag, usage_tag
                    ));
                    last_header = Some(key);
                }
                let line_num = msg.line_num.unwrap_or(0);
                for (i, ctx) in msg.context_before.iter().enumerate() {
                    let n = line_num - msg.context_before.len() + i;
                    lines.push(format!("  \x1b[90m{:>4}-  {}\x1b[0m", n + 1, ctx));
                }
                lines.push(format!(
                    "  \x1b[32m{:>4}\x1b[0m:  {}",
                    line_num + 1,
                    msg.text
                ));
                for (i, ctx) in msg.context_after.iter().enumerate() {
                    lines.push(format!(
                        "  \x1b[90m{:>4}-  {}\x1b[0m",
                        line_num + 1 + i + 1,
                        ctx
                    ));
                }
            }
        } else if self.sort_spec.has_timestamp() {
            // Timestamp / flat mode: no session grouping; show session ID inline per message
            for msg in &self.messages {
                let id_short = if msg.session_id.len() > 8 {
                    &msg.session_id[..8]
                } else {
                    &msg.session_id
                };
                let ts = msg.timestamp.as_deref().unwrap_or("?");
                let ts_short = if ts.len() > 19 { &ts[..19] } else { ts };
                let ts_display = ts_short.replace('T', " ");
                let role_badge = match msg.role.as_str() {
                    "user" => "\x1b[34m[user]\x1b[0m",
                    "assistant" => "\x1b[32m[asst]\x1b[0m",
                    "system" => "\x1b[33m[sys]\x1b[0m",
                    "tool" => "\x1b[35m[tool]\x1b[0m",
                    r => r,
                };
                let usage_tag = if self.show_usage {
                    format_usage_pretty(msg.usage.as_ref())
                } else {
                    String::new()
                };
                lines.push(format!(
                    "\x1b[33m{}\x1b[0m {} \x1b[90m{}\x1b[0m{}  {}",
                    id_short, role_badge, ts_display, usage_tag, msg.text
                ));
            }
        } else {
            // Normal mode: group consecutive messages by session_id
            let mut last_session: Option<String> = None;
            let mut last_date: Option<String> = None;
            for msg in &self.messages {
                let id_short = if msg.session_id.len() > 8 {
                    &msg.session_id[..8]
                } else {
                    &msg.session_id
                };

                // Emit session header when session changes
                if last_session.as_deref() != Some(&msg.session_id) {
                    if last_session.is_some() {
                        lines.push(String::new());
                    }
                    let ts = msg.timestamp.as_deref().unwrap_or("?");
                    let date = ts_date(ts);
                    let project = msg.project.as_deref().unwrap_or("");
                    lines.push(format!(
                        "\x1b[33m[{}]\x1b[0m \x1b[36m{}\x1b[0m  \x1b[90m{}\x1b[0m",
                        id_short, project, date
                    ));
                    last_session = Some(msg.session_id.clone());
                    last_date = Some(date.to_owned());
                }

                let ts = msg.timestamp.as_deref().unwrap_or("?");
                let date = ts_date(ts);
                let time = ts_time(ts);
                let ts_part = if last_date.as_deref() != Some(date) {
                    last_date = Some(date.to_owned());
                    format!("{} {}", date, time)
                } else {
                    time.to_owned()
                };
                let role_badge = match msg.role.as_str() {
                    "user" => "\x1b[34m[user]\x1b[0m",
                    "assistant" => "\x1b[32m[asst]\x1b[0m",
                    "system" => "\x1b[33m[sys]\x1b[0m",
                    "tool" => "\x1b[35m[tool]\x1b[0m",
                    r => r,
                };
                let usage_tag = if self.show_usage {
                    format_usage_pretty(msg.usage.as_ref())
                } else {
                    String::new()
                };
                lines.push(format!(
                    "  {} \x1b[90m{}\x1b[0m{}  {}",
                    role_badge, ts_part, usage_tag, msg.text
                ));
            }
        }

        // Summary
        let role_summary: Vec<String> = {
            let mut pairs: Vec<_> = self.stats.by_role.iter().collect();
            pairs.sort_by_key(|(k, _)| (*k).clone());
            pairs.iter().map(|(k, v)| format!("{}: {}", k, v)).collect()
        };
        let token_summary = if self.show_usage {
            match (
                self.stats.total_input_tokens,
                self.stats.total_output_tokens,
            ) {
                (Some(i), Some(o)) => format!(" | \x1b[33mtokens:\x1b[0m in={} out={}", i, o),
                _ => String::new(),
            }
        } else {
            String::new()
        };
        lines.push(format!(
            "\x1b[1m--- {} messages from {} sessions ({}){} ---\x1b[0m",
            self.stats.total_messages,
            self.stats.total_sessions,
            role_summary.join(", "),
            token_summary,
        ));
        if let Some(ref t) = self.truncated {
            lines.push(format!("\x1b[90m{}\x1b[0m", t.notice()));
        }
        if let Some(notice) = self.unparseable.notice() {
            lines.push(format!("\x1b[33m{notice}\x1b[0m"));
        }

        lines.join("\n")
    }
}

/// Format a tool use as a yaml-esque multi-line block:
///
/// ```text
/// ToolName
///   key: value
///   key2: value2
/// ```
///
/// String values are shown bare (no quotes). Numbers, bools, null, arrays,
/// and nested objects fall back to compact JSON.
fn format_tool_use(name: &str, input: &serde_json::Value) -> String {
    match input {
        serde_json::Value::Object(map) if !map.is_empty() => {
            let params: String = map
                .iter()
                .map(|(k, v)| {
                    let val = match v {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    format!("\n  {}: {}", k, val)
                })
                .collect();
            format!("{}{}", name, params)
        }
        serde_json::Value::Object(_) => name.to_string(),
        other => format!("{}\n  {}", name, other),
    }
}

/// Format usage as a compact text suffix: ` [in:1234 out:567]`
fn format_usage_text(usage: Option<&TokenUsage>) -> String {
    let Some(u) = usage else {
        return String::new();
    };
    let mut parts = vec![format!("in:{}", u.input), format!("out:{}", u.output)];
    if let Some(cr) = u.cache_read.filter(|&v| v > 0) {
        parts.push(format!("cache_read:{}", cr));
    }
    if let Some(cc) = u.cache_create.filter(|&v| v > 0) {
        parts.push(format!("cache_create:{}", cc));
    }
    format!(" [{}]", parts.join(" "))
}

/// Format usage as a colored pretty tag for terminal output.
fn format_usage_pretty(usage: Option<&TokenUsage>) -> String {
    let Some(u) = usage else {
        return String::new();
    };
    let mut parts = vec![
        format!("\x1b[33min:{}\x1b[0m", u.input),
        format!("\x1b[32mout:{}\x1b[0m", u.output),
    ];
    if let Some(cr) = u.cache_read.filter(|&v| v > 0) {
        parts.push(format!("\x1b[36mcache_read:{}\x1b[0m", cr));
    }
    if let Some(cc) = u.cache_create.filter(|&v| v > 0) {
        parts.push(format!("\x1b[35mcache_create:{}\x1b[0m", cc));
    }
    format!(" \x1b[90m[{}]\x1b[0m", parts.join(" "))
}

/// Check whether a tool name matches a pattern (case-insensitive prefix match).
fn tool_name_matches(name: &str, pattern: &str) -> bool {
    name.to_lowercase().starts_with(&pattern.to_lowercase())
}

/// Returns true if the turn passes all turn-level filters.
fn turn_passes_filters(
    turn: &Turn,
    turn_idx: usize,
    turn_range: Option<(usize, usize)>,
    has_tool: Option<&str>,
    errors_only: bool,
) -> bool {
    // Turn range filter.
    if let Some((start, end)) = turn_range
        && (turn_idx < start || turn_idx > end)
    {
        return false;
    }
    // --has-tool: at least one ToolUse block in the turn matching the pattern.
    if let Some(tool_pat) = has_tool {
        let has = turn.messages.iter().any(|m| {
            m.content.iter().any(|c| {
                matches!(c, ContentBlock::ToolUse { name, .. }
                    if tool_name_matches(name, tool_pat))
            })
        });
        if !has {
            return false;
        }
    }
    // --errors-only: at least one ToolResult with is_error=true.
    if errors_only {
        let has_error = turn.messages.iter().any(|m| {
            m.content
                .iter()
                .any(|c| matches!(c, ContentBlock::ToolResult { is_error: true, .. }))
        });
        if !has_error {
            return false;
        }
    }
    true
}

/// Given a session's turns and a tool call sequence pattern, return a sorted, deduplicated
/// set of turn indices that should be included in the output (matching turns plus context).
fn find_sequence_turn_indices(
    turns: &[Turn],
    pattern: &[String],
    context_turns: usize,
) -> Vec<usize> {
    if pattern.is_empty() {
        return Vec::new();
    }

    // Flatten all tool-use calls from the session into (turn_idx, tool_name) pairs.
    let tool_calls: Vec<(usize, String)> = turns
        .iter()
        .enumerate()
        .flat_map(|(turn_idx, turn)| {
            turn.messages.iter().flat_map(move |msg| {
                msg.content.iter().filter_map(move |block| {
                    if let ContentBlock::ToolUse { name, .. } = block {
                        Some((turn_idx, name.clone()))
                    } else {
                        None
                    }
                })
            })
        })
        .collect();

    let n = pattern.len();
    if tool_calls.len() < n {
        return Vec::new();
    }

    // Find all starting positions where the subsequence matches.
    let mut matched_turn_indices: Vec<usize> = Vec::new();
    for start in 0..=(tool_calls.len() - n) {
        let window = &tool_calls[start..start + n];
        if window
            .iter()
            .zip(pattern.iter())
            .all(|((_, name), pat)| tool_name_matches(name, pat))
        {
            // Collect the turn indices covered by this match window.
            for (turn_idx, _) in window {
                matched_turn_indices.push(*turn_idx);
            }
        }
    }

    if matched_turn_indices.is_empty() {
        return Vec::new();
    }

    // Deduplicate matched turns, then expand with context.
    matched_turn_indices.sort_unstable();
    matched_turn_indices.dedup();

    let total_turns = turns.len();
    let mut result: Vec<usize> = Vec::new();
    for &turn_idx in &matched_turn_indices {
        let lo = turn_idx.saturating_sub(context_turns);
        let hi = (turn_idx + context_turns + 1).min(total_turns);
        for i in lo..hi {
            result.push(i);
        }
    }
    result.sort_unstable();
    result.dedup();
    result
}

/// Build a messages report by extracting messages from sessions.
#[allow(clippy::too_many_arguments)]
pub fn build_messages_report(
    root: Option<&Path>,
    limit: usize,
    format_name: Option<&str>,
    role: RoleFilter,
    grep: Option<&str>,
    days: Option<u32>,
    since: Option<&str>,
    until: Option<&str>,
    project_filter: Option<&Path>,
    all_projects: bool,
    session_filter: Option<&str>,
    show_usage: bool,
    sort: Option<&str>,
    context_lines: usize,
    mode: &super::SessionMode,
    agent_type: Option<&str>,
    sequence: Option<&[String]>,
    context_turns: usize,
    has_tool: Option<&str>,
    errors_only: bool,
    exclude_interrupted: bool,
    turn_range: Option<(usize, usize)>,
    min_chars: Option<usize>,
    max_chars: Option<usize>,
) -> Result<MessagesReport, String> {
    use super::stats::list_all_project_sessions_by_mode;

    let sort_spec = match sort {
        Some(s) => SortSpec::parse(s)?,
        None => SortSpec::default(),
    };

    let registry = FormatRegistry::new();
    let source: &dyn SessionSource = match format_name {
        Some(name) => registry
            .get(name)
            .ok_or_else(|| format!("Unknown format: {}", name))?,
        None => registry.get("claude").ok_or_else(|| {
            "Claude format not available (compile with feature = format-claude)".to_string()
        })?,
    };

    let grep_re = grep
        .map(|p| regex::Regex::new(p).map_err(|_| format!("Invalid grep pattern: {}", p)))
        .transpose()?;

    let mut sessions: Vec<SessionFile> = if all_projects {
        list_all_project_sessions_by_mode(source, mode)
    } else {
        let proj = project_filter.or(root);
        super::list_sessions_by_mode(source, proj, mode)
    };

    // Session ID filtering
    if let Some(sid) = session_filter {
        sessions.retain(|s| {
            s.path
                .file_stem()
                .and_then(|n| n.to_str())
                .map(|n| n == sid || n.starts_with(sid))
                .unwrap_or(false)
        });
    }

    // Date filtering
    let now = SystemTime::now();
    if let Some(d) = days {
        let since_time = now - Duration::from_secs(d as u64 * 86400);
        sessions.retain(|s| s.mtime >= since_time);
    }
    if let Some(s) = since {
        if let Some(since_time) = parse_date(s) {
            sessions.retain(|s| s.mtime >= since_time);
        } else {
            return Err(format!("Invalid date format: {} (use YYYY-MM-DD)", s));
        }
    }
    if let Some(u) = until {
        if let Some(until_time) = parse_date(u) {
            let until_time = until_time + Duration::from_secs(86400);
            sessions.retain(|s| s.mtime <= until_time);
        } else {
            return Err(format!("Invalid date format: {} (use YYYY-MM-DD)", u));
        }
    }

    // Agent type filtering (case-insensitive match on subagent_type)
    if let Some(at) = agent_type {
        let at_lower = at.to_lowercase();
        sessions.retain(|s| {
            s.subagent_type
                .as_deref()
                .is_some_and(|t| t.to_lowercase() == at_lower)
        });
    }

    sessions.sort_by_key(|b| std::cmp::Reverse(b.mtime));
    // When an explicit --sort is given we must load ALL sessions first so the
    // sort is global, then apply a message-level limit afterwards.  Session-level
    // truncation by recency is only correct for the default (no --sort) ordering.
    let apply_session_limit = !sort_spec.explicit_sort;
    let total_before_limit = sessions.len();
    let session_truncated = if apply_session_limit && session_filter.is_none() && limit > 0 {
        sessions.truncate(limit);
        super::TruncationInfo::if_truncated(total_before_limit, limit)
    } else {
        None
    };

    if sessions.is_empty() {
        return Err("No sessions found".to_string());
    }

    let mut messages = Vec::new();
    let mut session_count = 0;
    let mut unparseable = super::UnparseableFiles::default();

    for sf in &sessions {
        let session = match parse_session(&sf.path) {
            Ok(s) => s,
            Err(_) => {
                unparseable.push(sf.path.clone());
                continue;
            }
        };
        session_count += 1;

        let session_id = session
            .metadata
            .session_id
            .clone()
            .or_else(|| {
                sf.path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(String::from)
            })
            .unwrap_or_default();
        let project = project_from_path(&sf.path);

        // When --sequence is set, determine which turns to include (matched + context).
        let sequence_turn_set: Option<std::collections::HashSet<usize>> = sequence.map(|pat| {
            find_sequence_turn_indices(&session.turns, pat, context_turns)
                .into_iter()
                .collect()
        });

        for (turn_idx, turn) in session.turns.iter().enumerate() {
            // Sequence filter: skip turns not in the matched set.
            if let Some(ref turn_set) = sequence_turn_set
                && !turn_set.contains(&turn_idx)
            {
                continue;
            }

            // Turn-level filters (range, has-tool, errors-only).
            if !turn_passes_filters(turn, turn_idx, turn_range, has_tool, errors_only) {
                continue;
            }

            for msg in &turn.messages {
                // Role filter
                let role_str = msg.role.to_string();
                match role {
                    RoleFilter::All => {}
                    RoleFilter::User => {
                        if role_str != "user" {
                            continue;
                        }
                    }
                    RoleFilter::Assistant => {
                        if role_str != "assistant" {
                            continue;
                        }
                    }
                    RoleFilter::Tool => {
                        if role_str != "tool" {
                            continue;
                        }
                    }
                    RoleFilter::System => {
                        if role_str != "system" {
                            continue;
                        }
                    }
                }

                // Extract text from content blocks
                let text: String = msg
                    .content
                    .iter()
                    .map(|c| match c {
                        ContentBlock::Text { text } => text.clone(),
                        ContentBlock::ToolResult { content, .. } => content.clone(),
                        ContentBlock::ToolUse { name, input, .. } => format_tool_use(name, input),
                        ContentBlock::Thinking { text } => text.clone(),
                    })
                    .collect::<Vec<_>>()
                    .join("\n");

                if text.is_empty() {
                    continue;
                }

                // --exclude-interrupted filter: skip messages that are just an interruption notice.
                if exclude_interrupted && text.contains("[Request interrupted by user]") {
                    continue;
                }

                // --min-chars / --max-chars filters
                if let Some(min) = min_chars
                    && text.len() < min
                {
                    continue;
                }
                if let Some(max) = max_chars
                    && text.len() > max
                {
                    continue;
                }

                // Grep filter
                if let Some(ref re) = grep_re
                    && !re.is_match(&text)
                {
                    continue;
                }

                // Token usage: attach to user messages (the trigger) and the first
                // assistant message. This way --role user (default) shows cost-per-prompt,
                // and --role assistant shows cost-per-response.
                let usage = if role_str == "user" || role_str == "assistant" {
                    turn.token_usage.clone()
                } else {
                    None
                };

                if context_lines > 0 {
                    // Line-mode: emit one record per matching line with context
                    let re = grep_re.as_ref().expect("context_lines > 0 requires --grep");
                    let msg_lines: Vec<&str> = text.lines().collect();
                    for (line_idx, line) in msg_lines.iter().enumerate() {
                        if !re.is_match(line) {
                            continue;
                        }
                        let before_start = line_idx.saturating_sub(context_lines);
                        let context_before: Vec<String> = msg_lines[before_start..line_idx]
                            .iter()
                            .map(|s| s.to_string())
                            .collect();
                        let after_end = (line_idx + 1 + context_lines).min(msg_lines.len());
                        let context_after: Vec<String> = msg_lines[line_idx + 1..after_end]
                            .iter()
                            .map(|s| s.to_string())
                            .collect();
                        messages.push(MessageRecord {
                            session_id: session_id.clone(),
                            project: project.clone(),
                            turn: turn_idx,
                            role: role_str.clone(),
                            timestamp: msg.timestamp.clone(),
                            char_count: line.len(),
                            text: line.to_string(),
                            usage: usage.clone(),
                            line_num: Some(line_idx),
                            context_before,
                            context_after,
                            sequence_gap: false,
                        });
                    }
                } else {
                    // Normal mode: emit one record per message
                    messages.push(MessageRecord {
                        session_id: session_id.clone(),
                        project: project.clone(),
                        turn: turn_idx,
                        role: role_str,
                        timestamp: msg.timestamp.clone(),
                        char_count: text.len(),
                        text: text.trim().to_string(),
                        usage,
                        line_num: None,
                        context_before: Vec::new(),
                        context_after: Vec::new(),
                        sequence_gap: false,
                    });
                }
            }
        }
    }

    // Mark sequence gaps: within the same session, non-consecutive turn numbers indicate
    // a gap between separate match groups. Used by the formatter to emit separators.
    if sequence.is_some() {
        for i in 1..messages.len() {
            let same_session = messages[i].session_id == messages[i - 1].session_id;
            let turn_gap = messages[i].turn > messages[i - 1].turn + 1;
            if same_session && turn_gap {
                messages[i].sequence_gap = true;
            }
        }
    }

    // Apply sort spec
    sort_spec.sort_messages(&mut messages);

    // When --sort was explicitly given, apply message-level limit now (after global sort).
    let truncated = if sort_spec.explicit_sort && limit > 0 {
        let total_msgs = messages.len();
        messages.truncate(limit);
        super::TruncationInfo::if_truncated(total_msgs, limit)
    } else {
        session_truncated
    };

    // Build stats
    let mut by_role: HashMap<String, usize> = HashMap::new();
    let mut total_chars = 0;
    let mut total_input_tokens = 0u64;
    let mut total_output_tokens = 0u64;
    let mut has_token_data = false;
    for msg in &messages {
        *by_role.entry(msg.role.clone()).or_insert(0) += 1;
        total_chars += msg.char_count;
        if let Some(ref u) = msg.usage {
            total_input_tokens += u.input;
            total_output_tokens += u.output;
            has_token_data = true;
        }
    }

    let stats = MessagesStats {
        total_messages: messages.len(),
        total_sessions: session_count,
        total_chars,
        by_role,
        total_input_tokens: has_token_data.then_some(total_input_tokens),
        total_output_tokens: has_token_data.then_some(total_output_tokens),
    };

    Ok(MessagesReport {
        messages,
        stats,
        truncated,
        unparseable,
        show_usage,
        line_mode: context_lines > 0,
        sort_spec,
    })
}
