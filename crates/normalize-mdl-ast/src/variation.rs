//! Variation report over a parsed corpus: every position in the tree is a
//! group, every node kind (or literal token) that appears there is a value.
//!
//! The group is `(grammar, parent kind, field name)`. Unlike
//! [`crate::top_down`], this also observes anonymous tokens that sit in a
//! named field (operators, labelled keywords), so
//! operator and keyword tokens are observed too: `??` versus `||` under a
//! variable initializer, `function` versus `const` after `export`, braces
//! versus a bare statement as an `if` body. Those tokens are where much of
//! the real form-choice variation lives, and they only make sense as values
//! once the field name is part of the group (an `operator` field is a
//! different place from a `left` field under the same parent).
//!
//! The output is [`normalize_mdl_core::report`] applied to those
//! observations: per group, the distribution of values with the sites of
//! each minority value, ordered by minority bits. No threshold.

use std::path::Path;

use normalize_mdl_core::{GroupReport, Observation};
use tree_sitter::Node;

use crate::extract::{Location, ParsedFile};

/// `(grammar, parent_kind, field_name)`. `field_name` is `""` when the
/// child sits in no named field.
pub type Context = (&'static str, &'static str, &'static str);

/// A group in the variation report, keyed by position, valued by node kind
/// (or, for anonymous nodes, the literal token text).
pub type VariationGroup = GroupReport<Context, &'static str, Location>;

/// Collect one observation per node (named or not) below the root of each
/// file, then group and cost them.
pub fn variation(files: &[ParsedFile]) -> Vec<VariationGroup> {
    let mut observations: Vec<Observation<Context, &'static str, Location>> = Vec::new();
    for file in files {
        collect_into(
            file.tree.root_node(),
            &file.path,
            file.grammar,
            &mut observations,
        );
    }
    normalize_mdl_core::report(&observations)
}

fn collect_into(
    node: Node,
    path: &Path,
    grammar: &'static str,
    out: &mut Vec<Observation<Context, &'static str, Location>>,
) {
    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            let child = cursor.node();
            let field = cursor.field_name().unwrap_or("");
            // An anonymous token outside any named field (brackets, commas,
            // semicolons) is required by the grammar, not chosen; it is not a
            // value. An anonymous token *in* a field (an `operator`, a
            // keyword the grammar labels) is a choice and is counted.
            if child.is_named() || !field.is_empty() {
                out.push(Observation::new(
                    Location::from_node(path, &child),
                    (grammar, node.kind(), field),
                    child.kind(),
                ));
            }
            if child.child_count() > 0 {
                collect_into(child, path, grammar, out);
            }
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}
