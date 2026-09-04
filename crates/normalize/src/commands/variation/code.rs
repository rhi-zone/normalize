//! Observations from source code, via tree-sitter. Four readings of the
//! same parse; each sees some things and erases others.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use normalize_surprisal::Observation;
use tree_sitter::{Node, Tree};

use super::Obs;

struct ParsedFile {
    path: PathBuf,
    grammar: &'static str,
    source: String,
    tree: Tree,
}

fn parse_file(path: &Path) -> Option<ParsedFile> {
    let language = normalize_languages::support_for_path(path)?;
    let grammar = language.grammar_name();
    let source = std::fs::read_to_string(path).ok()?;
    let tree = normalize_languages::parsers::parse_with_grammar(grammar, &source)?;
    Some(ParsedFile {
        path: path.to_path_buf(),
        grammar,
        source,
        tree,
    })
}

/// Parse `root` (one file, or every supported file under a directory,
/// gitignore-aware).
fn parse(root: &Path) -> Result<Vec<ParsedFile>, String> {
    let files: Vec<ParsedFile> = if root.is_dir() {
        ignore::WalkBuilder::new(root)
            .build()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
            .filter_map(|e| parse_file(e.path()))
            .collect()
    } else {
        parse_file(root).into_iter().collect()
    };
    if files.is_empty() {
        return Err(format!("no parseable files under {}", root.display()));
    }
    Ok(files)
}

fn site(path: &Path, node: &Node) -> String {
    let p = node.start_position();
    format!("{}:{}:{}", path.display(), p.row + 1, p.column + 1)
}

