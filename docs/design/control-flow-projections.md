# Control-Flow Projections for Architectural Inconsistency

A **projection** is a lossy function from a construct to a smaller value; each one induces
an equivalence relation (alike-under-P means `P(a) == P(b)`). Materialized projection
columns feed inconsistency detectors downstream — pairwise comparison is one detector
shape (`P(a) != P(b)` for two things expected to agree) but not the only one: ordering
predicates over sequences, graph-property checks, n-ary combinations, and
near-determinism/conditional-entropy tests over a projection column all count too. This
doc doesn't pick a detector shape or a threshold for "this counts as a finding" — those
are configuration to work out later, once real projection data exists to calibrate
against. This doc is about what's extractable from the CFG substrate and what isn't.

Scope: Rust and TypeScript specifically (the two frontends sharing the `Language` trait
in `normalize-languages`), since cross-language comparability is the point — a
projection that only means something in one language is a much weaker tool.

## Status

- [x] Catalogued control-flow projection candidates against the actual `cfg_*` schema
- [x] Identified extractor gaps that block several of them (this doc, "Extractor gaps"
      below)
- [ ] Implement dominator/postdominator computation (nothing in the crate graph computes
      this today — confirmed by `grep -rl "dominat"` across `crates/`)
- [ ] Capture `branch_condition` byte range and `all_arms_terminated` onto stored rows
      (both already computed transiently in `normalize-cfg/src/builder.rs` and discarded)
- [ ] Decide whether to extend `rust.cfg.scm` for `?`, `&&`/`||`/`?:` (see gaps below)
- [ ] Prototype the control-tree canonical hash (see "Canonicalization", marked untested)
- [ ] Pick a detector shape and thresholds once real projection data exists to calibrate
      against — deliberately not decided here

## Substrate

Tables live in `crates/normalize-facts/src/index.rs:695-809`, populated in
`crates/normalize-cfg/src/builder.rs` from `.cfg.scm` tree-sitter queries, keyed by
`(file, function_qname, function_start_line)`.

- **`cfg_blocks`**: `block_id, kind, byte_start, byte_end, start_line, end_line`.
  `kind` ∈ `{Entry, Exit, Statement, Branch, LoopHead, LoopBody, LoopExit, Catch,
  Unreachable, Deferred, Acquire, Release}`.
- **`cfg_edges`**: `from_block, to_block, kind, exception_type` (nullable —
  `NULL` = unknown/conservative, `"*"` = catch-all). `kind` ∈ `{Fallthrough,
  ConditionalTrue, ConditionalFalse, BackEdge, Break, Continue, Return, Exception,
  Suspend, Resume}`.
- **`cfg_defs` / `cfg_uses`**: `block_id, name, byte_offset, line` — variable-name
  granularity, no type, no shadow/reassignment distinction.
- **`cfg_effects`**: `block_id, kind, byte_offset, line, label`. `kind` ∈ `{Await,
  Defer, Yield, Acquire, Release, Send, Receive}`.

Existing consumers of these tables: `cfg_dataflow.rs` (backward liveness fixpoint —
the only fixpoint that already runs over this substrate),
`service/exceptions.rs` (flat throw→catch join), `service/effects.rs` (flat listing).
No dominator/postdominator pass exists anywhere yet.

## Extractor gaps

These are the load-bearing findings — several projections below are dead or unsound
until one of these is addressed, and two are free (already computed, just not kept).

### 1. Rust `?` (try-expression) is not captured — most Rust error exits are invisible

`rust.cfg.scm` has no `try_expression` capture. Grepped and confirmed absent. Rust's
`?`-operator early-return-on-`Err`/`None` — the idiomatic Rust error path — produces
**zero CFG edges**; it's indistinguishable from a plain expression statement. The only
Rust error exit the CFG sees is `panic!`/`todo!`/`unreachable!`/`unimplemented!` macro
calls, mapped to `cfg.exit.throw` (`rust.cfg.scm`, macro-name match). `.unwrap()`/
`.expect()` and other panicking calls aren't captured either — they're just calls.

TypeScript's `throw_statement` is fully captured by contrast.

**Fix shape**: add a `try_expression` capture to `rust.cfg.scm`, lower it to something
edge-shaped (a conditional-return, similar to how `if`-without-`else` is lowered) in
`builder.rs`. Not a query-only fix — needs a new lowering case.

**Blocks until fixed**: any exception/error-exit projection compared across Rust and TS
(throw-type diversity, catch-all ratio, unhandled-throw escape rate, exit density /
guard-clause counts that rely on `Return`/`Exception` edges). Rust will read as
artificially low-error-exit relative to TS regardless of actual error-handling density.
Treat any such cross-language comparison as unsound until this is fixed.

