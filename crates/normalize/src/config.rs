//! Configuration system for normalize.
//!
//! Loads config from:
//! 1. Global: ~/.config/normalize/config.toml
//! 2. Per-project: .normalize/config.toml (overrides global)
//!
//! Example config.toml:
//! ```toml
//! [daemon]
//! enabled = true
//! auto_start = true
//!
//! [index]
//! enabled = true
//!
//! [shadow]
//! enabled = true                # auto-track edits for undo/redo
//! warn_on_delete = true         # confirm before deleting symbols
//!
//! [aliases]
//! todo = ["TODO.md", "TASKS.md"]   # @todo for command targets AND filters
//! config = [".normalize/config.toml"]   # overrides built-in @config
//! vendor = ["vendor/**"]           # custom alias for filters
//! tests = []                       # disable built-in @tests
//!
//! [todo]
//! file = "TASKS.md"           # custom todo file (default: auto-detect)
//! primary_section = "Backlog" # default section for add/done/rm
//! show_all = true             # show all sections by default
//!
//! [view]
//! depth = 2                   # default tree depth (0=names, 1=signatures, 2=children)
//! line_numbers = true         # show line numbers by default
//! show_docs = true            # show full docstrings by default
//! context_files = ["README.md", "SUMMARY.md", ".context.md"]  # preamble files for directory views
//!
//! [analyze]
//! threshold = 10              # only show functions with complexity >= 10
//! compact = true              # use compact output for --overview
//!
//! [analyze.duplicates]
//! min_lines = 15              # minimum lines for duplicate detection
//!
//! [rules]
//! global-allow = ["**/tests/fixtures/**"]
//!
//! [rules.rule."rust/unwrap-in-impl"]
//! severity = "error"
//! allow = ["crates/*/src/lib.rs"]
//!
//! [[rules.sarif-tools]]
//! name = "eslint"
//! command = ["npx", "eslint", "--format", "json", "{root}"]
//!
//! [text-search]
//! limit = 50                  # default max results
//! ignore_case = true          # case-insensitive by default
//!
//! [pretty]
//! enabled = true              # auto-enable when TTY (default: auto)
//! colors = "auto"             # "auto", "always", or "never"
//! highlight = true            # syntax highlighting on signatures
//!
//! [serve]
//! fact_debounce_ms = 1500     # debounce for LSP fact diagnostics (ms)
//!
//! [walk]
//! ignore_files = [".gitignore"]  # gitignore-format files to respect (default: [".gitignore"])
//! exclude = [".git"]             # directory names to always skip (default: [".git"])
//!
//! [languages]
//! "*.m" = "matlab"              # resolve ambiguous extensions (.m, .pl, .s/.S/.asm, .conf)
//! "src/**/*.pl" = "prolog"      # glob patterns, matched against the file path
//! ```

use crate::commands::analyze::AnalyzeConfig;
use crate::commands::text_search::TextSearchConfig;
use crate::commands::view::ViewConfig;
use crate::daemon::DaemonConfig;
use crate::filter::AliasConfig;
use crate::output::PrettyConfig;
use crate::shadow::ShadowConfig;
use normalize_budget::BudgetConfig;
use normalize_ratchet::RatchetConfig;
use normalize_rules::RulesConfig;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// User-defined rule tag groups.
///
/// Tags can reference rule IDs or other tag names (including built-in tags).
/// References are resolved transitively at filter time.
///
/// Example:
/// ```toml
/// [rule-tags]
/// ci-blockers = ["security", "error-handling"]   # group of tags
/// my-checks   = ["circular-deps", "hub-file"]    # group of rule IDs
/// strict      = ["ci-blockers", "my-checks"]     # references other user tags
/// ```
#[derive(Debug, Clone, Deserialize, Serialize, Default, JsonSchema)]
#[serde(transparent)]
pub struct RuleTagsConfig(pub std::collections::HashMap<String, Vec<String>>);

