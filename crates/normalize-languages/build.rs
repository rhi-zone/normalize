//! Computes, per grammar, a fingerprint of the Rust-side extraction source that
//! backs it — `<lang>.rs`'s own content plus every module in this crate that
//! *isn't* gated behind a `lang-*` Cargo feature (`traits.rs`'s default trait
//! method bodies, `body.rs`, `registry.rs`, `ffi.rs`, ...).
//!
//! This closes the third of three holes in the extraction cache's invalidation
//! contract (see `normalize-facts/src/ca_cache.rs` for the other two: `.scm`
//! query content via `query_fingerprint`, and grammar `.so` version via
//! `GrammarLoader::grammar_version`). Before this, editing `build_signature`,
//! `node_name`, `extract_imports`, etc. in a language's Rust source changed
//! extraction output without invalidating any cached entry — the only recourse
//! was a human manually bumping `EXTRACTOR_VERSION`/`SYMBOL_CACHE_VERSIONS`,
//! which bit us for real (see `fc5155a5`, a Groovy `build_signature` fix that
//! `normalize view` didn't reflect until a version constant was hand-bumped).
//!
//! ## Why per-language, and why it's sound here
//!
//! A naive per-file hash (just `<lang>.rs`) would miss changes to shared code a
//! language relies on through a trait's *default* method body (e.g. the base
//! `Language::build_signature` in `traits.rs`) — exactly the failure mode this
//! is meant to close. The fix is to hash `<lang>.rs` *plus* every shared/common
//! file, for every language, unconditionally. That's sound as long as no two
//! language files reference each other directly (verified: none do — embedded-
//! language composition like Vue-JS or HTML-CSS goes through `EmbeddedBlock`'s
//! grammar-name string and a runtime registry lookup, not a compile-time
//! `crate::<other_lang>::` reference) and as long as the shared/gated split
//! itself is derived from the source (parsed straight out of `lib.rs`'s `mod`
//! declarations and their `#[cfg(feature = "lang-*")]` gates below) rather than
//! hand-maintained, so it can't silently drift out of sync as the module list
//! changes.
//!
//! A *fully* general reachability analysis (chasing arbitrary `use` imports,
//! resolving `pub use` re-exports symbol-by-symbol) was considered and rejected:
//! `lib.rs` re-exports most public types from the crate root (`pub use
//! traits::{Language, ...}`), so a language file's `use crate::{Language, ...}`
//! doesn't textually name the defining module — untangling that fully requires
//! real Rust name resolution, which a build script can only approximate, and an
//! approximation that silently under-includes is exactly the bug this change
//! exists to prevent. The shared/gated split sidesteps that: it doesn't need to
//! know *which* shared file a language depends on, because it includes all of
//! them unconditionally. Coarser than a true reachability graph, but correct by
//! construction rather than by heuristic.
//!
//! ## Provenance note (unlike hole 2's grammar `.so` fix)
//!
//! Rust-side extraction logic is always compiled directly into the `normalize`
//! binary — there is no out-of-band delivery path analogous to
//! `NORMALIZE_GRAMMAR_PATH` or `normalize grammars install`. So, unlike the
//! grammar `.so` version, this fingerprint never needs to travel with a
//! separately-distributed artifact; it only needs to change when the source
//! that produced the binary changes, which `rerun-if-changed` + a fresh build
//! already guarantees.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn main() {
    let src_dir = Path::new("src");
    let lib_rs_path = src_dir.join("lib.rs");
    println!("cargo:rerun-if-changed={}", lib_rs_path.display());
    let lib_rs =
        fs::read_to_string(&lib_rs_path).expect("normalize-languages/src/lib.rs must exist");

    let ModuleDeclarations {
        shared: shared_files,
        gated: gated_files,
    } = parse_module_declarations(&lib_rs);

    // Shared fingerprint: every non-language module, unconditionally, plus
    // lib.rs itself (mod declarations + crate-root re-export surface).
    let mut shared_hasher = blake3::Hasher::new();
    let mut shared_paths: Vec<String> = shared_files
        .iter()
        .map(|name| format!("{name}.rs"))
        .collect();
    shared_paths.push("lib.rs".to_string());
    shared_paths.sort();
    for rel in &shared_paths {
        let path = src_dir.join(rel);
        println!("cargo:rerun-if-changed={}", path.display());
        let content = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        // Length-prefix each file so concatenation can't collide across a
        // file-boundary shift (e.g. "ab"+"c" vs "a"+"bc").
        shared_hasher.update(rel.as_bytes());
        shared_hasher.update(&(content.len() as u64).to_le_bytes());
        shared_hasher.update(content.as_bytes());
    }
    let shared_digest = shared_hasher.finalize().to_hex()[..16].to_string();

    // Per-language fingerprint: <lang>.rs content, combined with shared_digest.
    // grammar_name() is a required (non-default) trait method, so every gated
    // language file has at least one `fn grammar_name(&self) -> &'static str {
    // "..." }` literal; a file defining multiple Language impls (e.g.
    // typescript.rs -> TypeScript + Tsx) yields multiple grammar names mapped
    // to the same file. Fail the build if a gated file has none — that means
    // this parser's assumptions about the source no longer hold, and silently
    // producing an incomplete table would reopen the exact hole this closes.
    let mut fingerprints: BTreeMap<String, String> = BTreeMap::new();
    for module in &gated_files {
        let rel = format!("{module}.rs");
        let path = src_dir.join(&rel);
        println!("cargo:rerun-if-changed={}", path.display());
        let content = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));

        let grammar_names = extract_grammar_names(&content);
        assert!(
            !grammar_names.is_empty(),
            "normalize-languages/build.rs: found no `fn grammar_name(&self) -> \
             &'static str {{ \"...\" }}` literal in src/{rel} — every module gated by a \
             `lang-*` feature must implement `Language::grammar_name`. Either this file's \
             trait impl is malformed, or this build script's extraction pattern is stale."
        );

        let mut lang_hasher = blake3::Hasher::new();
        lang_hasher.update(content.as_bytes());
        let lang_digest = lang_hasher.finalize().to_hex()[..16].to_string();
        let combined = format!("{shared_digest}-{lang_digest}");

        for grammar_name in grammar_names {
            let prior = fingerprints.insert(grammar_name.clone(), combined.clone());
            assert!(
                prior.is_none(),
                "normalize-languages/build.rs: grammar name '{grammar_name}' is returned by \
                 `grammar_name()` in more than one module — cache-key fingerprints must be \
                 keyed uniquely per grammar name."
            );
        }
    }

    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
    let mut generated = String::new();
    generated.push_str(
        "/// Generated by build.rs — see its module doc comment for how and why.\n\
         pub(crate) static LANG_SOURCE_FINGERPRINTS: &[(&str, &str)] = &[\n",
    );
    for (grammar_name, fingerprint) in &fingerprints {
        generated.push_str(&format!("    ({grammar_name:?}, {fingerprint:?}),\n"));
    }
    generated.push_str("];\n");
    fs::write(
        Path::new(&out_dir).join("lang_source_fingerprints.rs"),
        generated,
    )
    .expect("failed to write generated lang_source_fingerprints.rs");
}