/// Key: grammar, parent kind, field name. Value: the child's kind, or the
/// token itself for an anonymous token in a labelled field. An anonymous
/// token outside any field (brackets, commas) is required by the grammar,
/// not chosen, and is not observed.
pub fn position(root: &Path) -> Result<Vec<Obs>, String> {
    fn walk(node: Node, file: &ParsedFile, out: &mut Vec<Obs>) {
        let mut cursor = node.walk();
        if cursor.goto_first_child() {
            loop {
                let child = cursor.node();
                let field = cursor.field_name().unwrap_or("");
                if child.is_named() || !field.is_empty() {
                    out.push(Observation::new(
                        site(&file.path, &child),
                        vec![
                            file.grammar.to_string(),
                            node.kind().to_string(),
                            field.to_string(),
                        ],
                        child.kind().to_string(),
                    ));
                }
                if child.child_count() > 0 {
                    walk(child, file, out);
                }
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
        }
    }
    let mut out = Vec::new();
    for file in parse(root)? {
        walk(file.tree.root_node(), &file, &mut out);
    }
    Ok(out)
}

/// Key: grammar and the kinds of the previous two leaf tokens. Value: the
/// next leaf's kind. No parent, no field, so nothing depends on how the
/// grammar factors nonterminals.
pub fn tokens(root: &Path) -> Result<Vec<Obs>, String> {
    const WINDOW: usize = 2;
    let mut out = Vec::new();
    for file in parse(root)? {
        let mut leaves: Vec<Node> = Vec::new();
        collect_leaves(file.tree.root_node(), &mut leaves);
        for (i, leaf) in leaves.iter().enumerate() {
            let mut key = Vec::with_capacity(WINDOW + 1);
            key.push(file.grammar.to_string());
            for prev in &leaves[i.saturating_sub(WINDOW)..i] {
                key.push(prev.kind().to_string());
            }
            while key.len() < WINDOW + 1 {
                key.insert(1, "<start>".to_string());
            }
            out.push(Observation::new(
                site(&file.path, leaf),
                key,
                leaf.kind().to_string(),
            ));
        }
    }
    Ok(out)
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

/// Key: grammar, parent kind, field name. Value: the text of an
/// identifier-like leaf (any leaf whose kind ends in `identifier`). Names as
/// values: a name no other site in that slot uses is a minority of one.
pub fn names(root: &Path) -> Result<Vec<Obs>, String> {
    fn walk(node: Node, file: &ParsedFile, out: &mut Vec<Obs>) {
        let mut cursor = node.walk();
        if cursor.goto_first_child() {
            loop {
                let child = cursor.node();
                if child.child_count() == 0 && child.kind().ends_with("identifier") {
                    if let Ok(text) = child.utf8_text(file.source.as_bytes()) {
                        let field = cursor.field_name().unwrap_or("");
                        out.push(Observation::new(
                            site(&file.path, &child),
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
    let mut out = Vec::new();
    for file in parse(root)? {
        walk(file.tree.root_node(), &file, &mut out);
    }
    Ok(out)
}

/// Subtrees smaller than this (in named nodes) are not observed as shapes;
/// below it, shapes are single tokens that repeat constantly and say
/// nothing.
const MIN_SHAPE_NODES: usize = 4;

/// Key: grammar. Value: the shape of a named subtree, hashed leaves-up over
/// node kinds only (no leaf text), so identical structure anywhere in the
/// corpus is one value however it is named. Repeated shapes are the
/// common values; a shape seen once is a minority of one.
pub fn shapes(root: &Path) -> Result<Vec<Obs>, String> {
    fn hash_into(node: Node, hasher: &mut impl Hasher, count: &mut usize) {
        node.kind().hash(hasher);
        *count += 1;
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            hash_into(child, hasher, count);
        }
    }
    fn walk(node: Node, file: &ParsedFile, out: &mut Vec<Obs>) {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let mut size = 0usize;
        hash_into(node, &mut hasher, &mut size);
        if size >= MIN_SHAPE_NODES {
            out.push(Observation::new(
                site(&file.path, &node),
                vec![file.grammar.to_string()],
                format!("{}:{:016x}", node.kind(), hasher.finish()),
            ));
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            walk(child, file, out);
        }
    }
    let mut out = Vec::new();
    for file in parse(root)? {
        walk(file.tree.root_node(), &file, &mut out);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write(dir: &Path, name: &str, contents: &str) {
        let mut f = std::fs::File::create(dir.join(name)).unwrap();
        f.write_all(contents.as_bytes()).unwrap();
    }

    #[test]
    fn position_groups_operator_tokens_by_slot() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "a.ts",
            "const a = p ?? \"d\";\nconst b = q ?? \"d\";\nconst c = r ?? \"d\";\nconst d = s || \"d\";\n",
        );
        let groups = normalize_surprisal::report(&position(dir.path()).unwrap());
        let operators = groups
            .iter()
            .find(|g| g.context[1] == "binary_expression" && g.context[2] == "operator")
            .expect("a binary_expression.operator group");
        assert_eq!(operators.total, 4);
        assert_eq!(operators.values[0].symbol, "??");
        assert_eq!(operators.values[0].count, 3);
        assert_eq!(operators.values[1].symbol, "||");
        assert_eq!(operators.values[1].sites.len(), 1);
        assert!((operators.values[1].bits - 2.0).abs() < 1e-12);
    }

    #[test]
    fn tokens_and_names_see_the_same_file_differently() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "a.ts",
            "const a = p ?? \"d\";\nconst b = q ?? \"d\";\nconst c = r ?? \"d\";\nconst d = s || \"d\";\n",
        );
        let toks = normalize_surprisal::report(&tokens(dir.path()).unwrap());
        assert!(toks.iter().any(|g| {
            g.context[2] == "identifier" && g.values.iter().any(|v| v.symbol == "??")
        }));
        let nms = normalize_surprisal::report(&names(dir.path()).unwrap());
        let declared = nms
            .iter()
            .find(|g| g.context[1] == "variable_declarator" && g.context[2] == "name")
            .expect("a variable_declarator.name group");
        assert_eq!(declared.total, 4);
        assert_eq!(declared.form_count(), 4);
    }

    #[test]
    fn shapes_repeat_for_identical_structure() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "a.rs",
            "fn one() {\n if x > 1 { return 1; } else { return 2; }\n if y > 1 { return 3; } else { return 4; }\n while z < 10 { z += 1; }\n}\n",
        );
        let groups = normalize_surprisal::report(&shapes(dir.path()).unwrap());
        let rust = groups
            .iter()
            .find(|g| g.context[0] == "rust")
            .expect("a rust group");
        assert!(
            rust.values.iter().any(|v| v.count >= 2),
            "expected a repeated shape"
        );
    }
}