/// Project-level extension/glob → language overrides (`[languages]` section).
///
/// Resolves extension collisions where two languages register the same
/// extension (`.m` MATLAB/Objective-C, `.pl` Perl/Prolog, `.s`/`.S`/`.asm`
/// GNU-asm/x86asm, `.conf` INI/Nginx) without requiring `--lang` on every
/// invocation. Keys are glob patterns matched against the file path; values
/// are language names or grammar names (case-insensitive), e.g. `"matlab"`,
/// `"prolog"`. Checked before content sniffing — see
/// [`normalize_languages::resolve_language`]. If more than one pattern
/// matches the same path, which one wins is unspecified (patterns are
/// stored in a table, not an ordered list); keep patterns non-overlapping.
///
/// Example:
/// ```toml
/// [languages]
/// "*.m" = "matlab"
/// "src/**/*.pl" = "prolog"
/// ```
#[derive(Debug, Clone, Deserialize, Serialize, Default, JsonSchema)]
#[serde(transparent)]
pub struct LanguagesConfig(pub std::collections::HashMap<String, String>);

impl LanguagesConfig {
    /// Convert to the resolver's runtime override set.
    pub fn to_overrides(&self) -> normalize_languages::LanguageOverrides {
        normalize_languages::LanguageOverrides::new(
            self.0
                .iter()
                .map(|(pattern, lang)| (pattern.clone(), lang.clone())),
        )
    }
}

/// Root configuration structure.
#[derive(Debug, Clone, Deserialize, Serialize, Default, JsonSchema, server_less::Config)]
#[serde(default)]
pub struct NormalizeConfig {
    #[param(nested)]
    pub daemon: DaemonConfig,
    #[param(nested, serde)]
    pub index: normalize_index::IndexConfig,
    #[param(nested, serde)]
    pub shadow: ShadowConfig,
    #[param(nested, serde)]
    pub aliases: AliasConfig,
    #[param(nested, serde)]
    pub view: ViewConfig,
    #[param(nested, serde)]
    pub analyze: AnalyzeConfig,
    /// Rules configuration: per-rule overrides, global-allow, and sarif-tools.
    /// Configured via `[rules]`, `[rules.rule."rule-id"]`, and `[[rules.sarif-tools]]`.
    #[param(nested, serde)]
    pub rules: RulesConfig,
    #[serde(rename = "text-search")]
    #[param(nested, file_key = "text-search")]
    pub text_search: TextSearchConfig,
    #[param(nested, serde)]
    pub pretty: PrettyConfig,
    #[param(nested)]
    pub serve: crate::serve::ServeConfig,
    /// User-defined rule tag groups (`[rule-tags]` section).
    #[serde(default, rename = "rule-tags")]
    #[param(nested, serde, file_key = "rule-tags")]
    pub rule_tags: RuleTagsConfig,
    /// Ratchet metric regression tracking (`[ratchet]` section).
    #[param(nested, serde)]
    pub ratchet: RatchetConfig,
    /// Diff-based budget tracking (`[budget]` section).
    #[param(nested, serde)]
    pub budget: BudgetConfig,
    /// Walk configuration for directory traversal (`[walk]` section).
    #[param(nested, serde)]
    pub walk: normalize_rules_config::WalkConfig,
    /// Extension/glob → language overrides (`[languages]` section), used to
    /// resolve ambiguous extensions like `.m`, `.pl`, `.s`/`.S`/`.asm`, `.conf`.
    #[param(nested, serde)]
    pub languages: LanguagesConfig,
}

