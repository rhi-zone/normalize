//! CFG dominators / postdominators: pure fixed-point computations over a
//! function's control-flow graph.
//!
//! normalize-facts owns the `cfg_*` tables (populated during index rebuild);
//! this module mirrors [`crate::cfg_dataflow`]'s shape — pure functions over
//! block ids + predecessor/successor maps, no DB coupling in the algorithm
//! itself. Callers build the maps from [`crate::cfg_dataflow::load_blocks`] /
//! [`crate::cfg_dataflow::load_edges`] (or any other source) and pass them in.
//!
//! Uses the iterative "engineering a compiler" (Cooper/Harvey/Kennedy)
//! dominator algorithm: process blocks in reverse-postorder, repeatedly
//! intersecting each block's already-computed predecessors' dominators until
//! nothing changes. This converges faster than a naive dataflow fixed-point
//! and is the standard approach for dominator computation.
//!
//! Postdominators are dominators on the *reversed* graph, rooted at a virtual
//! exit. A `normalize_cfg::Cfg` already has a single synthetic `exit` block
//! that (reachability permitting) all normal/exceptional paths funnel into,
//! so [`compute_postdominators`] uses that block directly as the "virtual
//! exit" rather than synthesizing a new node — see its doc comment for the
//! caveat this implies for blocks with no path to exit (e.g. infinite loops).

use std::collections::HashMap;

/// Reverse-postorder DFS from `entry` over `succs`. Only visits nodes
/// reachable from `entry` — this is intentional: dominance is only defined
/// relative to reachability from the root, so unreachable blocks are simply
/// absent from the result (same convention `compute_dominators` follows for
/// its returned idom map).
fn reverse_postorder(entry: u32, succs: &HashMap<u32, Vec<u32>>) -> Vec<u32> {
    let mut visited = std::collections::HashSet::new();
    let mut postorder = Vec::new();
    let mut stack: Vec<(u32, bool)> = vec![(entry, false)];

    while let Some((node, expanded)) = stack.pop() {
        if expanded {
            postorder.push(node);
            continue;
        }
        if !visited.insert(node) {
            continue;
        }
        stack.push((node, true));
        if let Some(succ_list) = succs.get(&node) {
            // Push in reverse so successors are visited in their original order
            // (stack pops last-pushed first).
            for &s in succ_list.iter().rev() {
                if !visited.contains(&s) {
                    stack.push((s, false));
                }
            }
        }
    }

    postorder.reverse();
    postorder
}

/// Intersect two blocks' dominator chains by walking up (toward the root)
/// whichever side has the higher reverse-postorder index, until both sides
/// meet. Requires both `b1` and `b2` to already have an `idom` entry.
fn intersect(
    mut b1: u32,
    mut b2: u32,
    idom: &HashMap<u32, u32>,
    rpo_index: &HashMap<u32, usize>,
) -> u32 {
    while b1 != b2 {
        while rpo_index[&b1] > rpo_index[&b2] {
            b1 = idom[&b1];
        }
        while rpo_index[&b2] > rpo_index[&b1] {
            b2 = idom[&b2];
        }
    }
    b1
}

/// Compute the immediate-dominator map for a CFG rooted at `entry`.
///
/// Returns a map `block -> immediate dominator`. `entry` maps to itself
/// (the conventional root case). Blocks not reachable from `entry` are
/// absent from the result — dominance is undefined for them.
///
/// `succs` and `preds` must be consistent (each edge `a -> b` present as
/// `b` in `succs[a]` and `a` in `preds[b]`); `crate::cfg_dataflow::load_edges`
/// gives you the raw edge list to build both from.
pub fn compute_dominators(
    entry: u32,
    succs: &HashMap<u32, Vec<u32>>,
    preds: &HashMap<u32, Vec<u32>>,
) -> HashMap<u32, u32> {
    let rpo = reverse_postorder(entry, succs);
    let rpo_index: HashMap<u32, usize> = rpo.iter().enumerate().map(|(i, &n)| (n, i)).collect();

    let mut idom: HashMap<u32, u32> = HashMap::new();
    idom.insert(entry, entry);

    let empty: Vec<u32> = Vec::new();
    let mut changed = true;
    while changed {
        changed = false;
        for &node in rpo.iter().skip(1) {
            let node_preds = preds.get(&node).unwrap_or(&empty);
            let mut new_idom: Option<u32> = None;
            for &p in node_preds {
                if !idom.contains_key(&p) {
                    // Predecessor not yet processed this pass (or unreachable
                    // from entry) — skip; a later pass (or a later predecessor
                    // in this same pass) will supply it.
                    continue;
                }
                new_idom = Some(match new_idom {
                    None => p,
                    Some(cur) => intersect(cur, p, &idom, &rpo_index),
                });
            }
            if let Some(ni) = new_idom
                && idom.get(&node) != Some(&ni)
            {
                idom.insert(node, ni);
                changed = true;
            }
        }
    }

    idom
}

