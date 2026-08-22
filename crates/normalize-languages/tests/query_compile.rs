//! Per-language checks that every registered `.scm` query compiles.
//!
//! Split out of the former single `all_registered_queries_compile` test (which
//! compiled every registered `.scm` file across all languages in one
//! `#[test]`) so that one language's broken query fails only that language's
//! test, not everyone's. Same motivation, and same split shape, as
//! `query_fixtures.rs` -> `query_<lang>.rs` in commit `33aede79`: a single
//! shared test means one agent mid-edit on `vhdl.cfg.scm` turns every other
//! agent's `cargo test` run red, even though their own language's queries are
//! fine.
//!
//! These tests require compiled grammar `.so` files in `target/grammars/`.
//! Build them with `cargo xtask build-grammars`. Without grammars present the
//! per-language tests skip gracefully (or panic, under
//! `NORMALIZE_REQUIRE_GRAMMARS=1` — see `common::require_grammar_dir`). The
//! `all_registered_languages_have_a_compile_test` meta-test below does NOT
//! depend on grammars being built: it only compares the `LANGUAGES` list
//! against the `.scm` files actually present on disk, so it always runs and
//! can't be skipped by a missing grammar build.

mod common;

#[allow(unused_imports)]
use common::*;
use normalize_languages::GrammarLoader;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Guardrail: every registered `.scm` query file must compile.
//
// This is the regression test for the class of bug fixed by af9dbc0b: a
// `.scm` file with a structurally-invalid pattern (references a node type
// that doesn't exist in the grammar, or targets syntax that's actually a
// parse error) makes `tree_sitter::Query::new` fail. Every call site that
// consumes these queries (`GrammarLoader::get_compiled_query`, and the many
// production call sites that do `Query::new(..).ok()?`) treats that failure
// as "no query" and silently produces zero results — no panic, no log, no
// error surfaced to the user. `lua.tags.scm` shipped broken for an unknown
// period of time before anything caught it, because no test compiled every
// bundled query against its real grammar; only a hand-picked subset was
// covered by `test_tags_queries_compile` and similar spot checks.
//
// The general form walks every `.scm` file physically present under
// `src/queries/` (which — per a one-time audit — is exactly the set
// reachable via `include_str!` from `grammar_loader.rs`, i.e. the full
// "registered" set), asks `GrammarLoader` for that query the same way
// production code does (`get_tags`, `get_calls`, etc.), and compiles it
// against the real grammar with the exact same `tree_sitter::Query::new`
// call production uses.
//
// It's split one `#[test]` per language below instead of one big loop, so
// adding a new `.scm` file for an *existing* language is automatically
// covered by that language's test — nothing to wire up. Adding a *new*
// language's `.scm` files requires adding its name to `LANGUAGES`; forgetting
// that step is caught by `all_registered_languages_have_a_compile_test`
// below, which fails loudly (and unconditionally — no grammar build
// required) rather than letting the new language go silently unchecked.
// ---------------------------------------------------------------------------

/// Every language with at least one registered `.scm` query file under
/// `src/queries/`, in file-stem form (matches the `{lang}` in
/// `{lang}.{purpose}.scm`) — the single source of truth for both the
/// generated per-language tests below and the meta-test that checks nothing
/// was left out.
const LANGUAGES: &[&str] = &[
    "ada",
    "agda",
    "asciidoc",
    "awk",
    "bash",
    "batch",
    "c",
    "caddy",
    "capnp",
    "clojure",
    "cmake",
    "commonlisp",
    "cpp",
    "c-sharp",
    "css",
    "d",
    "dart",
    "devicetree",
    "dockerfile",
    "elisp",
    "elixir",
    "elm",
    "erlang",
    "fish",
    "fsharp",
    "gleam",
    "glsl",
    "go",
    "graphql",
    "groovy",
    "haskell",
    "hcl",
    "hlsl",
    "html",
    "idris",
    "java",
    "javascript",
    "jinja2",
    "jq",
    "json",
    "julia",
    "kdl",
    "kotlin",
    "lean",
    "lua",
    "markdown",
    "matlab",
    "meson",
    "nginx",
    "ninja",
    "nix",
    "objc",
    "ocaml",
    "perl",
    "php",
    "powershell",
    "prolog",
    "python",
    "r",
    "rescript",
    "ruby",
    "rust",
    "scala",
    "scheme",
    "scss",
    "sql",
    "starlark",
    "svelte",
    "swift",
    "thrift",
    "tlaplus",
    "toml",
    "tsx",
    "typescript",
    "typst",
    "vb",
    "verilog",
    "vhdl",
    "vim",
    "vue",
    "wit",
    "xml",
    "yaml",
    "zig",
    "zsh",
];

