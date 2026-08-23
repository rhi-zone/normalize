//! Snapshot tests for the Rust CFG builder and Mermaid renderer.
//!
//! Each test builds a CFG from a fixture file and snapshots the Mermaid output.
//! Run `cargo insta review` to update snapshots after intentional changes.

use normalize_cfg::{Cfg, FunctionId, builder::build, mermaid::render};
use normalize_languages::parsers::grammar_loader;
use streaming_iterator::StreamingIterator;

fn build_cfg_mermaid(fixture_path: &str, function_name: Option<&str>) -> String {
    render(&build_cfg(fixture_path, function_name))
}

fn build_cfg(fixture_path: &str, function_name: Option<&str>) -> Cfg {
    let source = std::fs::read(fixture_path)
        .unwrap_or_else(|e| panic!("failed to read {fixture_path}: {e}"));

    let loader = grammar_loader();
    let ts_lang = loader.get("rust").expect("rust grammar not installed");
    let cfg_query = loader.get_cfg("rust").expect("rust CFG query not found");

    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&ts_lang).expect("set language");
    let tree = parser.parse(&source, None).expect("parse");

    // Find first function matching the filter.
    let tags_query_src = loader.get_tags("rust").expect("rust tags query");
    let tags_query = tree_sitter::Query::new(&ts_lang, &tags_query_src).expect("compile tags");
    let capture_names = tags_query.capture_names().to_vec();
    let mut cursor = tree_sitter::QueryCursor::new();
    let mut matches_iter = cursor.matches(&tags_query, tree.root_node(), source.as_slice());

    let mut func_name = String::new();
    let mut body_start = 0usize;
    let mut body_end = source.len();
    let mut start_line = 1u32;

    // rust.tags.scm captures the definition node and its name as two SEPARATE
    // captures within the same match — `(function_item name: (identifier) @name)
    // @definition.function` — never as a single combined `name.definition.function`
    // capture. Pair them by match.
    while let Some(mat) = matches_iter.next() {
        let def_cap = mat.captures.iter().find(|c| {
            let n = capture_names[c.index as usize];
            n.starts_with("definition.function") || n.starts_with("definition.method")
        });
        let Some(def_cap) = def_cap else { continue };
        let name_cap = mat
            .captures
            .iter()
            .find(|c| capture_names[c.index as usize] == "name");
        let Some(name_cap) = name_cap else { continue };
        let candidate = name_cap
            .node
            .utf8_text(&source)
            .unwrap_or("<unknown>")
            .to_string();
        if function_name.is_some_and(|f| candidate != f) {
            continue;
        }
        let def_node = def_cap.node;
        func_name = candidate;
        body_start = def_node.start_byte();
        body_end = def_node.end_byte();
        start_line = def_node.start_position().row as u32 + 1;
        break;
    }
    drop(matches_iter);

    if func_name.is_empty() {
        // Fall back to full file.
        func_name = function_name.unwrap_or("<file>").to_string();
    }

    let function_id = FunctionId {
        file: fixture_path.to_string(),
        qualified_name: func_name,
        start_line,
    };

    build(
        &tree,
        &cfg_query,
        &source,
        function_id,
        body_start..body_end,
    )
    .expect("CFG build")
}

#[test]
fn test_rust_linear() {
    let mermaid = build_cfg_mermaid("tests/fixtures/rust/linear.rs", Some("linear"));
    insta::assert_snapshot!(mermaid);
}

#[test]
fn test_rust_branch() {
    let mermaid = build_cfg_mermaid("tests/fixtures/rust/branch.rs", Some("branch"));
    insta::assert_snapshot!(mermaid);
}

#[test]
fn test_rust_loop() {
    let mermaid = build_cfg_mermaid("tests/fixtures/rust/loop_.rs", Some("loop_"));
    insta::assert_snapshot!(mermaid);
}

