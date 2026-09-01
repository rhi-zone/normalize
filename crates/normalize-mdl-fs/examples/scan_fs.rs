//! Runnable harness: walk a directory tree and print the top-N directories
//! ranked by layout residual bits.
//!
//! ```sh
//! cargo run -p normalize-mdl-fs --example scan -- <path> [top-n]
//! ```

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let root: PathBuf = args.next().expect("usage: scan <path> [top-n]").into();
    let top_n: usize = args.next().and_then(|s| s.parse().ok()).unwrap_or(20);

    eprintln!("walking {} ...", root.display());
    let anomalies = normalize_mdl_fs::find_layout_anomalies(&root);
    eprintln!("scored {} directories", anomalies.len());

    println!("\n=== top {top_n} directory layout anomalies by residual bits ===");
    for a in anomalies.iter().take(top_n) {
        println!(
            "{:>6.2} residual bits  {}\n           layout: {}\n           parent: {}",
            a.residual(),
            a.path.display(),
            a.own_signature,
            a.parent_signature,
        );
    }
}
