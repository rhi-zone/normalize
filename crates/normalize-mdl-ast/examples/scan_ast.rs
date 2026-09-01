//! Runnable harness: parse every file under a target directory and print
//! the top-N ranked findings from both AST encoders.
//!
//! ```sh
//! cargo run -p normalize-mdl-ast --example scan -- <path> [top-n]
//! ```

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let root: PathBuf = args.next().expect("usage: scan <path> [top-n]").into();
    let top_n: usize = args.next().and_then(|s| s.parse().ok()).unwrap_or(20);

    eprintln!("parsing {} ...", root.display());
    let files = normalize_mdl_ast::parse_directory(&root);
    eprintln!("parsed {} files", files.len());

    println!("\n=== bottom-up: top {top_n} duplicate shapes by total corpus bits ===");
    let duplicates = normalize_mdl_ast::find_duplicate_shapes(&files);
    for group in duplicates.iter().take(top_n) {
        println!(
            "{:>10.1} bits total  ({} occurrences x {:.2} bits, {} nodes each, {} redundant nodes, {})",
            group.total_bits,
            group.occurrences.len(),
            group.bits_per_occurrence,
            group.size,
            group.redundant_node_volume,
            group.grammar,
        );
        for loc in group.occurrences.iter().take(3) {
            println!("    {loc}");
        }
        if group.occurrences.len() > 3 {
            println!("    ... and {} more", group.occurrences.len() - 3);
        }
    }

    println!("\n=== top-down: top {top_n} positional anomalies by residual bits ===");
    let anomalies = normalize_mdl_ast::find_positional_anomalies(&files);
    for a in anomalies.iter().take(top_n) {
        println!(
            "{:>6.2} residual bits  {} under {}  @ {}",
            a.residual(),
            a.node_kind,
            a.parent_kind,
            a.location,
        );
    }
}