### 2. Five of seven `EffectKind` variants are never emitted for Rust or TS

Grepped both `.cfg.scm` files for `cfg.effect.*` captures. Only two exist:

- `await_expression` → `cfg.effect.await` (both languages)
- `yield_expression` → `cfg.effect.yield` (TypeScript only)

`Defer`, `Acquire`, `Release`, `Send`, `Receive` are real `EffectKind` variants (used by
other languages' frontends — Go `defer`, Python/C# `with`/`using`, Go channels) but for
Rust and TS specifically, **zero rows with those kinds will ever exist**. Rust's
RAII/`Drop`-based resource release isn't syntactically visible without type information,
so this isn't a quick capture addition — it's a capability the frontends don't have at
all today.

**Blocks entirely**: "does acquire always postdominate into release" and any
defer-ordering projection — not just unsound, there is no data to run them on for this
language pair. If effect-ordering work happens, `Await`/`Suspend`/`Resume` is the only
axis actually alive for Rust/TS (both capture `await_expression`).

### 3. `&&` / `||` / `?:` produce no branch capture in either language

Neither `.cfg.scm` file has a capture for logical-AND/OR short-circuit or the ternary
conditional. Implicit boolean control flow is invisible in both languages symmetrically
— this doesn't break cross-language comparability the way gaps 1-2 do, but it means any
branch-count-based projection undercounts real branching uniformly, and it closes off
what's probably the single most on-target missing capability relative to "same job done
two structurally different ways": whether a codebase prefers one compound boolean
condition (`if a && b || c`) or several nested simple `if`s for the same logic is
currently a total blind spot.

**Fix shape**: new captures (`binary_expression` with `&&`/`||` operator,
`ternary_expression`/`conditional_expression`) plus a lowering decision — whether to
synthesize `Branch` blocks for these or add a distinct block/edge kind, since they don't
have their own statement-level home the way `if` does.

### 4. Match/switch arms have no identity, no default marker, no count field

Read `build_match` in `builder.rs:934-984` directly. Every arm becomes
`BlockKind::Statement` — indistinguishable from a plain straight-line block. The match
head connects to every arm via uniform `EdgeKind::ConditionalTrue` regardless of how
many arms there are. The join block is also plain `Statement`. There is no "this is the
default/wildcard arm" marker anywhere, and no per-arm guard-condition text.

Consequence: arm count and arm order are only recoverable by sorting the `Branch`
block's `ConditionalTrue` successors by `start_line`/`block_id` — a graph-position
derivation, not a column read. "Is the last arm the default arm" isn't derivable from
the tables at all; it would need a new capture (`@cfg.match.arm.is_default`) tagging the
wildcard/default node at build time, since by the time it's a generic `Statement` block
that information is gone.

### 5. No dominator/postdominator computation exists

Confirmed via `grep -rl "dominat"` across `crates/` — no hits outside unrelated crates
(`normalize-graph`, `normalize/src/analyze/test_gaps.rs`, `commands/analyze/density.rs`,
`service/rank.rs`, none of which compute CFG dominance). Every projection that wants
dominance/postdominance — guard-clause-vs-nested-conditional shape, control-dependence
region size, loop nesting depth via dominance, reducibility (back-edge target dominates
its source) — needs this built first. The inputs (`cfg_blocks`, `cfg_edges`) already
support it; this is new algorithm work, not new extraction. Function-sized CFGs make
even a naive iterative dominator computation cheap (no need for Lengauer-Tarjan).

### 6. Two facts are computed then thrown away during CFG construction

Both are near-free to promote to stored/derivable facts, because the work already
happens — nothing needs re-deriving from source, just not discarding the result.

- **`branch_condition` byte range** (`builder.rs:189`, set at `builder.rs:339`, read
  during construction, never written to `cfg_blocks` or any other row). This is exactly
  what's needed for negated-condition/swapped-arm detection (`if !x {...}` vs
  `if x {} else {...}`) — the byte range is already computed, it's discarded before it
  reaches a table. Recovering it post hoc means re-reading source bytes at the branch
  block's byte range and checking for a leading `!` — doable without this fix, but
  clumsier and redundant with work the builder already did once.