/// The result of splitting `lib.rs`'s `mod`/`pub mod` declarations into
/// modules unconditionally compiled ("shared") and modules gated behind a
/// `#[cfg(feature = "lang-*")]` attribute on the immediately preceding
/// non-blank, non-comment line ("gated" — one per language).
struct ModuleDeclarations {
    shared: Vec<String>,
    gated: Vec<String>,
}

/// Parse `lib.rs`'s `mod`/`pub mod` declarations — see [`ModuleDeclarations`].
fn parse_module_declarations(lib_rs: &str) -> ModuleDeclarations {
    let mut shared = Vec::new();
    let mut gated = Vec::new();
    let mut pending_lang_gate = false;

    for raw_line in lib_rs.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#[cfg(feature = \"lang-") {
            // e.g. `#[cfg(feature = "lang-ada")]`
            if rest.contains("\")]") {
                pending_lang_gate = true;
            }
            continue;
        }
        if line.starts_with("//") {
            continue;
        }
        if line.starts_with("#[") {
            // Some other attribute (unexpected here, but don't clear the
            // pending gate — keep scanning for the mod line it precedes).
            continue;
        }

        let mod_name = line
            .strip_prefix("pub mod ")
            .or_else(|| line.strip_prefix("mod "))
            .and_then(|rest| rest.strip_suffix(';'));

        if let Some(name) = mod_name {
            if pending_lang_gate {
                gated.push(name.to_string());
            } else {
                shared.push(name.to_string());
            }
            pending_lang_gate = false;
        } else {
            // Any other statement resets a pending gate we failed to consume,
            // so a stray cfg attribute can't silently misattribute to some
            // unrelated later mod declaration.
            pending_lang_gate = false;
        }
    }

    ModuleDeclarations { shared, gated }
}

/// Extract every `grammar_name` string literal from a `Language` impl:
/// `fn grammar_name(&self) -> &'static str { "foo" }` (whitespace/newlines
/// between tokens tolerated). A file with multiple `impl Language for X`
/// blocks (e.g. typescript.rs: TypeScript + Tsx) yields multiple names.
fn extract_grammar_names(content: &str) -> Vec<String> {
    const NEEDLE: &str = "fn grammar_name(&self) -> &'static str";
    let mut names = Vec::new();
    let mut search_from = 0usize;
    while let Some(rel_idx) = content[search_from..].find(NEEDLE) {
        let start = search_from + rel_idx + NEEDLE.len();
        let tail = &content[start..];
        // Find the first string literal after the signature — that's the
        // returned value for this trivial one-line-body accessor pattern.
        if let Some(open) = tail.find('"') {
            let after_open = &tail[open + 1..];
            if let Some(close) = after_open.find('"') {
                names.push(after_open[..close].to_string());
                search_from = start + open + 1 + close + 1;
                continue;
            }
        }
        // No string literal found within the rest of the file after this
        // occurrence — stop scanning from here to avoid an infinite loop.
        break;
    }
    names
}