/// Look up the query source for `(lang, purpose)` via the same public
/// `GrammarLoader` getter that production code calls for that query
/// purpose. Keep this in sync with the query "purposes" the loader
/// supports (tags/calls/complexity/types/imports/decorations/refactor/
/// test_regions/cfg) — a purpose present as a filename suffix under
/// `src/queries/` but missing here fails loudly below rather than being
/// silently skipped.
fn query_source_for(loader: &GrammarLoader, lang: &str, purpose: &str) -> Option<Arc<String>> {
    match purpose {
        "tags" => loader.get_tags(lang),
        "calls" => loader.get_calls(lang),
        "complexity" => loader.get_complexity(lang),
        "types" => loader.get_types(lang),
        "imports" => loader.get_imports(lang),
        "decorations" => loader.get_decorations(lang),
        "refactor" => loader.get_refactor(lang),
        "test_regions" => loader.get_test_regions(lang),
        "cfg" => loader.get_cfg(lang),
        _ => None,
    }
}

fn queries_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/queries")
}

/// Every `(lang, purpose)` pair derivable from `{lang}.{purpose}.scm`
/// filenames physically present under `src/queries/`.
fn all_registered_entries() -> Vec<(String, String)> {
    let dir = queries_dir();
    let mut entries: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", dir.display()))
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".scm")?;
            let (lang, purpose) = stem.rsplit_once('.')?;
            Some((lang.to_string(), purpose.to_string()))
        })
        .collect();
    entries.sort();
    entries
}