impl NormalizeConfig {
    /// Bootstrap defaults — used when the project has no `.normalize/config.toml`.
    ///
    /// Distinct from [`Default`] (which is empty per Rust convention) — bootstrap
    /// has opinions. Today the only opinion is "always exclude `.git/`",
    /// which is universal: every git repo has a `.git/` directory and
    /// nothing useful lives in it.
    ///
    /// Used by:
    /// - [`NormalizeConfig::load`] as the fallback when no project config file exists
    /// - `normalize init` as the starting state for the wizard
    ///
    /// Tool-specific scratch directories (e.g. `.claude/worktrees/`) do **not**
    /// belong here — they go through the `init` detection path.
    pub fn bootstrap() -> Self {
        Self {
            walk: normalize_rules_config::WalkConfig {
                exclude: Some(vec![".git/".to_string(), ".normalize/".to_string()]),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// Load configuration for a project.
    ///
    /// Loads global config from ~/.config/normalize/config.toml,
    /// then per-project config from .normalize/config.toml (overrides global).
    /// When neither file exists, returns [`NormalizeConfig::bootstrap`] (which
    /// embeds the opinions a fresh project should start with — currently just
    /// `[walk] exclude = [".git/"]`).
    pub fn load(root: &Path) -> Self {
        let project_config = root.join(".normalize").join("config.toml");
        let global_config = Self::global_config_path();
        let project_exists = project_config.exists();
        let global_exists = global_config.as_ref().is_some_and(|p| p.exists());

        // No config files at all → use the typed bootstrap (opinionated) directly,
        // skipping the server-less Defaults source (which uses Self::default()).
        if !project_exists && !global_exists {
            return Self::bootstrap();
        }

        // Pre-parse check: if any config file contains [embeddings] (removed in
        // 0.3.0), emit a migration warning. The section is unknown to the current
        // schema and will be ignored by serde — we do not abort so that commands
        // running inside spawned git worktrees (e.g. `trend complexity`) which
        // check out historical commits with older configs still work correctly.
        for path in [Some(&project_config), global_config.as_ref()]
            .into_iter()
            .flatten()
            .filter(|p| p.exists())
        {
            if let Ok(raw) = std::fs::read_to_string(path)
                && let Ok(value) = raw.parse::<toml::Value>()
                && value.get("embeddings").is_some()
            {
                eprintln!(
                    "warning: {} contains [embeddings] which was removed in 0.3.0.\n\
                     Remove the [embeddings] section from {} to silence this warning.",
                    path.display(),
                    path.display()
                );
            }
        }

        let mut sources = vec![server_less::ConfigSource::Defaults];
        if let Some(global_path) = global_config {
            sources.push(server_less::ConfigSource::File(global_path));
        }
        sources.push(server_less::ConfigSource::File(project_config.clone()));
        let mut config = <Self as server_less::ConfigLoad>::load(&sources).unwrap_or_else(|e| {
            // Warn on parse errors so the user knows their config is being ignored.
            // Missing files are silently skipped by ConfigLoad; only real errors surface here.
            eprintln!(
                "warning: failed to load {}: {} (using defaults — run `normalize config validate` for details)",
                project_config.display(),
                e
            );
            Self::default()
        });

        // Override aliases with ancestor-directory-walking resolution.
        // The two-tier server-less load only sees global + project root;
        // ancestor walking lets subdirectories define their own aliases.
        config.aliases = normalize_config_paths::load_section_hierarchical(root, "aliases");
        normalize_filter::validate_aliases(&config.aliases);
        #[cfg(feature = "cli")]
        validate_command_aliases(&config.aliases);

        config
    }

    /// Get the global config path.
    pub fn global_config_path() -> Option<std::path::PathBuf> {
        let config_home = std::env::var("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .ok()
            .or_else(|| dirs::home_dir().map(|h| h.join(".config")))?;
        Some(config_home.join("normalize").join("config.toml"))
    }
}

/// Validate command-syntax aliases against the real CLI command tree.
///
/// Uses server-less's `CliSubcommand::cli_command()` to build the full clap
/// `Command` and tries matching the tokenized alias value against it. This
/// catches unknown subcommands and invalid flags at config-load time.
#[cfg(feature = "cli")]
fn validate_command_aliases(config: &AliasConfig) {
    use crate::filter::AliasSyntax;

    for (name, entry) in &config.entries {
        if entry.resolved_syntax() != AliasSyntax::Command {
            continue;
        }

        let cmd_str = match &entry.value {
            crate::filter::AliasValue::Single(s) => s.clone(),
            crate::filter::AliasValue::Multiple(v) => v.join(" "),
        };

        if cmd_str.is_empty() {
            continue; // Already warned by validate_aliases
        }

        let tokens = match shell_words::split(&cmd_str) {
            Ok(t) => t,
            Err(_) => continue, // Already warned by validate_aliases
        };

        if tokens.is_empty() {
            continue;
        }

        // Build the clap Command tree and try matching.
        let cmd = <crate::service::NormalizeService as server_less::CliSubcommand>::cli_command()
            .no_binary_name(true)
            .disable_help_flag(true)
            .disable_version_flag(true);

        // Use try_get_matches_from to validate without side effects.
        // We allow trailing args (the user may append more at invocation time),
        // so we use try_get_matches_from and accept TrailingArg-like failures.
        match cmd.try_get_matches_from(tokens.iter()) {
            Ok(_) => {} // Valid
            Err(e) => {
                // InvalidSubcommand and UnknownArgument are real problems.
                // Other errors (like missing required args) are expected since
                // the alias may be a partial command that gets more args appended.
                use clap::error::ErrorKind;
                match e.kind() {
                    ErrorKind::InvalidSubcommand | ErrorKind::UnknownArgument => {
                        tracing::warn!(
                            "alias @{}: command validation failed: {}",
                            name,
                            e.to_string().lines().next().unwrap_or("unknown error")
                        );
                    }
                    _ => {
                        // Missing required args, etc. — expected for partial commands.
                        tracing::debug!(
                            "alias @{}: partial command validation note: {}",
                            name,
                            e.to_string().lines().next().unwrap_or("")
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn test_default_config() {
        let config = NormalizeConfig::default();
        assert!(config.daemon.enabled());
        assert!(config.daemon.auto_start());
        assert!(config.index.enabled());
    }

    #[test]
    fn test_load_project_config() {
        let dir = TempDir::new().unwrap();
        let normalize_dir = dir.path().join(".normalize");
        std::fs::create_dir_all(&normalize_dir).unwrap();

        let config_path = normalize_dir.join("config.toml");
        let mut file = std::fs::File::create(&config_path).unwrap();
        writeln!(
            file,
            r#"
[daemon]
enabled = false
auto_start = false

[index]
enabled = true
"#
        )
        .unwrap();

        let config = NormalizeConfig::load(dir.path());
        assert!(!config.daemon.enabled());
        assert!(!config.daemon.auto_start());
        assert!(config.index.enabled());
    }

    #[test]
    fn test_partial_config() {
        let dir = TempDir::new().unwrap();
        let normalize_dir = dir.path().join(".normalize");
        std::fs::create_dir_all(&normalize_dir).unwrap();

        let config_path = normalize_dir.join("config.toml");
        let mut file = std::fs::File::create(&config_path).unwrap();
        writeln!(
            file,
            r#"
[daemon]
auto_start = false
"#
        )
        .unwrap();

        let config = NormalizeConfig::load(dir.path());
        // enabled is None (not specified), accessor returns true
        assert!(config.daemon.enabled());
        assert!(!config.daemon.auto_start());
    }

    #[test]
    fn test_aliases_config() {
        let dir = TempDir::new().unwrap();
        let normalize_dir = dir.path().join(".normalize");
        std::fs::create_dir_all(&normalize_dir).unwrap();

        let config_path = normalize_dir.join("config.toml");
        let mut file = std::fs::File::create(&config_path).unwrap();
        writeln!(
            file,
            r#"
[aliases]
tests = ["my_tests/**"]
vendor = ["vendor/**", "third_party/**"]
config = []
"#
        )
        .unwrap();

        let config = NormalizeConfig::load(dir.path());

        // Legacy format: arrays are deserialized as glob aliases
        let tests = config.aliases.entries.get("tests").expect("tests alias");
        assert_eq!(tests.syntax, Some(crate::filter::AliasSyntax::Glob));
        assert_eq!(
            tests.value,
            crate::filter::AliasValue::Multiple(vec!["my_tests/**".to_string()])
        );

        let vendor = config.aliases.entries.get("vendor").expect("vendor alias");
        assert_eq!(
            vendor.value,
            crate::filter::AliasValue::Multiple(vec![
                "vendor/**".to_string(),
                "third_party/**".to_string()
            ])
        );

        // Empty array disables alias
        let cfg = config.aliases.entries.get("config").expect("config alias");
        assert!(cfg.value.is_empty());
    }

    #[test]
    fn test_global_project_layering() {
        // Global sets enabled=false; project only sets auto_start=true.
        // Config::load(File(global), File(project)) must preserve enabled=false.
        use server_less::{ConfigLoad, ConfigSource};

        let tmp = TempDir::new().unwrap();
        let global = tmp.path().join("global.toml");
        let project_dir = tmp.path().join("project");
        std::fs::create_dir_all(project_dir.join(".normalize")).unwrap();
        let project = project_dir.join(".normalize").join("config.toml");

        std::fs::write(&global, "[daemon]\nenabled = false\n").unwrap();
        std::fs::write(&project, "[daemon]\nauto_start = true\n").unwrap();

        let config = <NormalizeConfig as ConfigLoad>::load(&[
            ConfigSource::Defaults,
            ConfigSource::File(global),
            ConfigSource::File(project),
        ])
        .unwrap_or_default();

        // enabled=false must come from global, not be reset by project's absent field
        assert!(!config.daemon.enabled());
        // auto_start=true must come from project
        assert!(config.daemon.auto_start());
    }

    #[test]
    fn test_pretty_config() {
        use crate::output::ColorMode;

        let dir = TempDir::new().unwrap();
        let normalize_dir = dir.path().join(".normalize");
        std::fs::create_dir_all(&normalize_dir).unwrap();

        let config_path = normalize_dir.join("config.toml");
        let mut file = std::fs::File::create(&config_path).unwrap();
        writeln!(
            file,
            r#"
[pretty]
enabled = true
colors = "always"
highlight = false
"#
        )
        .unwrap();

        let config = NormalizeConfig::load(dir.path());
        assert_eq!(config.pretty.enabled, Some(true));
        assert_eq!(config.pretty.colors, Some(ColorMode::Always));
        assert_eq!(config.pretty.highlight, Some(false));
        assert!(!config.pretty.highlight());
    }

    #[test]
    fn test_view_context_files_default() {
        let dir = TempDir::new().unwrap();
        let config = NormalizeConfig::load(dir.path());
        // Default: ["SUMMARY.md", ".context.md"]
        assert_eq!(
            config.view.context_files(),
            vec!["SUMMARY.md", ".context.md"]
        );
    }

    #[test]
    fn test_view_context_files_custom() {
        let dir = TempDir::new().unwrap();
        let normalize_dir = dir.path().join(".normalize");
        std::fs::create_dir_all(&normalize_dir).unwrap();

        let config_path = normalize_dir.join("config.toml");
        std::fs::write(
            &config_path,
            "[view]\ncontext_files = [\"README.md\", \"SUMMARY.md\"]\n",
        )
        .unwrap();

        let config = NormalizeConfig::load(dir.path());
        assert_eq!(config.view.context_files(), vec!["README.md", "SUMMARY.md"]);
    }

    #[test]
    fn test_walk_config_default() {
        // No .normalize/config.toml → load() returns bootstrap, which seeds
        // [walk] exclude = [".git/", ".normalize/"]. (`WalkConfig::default()` itself is empty.)
        let dir = TempDir::new().unwrap();
        let config = NormalizeConfig::load(dir.path());
        assert_eq!(config.walk.ignore_files(), vec![".gitignore"]);
        assert_eq!(config.walk.exclude(), vec![".git/", ".normalize/"]);
    }

    #[test]
    fn test_bootstrap_carries_opinions() {
        // Bootstrap has the project-startup opinions; Default does not.
        let bootstrap = NormalizeConfig::bootstrap();
        assert_eq!(bootstrap.walk.exclude(), vec![".git/", ".normalize/"]);

        let default = NormalizeConfig::default();
        assert!(default.walk.exclude().is_empty());
    }

    #[test]
    fn test_load_missing_config_returns_bootstrap() {
        let dir = TempDir::new().unwrap();
        // No .normalize/ subdirectory at all.
        let config = NormalizeConfig::load(dir.path());
        assert_eq!(config.walk.exclude(), vec![".git/", ".normalize/"]);
    }

    #[test]
    fn test_walk_config_custom() {
        let dir = TempDir::new().unwrap();
        let normalize_dir = dir.path().join(".normalize");
        std::fs::create_dir_all(&normalize_dir).unwrap();

        let config_path = normalize_dir.join("config.toml");
        std::fs::write(
            &config_path,
            r#"
[walk]
ignore_files = [".gitignore", ".npmignore"]
exclude = [".git", "node_modules", ".cache"]
"#,
        )
        .unwrap();

        let config = NormalizeConfig::load(dir.path());
        assert_eq!(config.walk.ignore_files(), vec![".gitignore", ".npmignore"]);
        assert_eq!(
            config.walk.exclude(),
            vec![".git", "node_modules", ".cache"]
        );
    }

    #[test]
    fn test_config_file_without_walk_section_still_has_daemon_baseline() {
        // Regression: a project with a config.toml that has no [walk] section
        // previously produced an empty WalkConfig (WalkConfig::default), bypassing
        // bootstrap and causing the daemon to walk into .normalize/ and spin.
        // Applying with_daemon_baseline() after load() must fix this.
        let dir = TempDir::new().unwrap();
        let normalize_dir = dir.path().join(".normalize");
        std::fs::create_dir_all(&normalize_dir).unwrap();

        // Config exists but has no [walk] section — mirrors the reproducer projects
        // (/home/me/git/private-repo and /home/me/git/pterror/fuwafuwa).
        std::fs::write(
            normalize_dir.join("config.toml"),
            r#"
[daemon]
# enabled = true

[aliases]
todo = ["TODO.md"]
"#,
        )
        .unwrap();

        let config = NormalizeConfig::load(dir.path());
        // Raw load produces empty walk config (no [walk] section → WalkConfig::default).
        // The daemon callers must apply with_daemon_baseline() — verify it adds the required entries.
        let with_baseline = config.walk.with_daemon_baseline();
        let excludes = with_baseline.exclude();
        assert!(
            excludes.contains(&".git/"),
            ".git/ must be excluded; got: {:?}",
            excludes
        );
        assert!(
            excludes.contains(&".normalize/"),
            ".normalize/ must be excluded; got: {:?}",
            excludes
        );
    }

    /// Regression: a config file with [embeddings] (removed in 0.3.0) must NOT abort.
    /// The trend commands spawn git worktrees that check out historical configs which may
    /// still contain the removed section — the load must succeed as a warning, not exit(1).
    #[test]
    fn test_embeddings_section_is_tolerated_as_warning() {
        let dir = TempDir::new().unwrap();
        let normalize_dir = dir.path().join(".normalize");
        std::fs::create_dir_all(&normalize_dir).unwrap();
        std::fs::write(
            normalize_dir.join("config.toml"),
            "[daemon]
enabled = false

[embeddings]
enabled = true
",
        )
        .unwrap();
        // Must not abort; must still load valid sections.
        let config = NormalizeConfig::load(dir.path());
        assert!(
            !config.daemon.enabled(),
            "daemon.enabled must come from the config"
        );
    }
}
