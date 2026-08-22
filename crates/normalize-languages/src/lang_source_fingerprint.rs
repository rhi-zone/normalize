//! Per-grammar fingerprint of the Rust-side extraction source (as opposed to
//! `.scm` query content, covered separately) that produced it — see `build.rs`
//! for how `LANG_SOURCE_FINGERPRINTS` is computed and why the shared/per-language
//! split it's built from is sound.

include!(concat!(env!("OUT_DIR"), "/lang_source_fingerprints.rs"));

/// Fingerprint of the Rust-side extraction logic (`build_signature`, `node_name`,
/// `extract_imports`, etc.) for `grammar_name`: a hash of that language's own
/// module file combined with a hash of every module in this crate that isn't
/// gated behind a `lang-*` Cargo feature (so a change to a shared default, e.g.
/// `Language::build_signature`'s base implementation in `traits.rs`, invalidates
/// every language that relies on that default — not just the one that happens
/// to override it).
///
/// Consumers should treat `None` the same way they treat
/// `GrammarLoader::grammar_version` returning `None`: this crate has no known
/// Rust-side language implementation for `grammar_name`, so caching under a
/// fingerprint that can't prove two builds behave identically would be
/// unsound — bypass the cache for that grammar instead.
pub fn lang_source_fingerprint(grammar_name: &str) -> Option<&'static str> {
    LANG_SOURCE_FINGERPRINTS
        .iter()
        .find(|(name, _)| *name == grammar_name)
        .map(|(_, fingerprint)| *fingerprint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_grammar_returns_none() {
        assert_eq!(
            lang_source_fingerprint("totally-nonexistent-grammar-xyz-normalize-test"),
            None
        );
    }

    #[test]
    fn stable_across_calls() {
        assert_eq!(
            lang_source_fingerprint("rust"),
            lang_source_fingerprint("rust")
        );
    }

    /// The whole point of per-language fingerprinting: two different languages'
    /// own `<lang>.rs` content must produce different fingerprints, so editing
    /// (say) Groovy's `build_signature` doesn't get masked as "no change" the
    /// way a single crate-wide constant would require a human to notice and bump.
    #[test]
    fn differs_across_languages() {
        let rust = lang_source_fingerprint("rust").expect("rust must be known");
        let python = lang_source_fingerprint("python").expect("python must be known");
        let groovy = lang_source_fingerprint("groovy").expect("groovy must be known");
        assert_ne!(rust, python);
        assert_ne!(rust, groovy);
        assert_ne!(python, groovy);
    }

    /// The fingerprint format is `"{shared_digest}-{lang_digest}"` (see build.rs).
    /// The shared half must be identical across every language — it's a hash of
    /// every module in this crate that *isn't* gated behind a `lang-*` feature
    /// (traits.rs's default trait method bodies included), so a change to shared
    /// code invalidates every language's cache entry, not just the one language
    /// whose file happened to change.
    #[test]
    fn shared_prefix_is_identical_across_languages_lang_suffix_is_not() {
        let rust = lang_source_fingerprint("rust").expect("rust must be known");
        let python = lang_source_fingerprint("python").expect("python must be known");
        let (rust_shared, rust_lang) = rust.split_once('-').expect("expected shared-lang format");
        let (python_shared, python_lang) =
            python.split_once('-').expect("expected shared-lang format");
        assert_eq!(
            rust_shared, python_shared,
            "shared-infra half of the fingerprint must be the same for every language"
        );
        assert_ne!(
            rust_lang, python_lang,
            "per-language half of the fingerprint must differ between rust and python"
        );
    }

    /// Every grammar name known to the registry (i.e. every compiled-in
    /// `Language` impl) must have a fingerprint — this is what lets
    /// `ca_cache::cache_version_suffix` fold it in unconditionally rather than
    /// silently bypassing the cache for languages the build script's parser
    /// failed to pick up.
    #[test]
    fn every_supported_language_has_a_fingerprint() {
        for lang in crate::supported_languages() {
            let grammar_name = lang.grammar_name();
            assert!(
                lang_source_fingerprint(grammar_name).is_some(),
                "language {:?} (grammar {grammar_name:?}) has no lang_source_fingerprint entry",
                lang.name()
            );
        }
    }
}