#[test]
fn test_rust_nested() {
    let mermaid = build_cfg_mermaid("tests/fixtures/rust/nested.rs", Some("nested"));
    insta::assert_snapshot!(mermaid);
}

#[test]
fn test_rust_early_return() {
    let mermaid = build_cfg_mermaid("tests/fixtures/rust/early_return.rs", Some("early_return"));
    insta::assert_snapshot!(mermaid);
}

#[test]
fn test_rust_match() {
    let mermaid = build_cfg_mermaid("tests/fixtures/rust/match_.rs", Some("match_"));
    insta::assert_snapshot!(mermaid);
}

#[test]
fn test_rust_match_arm_metadata() {
    // Item 3/4/5: match arms carry index + default-ness, and the match head
    // block carries the scrutinee range and whether all arms terminate.
    let cfg = build_cfg("tests/fixtures/rust/match_.rs", Some("match_"));

    let match_head = cfg
        .blocks
        .iter()
        .find(|b| b.kind == normalize_cfg::BlockKind::Branch)
        .expect("match head block");
    assert_eq!(
        match_head.all_arms_terminated,
        Some(false),
        "arms return through a shared join, not independently"
    );
    assert!(
        match_head.condition_byte_range.is_some(),
        "match scrutinee range should be captured"
    );

    let mut arm_blocks: Vec<_> = cfg
        .blocks
        .iter()
        .filter(|b| b.arm_index.is_some())
        .collect();
    arm_blocks.sort_by_key(|b| b.arm_index);
    assert_eq!(
        arm_blocks.iter().map(|b| b.arm_index).collect::<Vec<_>>(),
        vec![Some(0), Some(1), Some(2), Some(3)],
        "all 4 match arms should be present (previously only the first survived)"
    );
    assert_eq!(
        arm_blocks
            .iter()
            .map(|b| b.is_default_arm)
            .collect::<Vec<_>>(),
        vec![Some(false), Some(false), Some(false), Some(true)],
        "only the `_` arm should be marked default"
    );
}

#[test]
fn test_rust_try_operator() {
    let mermaid = build_cfg_mermaid("tests/fixtures/rust/try_operator.rs", Some("try_operator"));
    insta::assert_snapshot!(mermaid);
}

#[test]
fn test_rust_try_operator_does_not_terminate() {
    // Item 1: `?` adds an exceptional exit edge but must NOT cut off the
    // block — the Ok path falls through to the rest of the function.
    let cfg = build_cfg("tests/fixtures/rust/try_operator.rs", Some("try_operator"));

    let has_exception_edge = cfg
        .edges
        .iter()
        .any(|e| e.kind == normalize_cfg::EdgeKind::Exception);
    assert!(has_exception_edge, "`?` should produce an exception edge");

    // The block containing the `?` must also reach the exit via a normal
    // (non-exception) path — otherwise `Ok(y + 1)` would be wrongly marked
    // unreachable.
    let normal_paths_to_exit = cfg
        .edges
        .iter()
        .any(|e| e.to == cfg.exit && e.kind != normalize_cfg::EdgeKind::Exception);
    assert!(
        normal_paths_to_exit,
        "code after `?` must remain reachable on the Ok/Some path"
    );
    assert!(
        !cfg.blocks
            .iter()
            .any(|b| b.kind == normalize_cfg::BlockKind::Unreachable),
        "`?` must not mark subsequent statements unreachable"
    );
}

#[test]
fn test_branch_condition_byte_range() {
    // Item 4: the branch condition's byte range should reach the BasicBlock.
    let cfg = build_cfg("tests/fixtures/rust/branch.rs", Some("branch"));
    let branch = cfg
        .blocks
        .iter()
        .find(|b| b.kind == normalize_cfg::BlockKind::Branch)
        .expect("branch block");
    assert!(
        branch.condition_byte_range.is_some(),
        "if-condition byte range should be captured on the branch block"
    );
}
