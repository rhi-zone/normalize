//! Parsing + a shared `Location` type for reporting. This is the only place
//! that touches `tree_sitter` / `normalize_languages` directly -- the
//! encoders in [`crate::bottom_up`] and [`crate::top_down`] only see
//! [`ParsedFile`] and [`Location`].

use std::path::{Path, PathBuf};

use tree_sitter::Tree;

/// One successfully parsed source file.
pub struct ParsedFile {
    pub path: PathBuf,
    /// The grammar name (e.g. "rust", "typescript") -- used as the
    /// per-language context partition (real codebases mix languages with
    /// very different structural-reuse rates; see `docs/design/
    /// ast-compressibility-study.md` finding 5 -- HTML and Rust are not
    /// comparable under one global model).
    pub grammar: &'static str,
    pub source: String,
    pub tree: Tree,
}

/// Parse one file on disk. Returns `None` if the path has no known language
/// or the grammar fails to parse it (never panics on unparseable input).
pub fn parse_file(path: &Path) -> Option<ParsedFile> {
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

/// Parse every file under `root` that has a supported language, using a
/// gitignore-aware walk (skips `.git`, honors `.gitignore`, skips hidden
/// files/dirs) so generated/vendored trees don't pollute the corpus.
pub fn parse_directory(root: &Path) -> Vec<ParsedFile> {
    ignore::WalkBuilder::new(root)
        .build()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_some_and(|t| t.is_file()))
        .filter_map(|entry| parse_file(entry.path()))
        .collect()
}

/// A byte/line-addressed location, used as the reporting identity for a
/// scored node (never fed into the model itself -- only `context`/`symbol`
/// are).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub path: PathBuf,
    pub start_line: usize,
    pub start_col: usize,
    pub end_line: usize,
    pub end_col: usize,
    pub node_kind: &'static str,
}

impl std::fmt::Display for Location {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}:{} ({})",
            self.path.display(),
            self.start_line + 1,
            self.start_col + 1,
            self.node_kind
        )
    }
}

impl Location {
    pub fn from_node(path: &Path, node: &tree_sitter::Node) -> Self {
        let start = node.start_position();
        let end = node.end_position();
        Self {
            path: path.to_path_buf(),
            start_line: start.row,
            start_col: start.column,
            end_line: end.row,
            end_col: end.column,
            node_kind: node.kind(),
        }
    }
}
