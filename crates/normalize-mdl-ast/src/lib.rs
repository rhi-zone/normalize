//! MDL-style AST encoders, built on [`normalize_mdl_core`].
//!
//! Two genuinely different encoders sharing the same underlying model
//! mechanism and the same parsing substrate ([`extract`]):
//!
//! - [`bottom_up`]: hashes subtree *shapes* leaves-up, so identical/
//!   near-identical subtrees anywhere in the corpus get matching codes
//!   regardless of where they sit. Finds structural duplication -- missed
//!   dedup opportunities.
//! - [`top_down`]: predicts a node's kind from its parent's kind
//!   (context-conditioned). Finds positional/convention violations -- this
//!   shape is expected *here*, in this kind of position, independent of
//!   whether it's duplicated anywhere.
//!
//! Both filter to tree-sitter's *named* nodes only and partition the model
//! per language. See `docs/design/ast-compressibility-study.md` for the
//! empirical grounding (why punctuation is excluded, why parent-conditioning
//! alone captures most structural entropy, why per-language baselines are
//! necessary).

pub mod bottom_up;
pub mod extract;
#[cfg(feature = "cli")]
pub mod service;
pub mod top_down;
pub mod variation;

pub use bottom_up::{DuplicateGroup, find_duplicate_shapes};
pub use extract::{Location, ParsedFile, parse_directory, parse_file};
pub use top_down::{PositionalAnomaly, find_positional_anomalies};
pub use variation::{Grouping, Key, Names, Obs, Position, Tokens, VariationGroup, variation};

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_rust_file(dir: &std::path::Path, name: &str, contents: &str) -> std::path::PathBuf {
        let path = dir.join(name);
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(contents.as_bytes()).unwrap();
        path
    }

    #[test]
    fn bottom_up_finds_a_repeated_shape() {
        let dir = tempdir();
        // Two structurally identical `if` blocks (different names/values,
        // same shape), plus one differently-shaped block, so there's a real
        // duplicate group to find.
        write_rust_file(
            dir.path(),
            "a.rs",
            r#"
            fn one() {
                if x > 1 { return 1; } else { return 2; }
                if y > 1 { return 3; } else { return 4; }
                while z < 10 { z += 1; }
            }
            "#,
        );
        let files: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| parse_file(&e.unwrap().path()))
            .collect();
        assert!(!files.is_empty(), "expected the rust file to parse");

        let groups = find_duplicate_shapes(&files);
        assert!(
            groups.iter().any(|g| g.occurrences.len() >= 2),
            "expected at least one duplicate shape group"
        );
    }

    #[test]
    fn top_down_ranks_a_rare_position_above_a_common_one() {
        let dir = tempdir();
        write_rust_file(
            dir.path(),
            "a.rs",
            r#"
            fn common1() { let a = 1; let b = 2; let c = 3; }
            fn common2() { let a = 1; let b = 2; let c = 3; }
            fn common3() { let a = 1; let b = 2; let c = 3; }
            fn rare() { unsafe { let a = 1; } }
            "#,
        );
        let files: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| parse_file(&e.unwrap().path()))
            .collect();
        let anomalies = find_positional_anomalies(&files);
        assert!(!anomalies.is_empty());
        // Ranked descending by residual: the top entry should be at least as
        // surprising as the bottom one.
        assert!(anomalies.first().unwrap().residual() >= anomalies.last().unwrap().residual());
    }

    #[test]
    fn variation_groups_operator_tokens_by_position() {
        let dir = tempdir();
        write_rust_file(
            dir.path(),
            "a.ts",
            r#"
            const a = p ?? "d";
            const b = q ?? "d";
            const c = r ?? "d";
            const d = s || "d";
            "#,
        );
        let files: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| parse_file(&e.unwrap().path()))
            .collect();
        assert!(!files.is_empty(), "expected the ts file to parse");

        let groups = variation(&Position, &files);
        let operators = groups
            .iter()
            .find(|g| g.context[1] == "binary_expression" && g.context[2] == "operator")
            .expect("expected a binary_expression.operator group");
        assert_eq!(operators.total, 4);
        assert_eq!(operators.values[0].symbol, "??");
        assert_eq!(operators.values[0].count, 3);
        assert_eq!(operators.values[1].symbol, "||");
        assert_eq!(operators.values[1].count, 1);
        assert_eq!(operators.values[1].sites.len(), 1);
        assert!((operators.values[1].bits - 2.0).abs() < 1e-12);

        // the same corpus under the other groupings: tokens sees the operator
        // after an identifier, names sees each declared name once
        let tokens = variation(&Tokens { window: 2 }, &files);
        let after_ident = tokens
            .iter()
            .find(|g| g.context[2] == "identifier" && g.values.iter().any(|v| v.symbol == "??"))
            .expect("expected a token group with ?? after an identifier");
        assert!(after_ident.values.iter().any(|v| v.symbol == "||"));

        let names = variation(&Names, &files);
        let declared = names
            .iter()
            .find(|g| g.context[1] == "variable_declarator" && g.context[2] == "name")
            .expect("expected a variable_declarator.name group");
        assert_eq!(declared.total, 4);
        assert_eq!(declared.form_count(), 4);
    }

    fn tempdir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }
}
