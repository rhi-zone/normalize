//! Variation report over a parsed corpus.
//!
//! The counting is [`normalize_mdl_core::report`]: group observations, tally
//! the values within each group, cost each at `-log2` of its share, list the
//! minority sites. What a "group" is comes from a [`Grouping`], and there is
//! no privileged one: each grouping is one way of turning a parsed file
//! into `(key, value)` observations, it sees some things and erases others,
//! and the report is run per grouping and labelled with its name. Add a
//! grouping by implementing the trait; [`all`] lists the shipped ones.

use std::path::Path;

use normalize_mdl_core::{GroupReport, Observation};
use tree_sitter::Node;

use crate::extract::{Location, ParsedFile};

/// A group key. The first element is always the grammar name so groups
/// never mix languages; the rest is up to the grouping.
pub type Key = Vec<String>;

/// One observation: which value appeared under which key, and where.
pub type Obs = Observation<Key, String, Location>;

/// A group in the variation report.
pub type VariationGroup = GroupReport<Key, String, Location>;

/// One way of turning a parsed file into observations.
pub trait Grouping {
    /// Short name used to label the report and to select it on the cli.
    fn name(&self) -> &'static str;
    /// One line on what the key and the value are.
    fn describe(&self) -> &'static str;
    /// Append every observation this grouping makes for `file`.
    fn observe(&self, file: &ParsedFile, out: &mut Vec<Obs>);
}

/// Every grouping shipped with this crate, in display order.
pub fn all() -> Vec<Box<dyn Grouping>> {
    vec![
        Box::new(Position),
        Box::new(Tokens { window: 2 }),
        Box::new(Names),
    ]
}

/// Look a shipped grouping up by name.
pub fn by_name(name: &str) -> Option<Box<dyn Grouping>> {
    all().into_iter().find(|g| g.name() == name)
}

/// Run one grouping over `files` and report it.
pub fn variation(grouping: &dyn Grouping, files: &[ParsedFile]) -> Vec<VariationGroup> {
    let mut observations: Vec<Obs> = Vec::new();
    for file in files {
        grouping.observe(file, &mut observations);
    }
    normalize_mdl_core::report(&observations)
}

// ---------------------------------------------------------------------------
// position: (grammar, parent kind, field name) -> node kind
// ---------------------------------------------------------------------------

/// Key: the parent node's kind and the field the child sits in. Value: the
/// child's kind (or, for an anonymous token in a named field, the token
/// itself). Sees form choices the grammar exposes as a labelled slot:
/// `??` versus `||` under `binary_expression.operator`, a block versus a
/// bare statement as an `if` body. Blind to anything the grammar factors as
/// two unrelated kinds, and the factoring is the grammar's, not the
/// language's.
///
/// An anonymous token outside any named field (brackets, commas,
/// semicolons) is required by the grammar, not chosen, and is not a value.
pub struct Position;

impl Grouping for Position {
    fn name(&self) -> &'static str {
        "position"
    }
    fn describe(&self) -> &'static str {
        "key: parent kind and field; value: node kind or labelled token"
    }
    fn observe(&self, file: &ParsedFile, out: &mut Vec<Obs>) {
        fn walk(node: Node, path: &Path, grammar: &str, out: &mut Vec<Obs>) {
            let mut cursor = node.walk();
            if cursor.goto_first_child() {
                loop {
                    let child = cursor.node();
                    let field = cursor.field_name().unwrap_or("");
                    if child.is_named() || !field.is_empty() {
                        out.push(Observation::new(
                            Location::from_node(path, &child),
                            vec![
                                grammar.to_string(),
                                node.kind().to_string(),
                                field.to_string(),
                            ],
                            child.kind().to_string(),
                        ));
                    }
                    if child.child_count() > 0 {
                        walk(child, path, grammar, out);
                    }
                    if !cursor.goto_next_sibling() {
                        break;
                    }
                }
            }
        }
        walk(file.tree.root_node(), &file.path, file.grammar, out);
    }
}

// ---------------------------------------------------------------------------
// tokens: (grammar, previous `window` leaf kinds) -> next leaf kind
// ---------------------------------------------------------------------------

/// Key: the kinds of the previous `window` leaf tokens in source order.
/// Value: the next leaf's kind. Uses no parent or field, so it does not
/// depend on how the grammar factors nonterminals; it sees what follows
/// what. Sees `function` versus `const` after `export`, `{` versus a
/// statement after `if (...)`. Blind to anything not visible in a short
/// window.
pub struct Tokens {
    pub window: usize,
}

impl Grouping for Tokens {
    fn name(&self) -> &'static str {
        "tokens"
    }
    fn describe(&self) -> &'static str {
        "key: the previous two leaf tokens; value: the next leaf token"
    }
    fn observe(&self, file: &ParsedFile, out: &mut Vec<Obs>) {
        let mut leaves: Vec<Node> = Vec::new();
        collect_leaves(file.tree.root_node(), &mut leaves);
        for (i, leaf) in leaves.iter().enumerate() {
            let mut key = Vec::with_capacity(self.window + 1);
            key.push(file.grammar.to_string());
            for prev in &leaves[i.saturating_sub(self.window)..i] {
                key.push(prev.kind().to_string());
            }
            while key.len() < self.window + 1 {
                key.insert(1, "<start>".to_string());
            }
            out.push(Observation::new(
                Location::from_node(&file.path, leaf),
                key,
                leaf.kind().to_string(),
            ));
        }
    }
}

fn collect_leaves<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    if node.child_count() == 0 {
        out.push(node);
        return;
    }
    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            collect_leaves(cursor.node(), out);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// names: (grammar, parent kind, field name) -> identifier text
// ---------------------------------------------------------------------------

/// Key: the parent kind and field, as for [`Position`]. Value: the text of
/// an identifier-like leaf (any leaf whose kind ends in `identifier`). This
/// is names as values: which names appear in which slot, so a name that
/// no other site in that slot uses shows up as a minority of one. Blind to
/// everything that is not a name.
pub struct Names;

impl Grouping for Names {
    fn name(&self) -> &'static str {
        "names"
    }
    fn describe(&self) -> &'static str {
        "key: parent kind and field; value: identifier text"
    }
    fn observe(&self, file: &ParsedFile, out: &mut Vec<Obs>) {
        fn walk(node: Node, file: &ParsedFile, out: &mut Vec<Obs>) {
            let mut cursor = node.walk();
            if cursor.goto_first_child() {
                loop {
                    let child = cursor.node();
                    if child.child_count() == 0 && child.kind().ends_with("identifier") {
                        if let Ok(text) = child.utf8_text(file.source.as_bytes()) {
                            let field = cursor.field_name().unwrap_or("");
                            out.push(Observation::new(
                                Location::from_node(&file.path, &child),
                                vec![
                                    file.grammar.to_string(),
                                    node.kind().to_string(),
                                    field.to_string(),
                                ],
                                text.to_string(),
                            ));
                        }
                    } else if child.child_count() > 0 {
                        walk(child, file, out);
                    }
                    if !cursor.goto_next_sibling() {
                        break;
                    }
                }
            }
        }
        walk(file.tree.root_node(), file, out);
    }
}