/// Compute the immediate-postdominator map for a CFG, rooted at `exit`.
///
/// Postdominance is dominance on the reversed graph: `preds`/`succs` are
/// swapped and `exit` plays the role `entry` plays in [`compute_dominators`].
/// Blocks with no path to `exit` (unreachable code, infinite loops with no
/// break) are absent from the result, mirroring how `compute_dominators`
/// omits blocks unreachable from `entry`.
pub fn compute_postdominators(
    exit: u32,
    succs: &HashMap<u32, Vec<u32>>,
    preds: &HashMap<u32, Vec<u32>>,
) -> HashMap<u32, u32> {
    compute_dominators(exit, preds, succs)
}

/// The full dominator set of `block` — `{block, idom(block), idom(idom(block)), ..., root}`
/// — derived by walking the immediate-dominator chain to its fixed point (the root, which
/// maps to itself). Works for either `compute_dominators`' or `compute_postdominators`'
/// output. Returns an empty set if `block` has no entry in `idom` (unreachable).
pub fn dominator_chain(block: u32, idom: &HashMap<u32, u32>) -> Vec<u32> {
    let mut chain = Vec::new();
    if !idom.contains_key(&block) {
        return chain;
    }
    let mut cur = block;
    loop {
        chain.push(cur);
        let Some(&next) = idom.get(&cur) else {
            break;
        };
        if next == cur {
            break; // reached the root
        }
        cur = next;
    }
    chain
}

/// Whether `a` dominates `b` (inclusive: a block dominates itself), given an
/// immediate-dominator map from [`compute_dominators`] or [`compute_postdominators`].
pub fn dominates(a: u32, b: u32, idom: &HashMap<u32, u32>) -> bool {
    dominator_chain(b, idom).contains(&a)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build succs/preds maps from a plain edge list, for test readability.
    fn maps(edges: &[(u32, u32)]) -> (HashMap<u32, Vec<u32>>, HashMap<u32, Vec<u32>>) {
        let mut succs: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut preds: HashMap<u32, Vec<u32>> = HashMap::new();
        for &(a, b) in edges {
            succs.entry(a).or_default().push(b);
            preds.entry(b).or_default().push(a);
        }
        (succs, preds)
    }

    #[test]
    fn linear_chain() {
        // entry(0) -> 1 -> 2 -> exit(3)
        let (succs, preds) = maps(&[(0, 1), (1, 2), (2, 3)]);
        let idom = compute_dominators(0, &succs, &preds);
        assert_eq!(idom[&0], 0);
        assert_eq!(idom[&1], 0);
        assert_eq!(idom[&2], 1);
        assert_eq!(idom[&3], 2);
    }

    #[test]
    fn diamond_if_else() {
        // entry(0) -> {1, 2} -> join(3)
        let (succs, preds) = maps(&[(0, 1), (0, 2), (1, 3), (2, 3)]);
        let idom = compute_dominators(0, &succs, &preds);
        assert_eq!(idom[&0], 0);
        assert_eq!(idom[&1], 0);
        assert_eq!(idom[&2], 0);
        // Join is reached from both branches, so its immediate dominator is
        // the branch head, not either arm.
        assert_eq!(idom[&3], 0);
        assert!(dominates(0, 3, &idom));
        assert!(!dominates(1, 3, &idom));
        assert!(!dominates(2, 3, &idom));
    }

    #[test]
    fn loop_head_dominates_body_and_exit() {
        // entry(0) -> head(1) -> body(2) -> head (back edge); head -> loop_exit(3)
        let (succs, preds) = maps(&[(0, 1), (1, 2), (2, 1), (1, 3)]);
        let idom = compute_dominators(0, &succs, &preds);
        assert_eq!(idom[&1], 0);
        assert_eq!(idom[&2], 1);
        assert_eq!(idom[&3], 1);
        assert!(dominates(1, 2, &idom));
        assert!(dominates(1, 3, &idom));
    }

    #[test]
    fn unreachable_block_absent_from_result() {
        let (succs, preds) = maps(&[(0, 1)]);
        // Block 5 is never connected to entry — should not appear.
        let idom = compute_dominators(0, &succs, &preds);
        assert!(!idom.contains_key(&5));
    }

    #[test]
    fn postdominators_diamond() {
        // entry(0) -> {1, 2} -> exit(3). Every block postdominates through exit.
        let (succs, preds) = maps(&[(0, 1), (0, 2), (1, 3), (2, 3)]);
        let pidom = compute_postdominators(3, &succs, &preds);
        assert_eq!(pidom[&3], 3);
        assert_eq!(pidom[&1], 3);
        assert_eq!(pidom[&2], 3);
        // 0 branches to two arms that both reach exit directly, so exit is
        // also 0's immediate postdominator (neither arm postdominates 0).
        assert_eq!(pidom[&0], 3);
        assert!(dominates(3, 0, &pidom)); // exit postdominates everything
    }

    #[test]
    fn postdominators_sequential() {
        // entry(0) -> 1 -> exit(2): 1's only path onward is through 2.
        let (succs, preds) = maps(&[(0, 1), (1, 2)]);
        let pidom = compute_postdominators(2, &succs, &preds);
        assert_eq!(pidom[&1], 2);
        assert_eq!(pidom[&0], 1);
    }

    #[test]
    fn dominator_chain_walks_to_root() {
        let (succs, preds) = maps(&[(0, 1), (1, 2), (2, 3)]);
        let idom = compute_dominators(0, &succs, &preds);
        assert_eq!(dominator_chain(3, &idom), vec![3, 2, 1, 0]);
    }
}