/// Compile every registered `.scm` query for a single language against its
/// real grammar, collecting every failure before panicking (so one broken
/// purpose doesn't hide a second broken purpose in the same language).
fn assert_language_queries_compile(lang: &str) {
    let Some(gdir) = require_grammar_dir() else {
        eprintln!("Skipping {lang} query compile: run `cargo xtask build-grammars` first");
        return;
    };
    let loader = GrammarLoader::with_paths(vec![gdir]);

    let purposes: Vec<String> = all_registered_entries()
        .into_iter()
        .filter(|(l, _)| l == lang)
        .map(|(_, purpose)| purpose)
        .collect();
    assert!(
        !purposes.is_empty(),
        "no `{lang}.*.scm` files found under {} — LANGUAGES entry '{lang}' is stale, \
         or the query files were removed/renamed",
        queries_dir().display()
    );

    let grammar = match loader.get(lang) {
        Ok(g) => g,
        Err(e) => {
            eprintln!(
                "Skipping {lang} query compile: no compiled grammar .so in the grammar dir \
                 (not a query bug, just missing grammar): {e}"
            );
            return;
        }
    };

    let mut failures = Vec::new();
    let mut compiled = 0usize;
    for purpose in &purposes {
        let query_str = match query_source_for(&loader, lang, purpose) {
            Some(q) => q,
            None => {
                failures.push(format!(
                    "{lang}.{purpose}.scm: file exists on disk but query_source_for() in \
                     this test has no getter mapped for purpose '{purpose}' — add it there"
                ));
                continue;
            }
        };
        match tree_sitter::Query::new(&grammar, &query_str) {
            Ok(_) => compiled += 1,
            Err(e) => {
                failures.push(format!("{lang}.{purpose}.scm: Query::new failed: {e}"));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of {} registered {lang} query file(s) failed to compile against the {lang} \
         grammar:\n{}",
        failures.len(),
        purposes.len(),
        failures.join("\n")
    );

    eprintln!(
        "{lang} query compile: {compiled} of {} registered query files compiled ok",
        purposes.len()
    );
}

/// Generates one `#[test] fn query_compile_<lang>()` per macro invocation, so
/// a compile failure in one language's `.scm` files fails only that
/// language's test.
macro_rules! query_compile_test {
    ($test_name:ident, $lang:literal) => {
        #[test]
        fn $test_name() {
            assert_language_queries_compile($lang);
        }
    };
}

query_compile_test!(query_compile_ada, "ada");
query_compile_test!(query_compile_agda, "agda");
query_compile_test!(query_compile_asciidoc, "asciidoc");
query_compile_test!(query_compile_awk, "awk");
query_compile_test!(query_compile_bash, "bash");
query_compile_test!(query_compile_batch, "batch");
query_compile_test!(query_compile_c, "c");
query_compile_test!(query_compile_caddy, "caddy");
query_compile_test!(query_compile_capnp, "capnp");
query_compile_test!(query_compile_clojure, "clojure");
query_compile_test!(query_compile_cmake, "cmake");
query_compile_test!(query_compile_commonlisp, "commonlisp");
query_compile_test!(query_compile_cpp, "cpp");
query_compile_test!(query_compile_c_sharp, "c-sharp");
query_compile_test!(query_compile_css, "css");
query_compile_test!(query_compile_d, "d");
query_compile_test!(query_compile_dart, "dart");
query_compile_test!(query_compile_devicetree, "devicetree");
query_compile_test!(query_compile_dockerfile, "dockerfile");
query_compile_test!(query_compile_elisp, "elisp");
query_compile_test!(query_compile_elixir, "elixir");
query_compile_test!(query_compile_elm, "elm");
query_compile_test!(query_compile_erlang, "erlang");
query_compile_test!(query_compile_fish, "fish");
query_compile_test!(query_compile_fsharp, "fsharp");
query_compile_test!(query_compile_gleam, "gleam");
query_compile_test!(query_compile_glsl, "glsl");
query_compile_test!(query_compile_go, "go");
query_compile_test!(query_compile_graphql, "graphql");
query_compile_test!(query_compile_groovy, "groovy");
query_compile_test!(query_compile_haskell, "haskell");
query_compile_test!(query_compile_hcl, "hcl");
query_compile_test!(query_compile_hlsl, "hlsl");
query_compile_test!(query_compile_html, "html");
query_compile_test!(query_compile_idris, "idris");
query_compile_test!(query_compile_java, "java");
query_compile_test!(query_compile_javascript, "javascript");
query_compile_test!(query_compile_jinja2, "jinja2");
query_compile_test!(query_compile_jq, "jq");
query_compile_test!(query_compile_json, "json");
query_compile_test!(query_compile_julia, "julia");
query_compile_test!(query_compile_kdl, "kdl");
query_compile_test!(query_compile_kotlin, "kotlin");
query_compile_test!(query_compile_lean, "lean");
query_compile_test!(query_compile_lua, "lua");
query_compile_test!(query_compile_markdown, "markdown");
query_compile_test!(query_compile_matlab, "matlab");
query_compile_test!(query_compile_meson, "meson");
query_compile_test!(query_compile_nginx, "nginx");
query_compile_test!(query_compile_ninja, "ninja");
query_compile_test!(query_compile_nix, "nix");
query_compile_test!(query_compile_objc, "objc");
query_compile_test!(query_compile_ocaml, "ocaml");
query_compile_test!(query_compile_perl, "perl");
query_compile_test!(query_compile_php, "php");
query_compile_test!(query_compile_powershell, "powershell");
query_compile_test!(query_compile_prolog, "prolog");
query_compile_test!(query_compile_python, "python");
query_compile_test!(query_compile_r, "r");
query_compile_test!(query_compile_rescript, "rescript");
query_compile_test!(query_compile_ruby, "ruby");
query_compile_test!(query_compile_rust, "rust");
query_compile_test!(query_compile_scala, "scala");
query_compile_test!(query_compile_scheme, "scheme");
query_compile_test!(query_compile_scss, "scss");
query_compile_test!(query_compile_sql, "sql");
query_compile_test!(query_compile_starlark, "starlark");
query_compile_test!(query_compile_svelte, "svelte");
query_compile_test!(query_compile_swift, "swift");
query_compile_test!(query_compile_thrift, "thrift");
query_compile_test!(query_compile_tlaplus, "tlaplus");
query_compile_test!(query_compile_toml, "toml");
query_compile_test!(query_compile_tsx, "tsx");
query_compile_test!(query_compile_typescript, "typescript");
query_compile_test!(query_compile_typst, "typst");
query_compile_test!(query_compile_vb, "vb");
query_compile_test!(query_compile_verilog, "verilog");
query_compile_test!(query_compile_vhdl, "vhdl");
query_compile_test!(query_compile_vim, "vim");
query_compile_test!(query_compile_vue, "vue");
query_compile_test!(query_compile_wit, "wit");
query_compile_test!(query_compile_xml, "xml");
query_compile_test!(query_compile_yaml, "yaml");
query_compile_test!(query_compile_zig, "zig");
query_compile_test!(query_compile_zsh, "zsh");

/// The "can't silently skip a language" guardrail: compares `LANGUAGES`
/// against the language stems actually present under `src/queries/` on disk.
/// Fails loudly (naming exactly which languages are missing on which side)
/// if they ever diverge — e.g. a new `<newlang>.tags.scm` was added without
/// adding `"<newlang>"` to `LANGUAGES` above (and thus without generating a
/// `query_compile_<newlang>` test), or a language was removed from disk but
/// left in `LANGUAGES`.
///
/// Deliberately does not need `target/grammars/` — it's a pure filesystem
/// comparison, so it always runs and can never be skipped by a missing
/// grammar build the way the per-language compile tests can.
#[test]
fn all_registered_languages_have_a_compile_test() {
    let on_disk: BTreeSet<String> = all_registered_entries()
        .into_iter()
        .map(|(lang, _)| lang)
        .collect();
    assert!(
        !on_disk.is_empty(),
        "no .scm query files found under {} — grammar_dir/CARGO_MANIFEST_DIR probably wrong",
        queries_dir().display()
    );

    let tested: BTreeSet<String> = LANGUAGES.iter().map(|s| s.to_string()).collect();

    let missing_tests: Vec<&String> = on_disk.difference(&tested).collect();
    let stale_entries: Vec<&String> = tested.difference(&on_disk).collect();

    assert!(
        missing_tests.is_empty() && stale_entries.is_empty(),
        "LANGUAGES in query_compile.rs has drifted from the .scm files under {}:\n\
         - present on disk but missing from LANGUAGES (no query_compile_<lang> test exists, \
         so this language's queries are NOT covered by this guardrail): {:?}\n\
         - present in LANGUAGES but no matching .scm file(s) on disk (stale entry, or the \
         language's queries were removed/renamed): {:?}\n\
         Add/remove the entry in LANGUAGES and its matching query_compile_test!(...) line.",
        queries_dir().display(),
        missing_tests,
        stale_entries,
    );
}