- **`all_arms_terminated`** (`builder.rs:954`, a bool tracking whether every match arm
  exits independently vs falls through to a shared join). This is exactly the
  arm-symmetry signal ("does this match produce a value via a common join, or dispatch
  with independent exits per arm") — computed, used internally to decide the join
  block's `terminated` flag, then discarded rather than persisted per-arm or
  per-function.

## What's still usable today, unblocked

Not everything needs new extraction. Live off the existing tables right now:

- Single-exit vs multi-exit ratio (`Return`-kind edges into `Exit`, from `cfg_edges`
  alone)
- Pre-test vs post-test loop kind (`while`/`for` vs `do-while`) — note this is an
  expected **language-level** asymmetry, not a tool gap: Rust has no `do-while` at all,
  so 0% post-test loops in Rust is a fact about the language, not a finding about a
  codebase.
- Rust's `loop {} + break` vs `while cond {}` for the same semantic loop — legitimate
  within-Rust style-consistency axis (`loop_condition.is_some()` in `builder.rs:911` is
  exactly this branch point), weaker as a cross-language axis since TS has no bare
  `loop` form.
- Back-edge target multiplicity (single re-entry point per loop vs several) — cheap,
  local, and doubles as a smoke test for reducibility before the real dominator-based
  check exists.
- Await-then-use adjacency, joining `cfg_effects` (`Await`) with `cfg_defs`/`cfg_uses`
  by block adjacency — the one effect-ordering axis alive for this language pair, per
  gap 2 above.
- Dead-catch-clause detection and unhandled-throw escape rate — already computed as CLI
  *report* output in `service/exceptions.rs`, just not materialized as a stored
  projection column. Still subject to gap 1's cross-language caveat.
- Live-range span in blocks, def-use distance divergence (line-distance vs
  block-distance) — built directly on the liveness fixpoint that already exists in
  `cfg_dataflow.rs`.

## Canonicalization — untested proposal, not settled

This codebase already canonicalizes at the AST level: `compute_function_hash` in
`normalize-code-similarity/src/duplicates.rs` does bottom-up subtree hashing with
identifier/literal elision, plus MinHash-over-shingles for near-duplicates. That
machinery is tree-shaped and doesn't transfer to CFGs directly, since CFGs are graphs.

**Proposal** (general graph-theory background — interval/T1-T2 reduction, e.g.
Hecht & Ullman's classic construction — not verified against a specific paper in this
session, but standard compiler-theory material I'm confident stating as background,
distinct from the CFG-schema facts above which are grounded in this session's reads):
a *reducible* CFG (every loop has one entry — every back-edge target dominates its
source) has a canonical hierarchical decomposition, the control tree, via interval/T1-T2
reduction. A control tree can be canonically hashed the same way the AST already is —
bottom-up over `(BlockKind multiset, EdgeKind multiset of children)` — and would be
naming-invariant *natively*, unlike the AST hash, since `BlockKind`/`EdgeKind` never
encode identifiers, no elision step needed.

This needs the dominator/reducibility work (gap 5) as a prerequisite, and I have not
built or run it — flagging it as a proposal worth prototyping, not a working technique.
Whether Rust/TS code is reducible often enough for this to be worth building is itself
unverified; plausible answer is "effectively always reducible for these two languages
since neither has unrestricted `goto`," but that's a claim to check empirically once the
dominator pass exists, not something to assume.

For irreducible fragments (if they occur at all — unverified), fall back to a coarser,
non-injective invariant: `(BlockKind count vector, EdgeKind count vector, in/out-degree
histogram)`. Still a valid projection, just a coarser equivalence class — worth keeping
that coarseness explicit rather than presenting it as a full shape match.

## Cross-language soundness summary

So a broken comparison doesn't get trusted later:

| Projection family | Rust/TS comparable today? |
|---|---|
| Exception/error-exit (throw-type diversity, catch-all ratio, unhandled-escape rate, exit density relying on `Exception` edges) | **No** — blocked by gap 1 until `?` is captured |
| Effect ordering: acquire/release, defer | **No data at all** — blocked by gap 2, not just unsound but empty |
| Effect ordering: await/suspend/resume | Yes — only effect kind both frontends emit |
| Branch-count-based projections | Yes, but uniformly undercounted in both languages — gap 3 |
| Match/switch arm count, default position | Not yet — needs gap 4's new capture; graph-position derivation is a lossy stand-in |
| Pre/post-test loop kind | Comparable as data, but expect a structural 0% on the Rust side — language fact, not a finding |
| Anything needing dominance (guard-clause shape, reducibility, canonical hash) | Not yet — gap 5 is a hard prerequisite |
| Negated-condition/swapped-arm polarity | Not yet without promoting `branch_condition` (gap 6), or a source-text join as a workaround |
| Liveness-based (live-range span, def-use distance) | Yes — pure graph+name based, already has infrastructure |

## Scope note

This is in-tree analysis for normalize's own code-intelligence surface (`normalize
analyze ...`), not a spec for an external consumer — the tables, the builder, and the
eventual detector all live in this repo. Thresholds, what counts as a "finding" vs
noise, and which detector shape(s) to wire up (pairwise comparison, ordering predicate,
graph-property check, entropy test) are deliberately left open here; they're
configuration decisions to make once real projection data exists to calibrate against,
not something to bake into the extraction layer.
