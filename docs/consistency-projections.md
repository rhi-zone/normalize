# Consistency Linting via Projections

This document catalogues **projections** — lossy functions from a code construct to a smaller
value — as a substrate for a normalize capability: finding architectural inconsistency within a
single codebase. "Writers are prefixed but readers aren't." "This field is a newtype but its
sibling is a bare primitive." "`Value::String` exists when every other variant is interned."

This is a normalize concern, not an external consumer of normalize's facts. The fact tables
(`symbols`, `imports`, `calls`, `type_refs`, `symbol_implements`, `cfg_*`, `file_churn`,
`co_change_edges`, …) already exist for structural code intelligence; this document is about
what more can be projected from the same substrate, and what machinery would sit on top of it as
a normalize feature — not a downstream tool reading normalize's sqlite from outside.

## The frame

A **projection** P maps a code construct (a name, a signature, a symbol, a file, a subgraph —
any level) to a smaller value. Every projection induces an equivalence relation: two constructs
are alike-under-P if `P(a) == P(b)`.

A **detector** looks for a place where constructs that agree under one projection disagree under
another, or more generally, where a projection's values violate some expected regularity. The
**(P, Q) pair** — "things equal under P should also be equal under Q," with a finding being a
group that agrees on P but splits on Q — is *one* detector shape, not the definition. It's the
easiest one to state and the one this document leans on for illustration, but it is one member
of a family that also includes, at least:

- **ordering predicates over a sequence** — e.g. "within a `match`/`switch`, arms declared by a
  wildcard/catch-all case should sort last" is a property of an ordered sequence of projected
  values, not an equality between two projections.
- **graph properties** — cycle membership, layering violations, hub/leaf asymmetry (see §G) are
  properties of the dependency graph induced by a projection, not a pairwise comparison.
- **n-ary combinations** — some findings only make sense as agreement/disagreement across three
  or more projections at once (e.g. name-affix × declared-effect-kind × visibility, together).

The catalogue below is organized by what's being projected, not by detector shape, so that any
of these detector shapes can be built over it later. Sections close with pairs that look
promising specifically as (P, Q) instances, but that's an illustration of the family, not a
claim that it's the only useful shape.

**Thresholds, "what counts as a finding," and severity are configuration, decided later.** This
document is about which projections exist and what they'd take to compute — not about where to
draw the line between "interesting inconsistency" and "noise." Nothing below should be read as
proposing settled criteria.

## Grounding: what the substrate already provides

Fact tables live in the sqlite index built by `normalize structure` (see `crates/normalize-facts`
for DDL). As of this writing:

- **`symbols`**: `file, name, kind, start_line, end_line, parent, visibility, is_impl, complexity`
- **`symbol_attributes`**: one row per attribute/decorator per symbol
- **`symbol_implements`**: one row per interface/trait per symbol
- **`symbol_words`**: one row per word fragment per symbol, pre-split on
  camelCase/snake_case/PascalCase/SCREAMING_SNAKE boundaries — this is the substrate for most
  name-shape projections below, already computed
- **`imports`**: `file, module, name, alias, line, resolved_file, is_reexport`
- **`calls`**: `caller_file, caller_symbol, callee_name, callee_qualifier, callee_resolved_file, line, access`
- **`type_methods`**, **`type_refs`** (`source_symbol, target_type, kind, line`)
- **`cfg_blocks` / `cfg_edges` / `cfg_defs` / `cfg_uses` / `cfg_effects`** — per-function control
  flow, with `cfg_effects.kind` ∈ `{Await, Defer, Yield, Acquire, Release, Send, Receive}` (see
  `crates/normalize-cfg/src/lib.rs`)
- **`file_churn`**, **`co_change_edges`** — git-derived, file granularity

The richer in-memory `Symbol` struct (`crates/normalize-facts-core/src/symbol.rs`) additionally
carries `signature` (a raw string, not parsed into arity/params/return-type), `docstring`,
`attributes`, `implements`, `is_interface_impl` — but **not all of these are persisted to
sqlite**. Notably, `symbols` has no `docstring` or `signature` column even though the extractor
already produces both values. See the standalone callout below — this is a one-column change
that unlocks several projections at once.

One `Language` trait is shared across all tree-sitter frontends (`crates/normalize-languages/src/*.rs`),
so cross-language comparability is structural, not incidental — a projection defined once against
the trait applies to Rust and TypeScript (and every other supported language) alike, which makes
it worth more than a same-language-only projection wherever it's achievable.

Each entry below is marked:

- **[cheap]** a single-table scan or simple string operation, **[join]** needs a join across
  existing tables, **[graph]** needs transitive/fixpoint traversal
- **[now]** computable from what's already extracted, **[new]** needs new extraction (the raw
  material may already pass through a tree-sitter node during an existing pass, just not
  captured), **[unreachable]** not practically extractable from this substrate

## A. Name projections

1. **Case convention** — `snake_case` / `camelCase` / `PascalCase` / `SCREAMING_SNAKE` /
   `kebab-case` / `Train-Case`. [cheap][now] — derivable from `symbol_words` boundary pattern or
   regex over the raw name. Cross-language: the *interesting* comparison isn't "which case"
   globally but "which case, conditioned on (language, kind)" — a projection pair is implicit
   even in stating this one correctly.
2. **Affix presence** — prefix/suffix from a vocabulary: `get_/set_/is_/has_/to_/from_/with_/
   try_/maybe_` etc. [cheap][now] — string match on `name`. Don't hardcode the vocabulary; mine
   it (§M).
3. **Affix position** — same affix as prefix vs suffix vs infix (`parse_error` vs `error_parser`
   vs `parse_error_kind`). [cheap][now]
4. **Word count** in the tokenized name, via `symbol_words` group-by-symbol count. [cheap][now]
5. **First/last word** of the tokenized name (e.g. all symbols whose last word is "handler" —
   are they all classes, or does it drift?). [cheap][now if `symbol_words` retains ordinal
   position; [new] to add an `ordinal` column if it doesn't]
6. **Singular vs plural head noun** — `Item` vs `Items`, `getUser` vs `getUsers`. [cheap][new] —
   needs a pluralization heuristic (suffix rules: `s`/`es`/`ies`↔`y`), not a wordlist per se.
7. **Verb-noun order** — does the name start with a verb (`create_user`) or a noun
   (`user_creator`)? [join][new] — needs a POS heuristic, ideally mined from the corpus itself
   rather than an external list (words that appear first in many function names are probably
   verbs).
8. **Name vs signature agreement** — does `is_valid` actually return something bool-shaped? A
   (P, Q) pair in its own right: P = affix-derived expectation, Q = actual return shape. [join][new]
9. **Abbreviation vs spelled-out form** — `cfg`/`config`/`configuration`, `ctx`/`context`,
   `impl`/`implementation`. [cheap][new] — best built via mining (§M) rather than a hand-written
   equivalence table.
10. **Name similarity to siblings** (edit distance / shared-word overlap among symbols sharing a
    `parent`). [join][now] via `symbols.parent` + `symbol_words`.
11. **Name similarity to containing file/directory** — does the primary type match its filename
    (`UserService` in `user_service.rs` vs `service.rs`)? [join][now]
12. **Acronym casing** — `Http` vs `HTTP` vs `http`, `Id` vs `ID`. [cheap][now] — regex over `name`.
13. **Numbering/versioning suffix** — `foo2`, `fooV2`, `foo_new`, `fooLegacy`. [cheap][now]
14. **Boolean-name shape** — do bool-typed fields/predicate-shaped names consistently carry
    `is_/has_/can_/should_`? [join][partly now (name side) / new (type side)]
15. **Name entropy / vocabulary novelty** — is a name built from words used nowhere else in the
    module (hapax legomena)? Already related to `normalize analyze density`. [join][now] via
    `symbol_words`.
16. **Delimiter choice in compound string literals** — CLI flag names (`--foo-bar` vs
    `--foo_bar`), config keys — not a `symbols` construct, a string-literal projection (§L).
17. **"Is this an English word" per token** — dictionary-membership vs domain-jargon vs
    transliterated tokens. [cheap][new] — needs a wordlist.

## B. Signature / arity / parameter-shape projections

18. **Arity** (parameter count). [cheap][new] — parse `signature`, or better, extend the
    existing signature-extraction pass to emit a `symbol_params` table
    (`file, symbol, ordinal, name, type, has_default, is_variadic, passed_by`).
19. **Parameter kind mix** — by-value vs by-ref vs by-mut-ref (Rust `&`/`&mut`); positional vs
    destructured-object vs rest (TS). [new] — same table as #18; the tree-sitter node is already
    visited during signature extraction, so this extends an existing pass rather than adding one.
20. **Return shape** — bare value / `Option<T>` / `Result<T,E>` / `Promise<T>` /
    `T | undefined` / nullable-by-convention. Cross-language pairing matters here: Rust `Option`
    ≈ TS `T | undefined` ≈ TS `T | null` are the *same* semantic projection value in different
    syntax — worth normalizing once rather than per-language.
21. **Arity vs name-implied arity** — does `add(a, b)` stay binary across the codebase's
    arithmetic-verb functions? (P, Q) pair with #7/#2.
22. **Generic/type-parameter count**. [cheap][new] — `symbol_params`-style extension, or a
    dedicated `symbol_generics` table.
23. **Generic bound shape** — unbounded (`T`) vs single-trait-bounded (`T: Clone`) vs
    multi-bounded vs where-clause-only. [new]
24. **Produce/consume proxy for a generic parameter** — is `T` used only in input position, only
    output, or both, by scanning param types vs return type text. [join/new] — cheap once
    signature text is captured.
25. **Optional/default-param position** — trailing-only (conventional) vs interleaved. [new]
26. **Self/receiver shape** — `&self`/`&mut self`/`self`/no-receiver in Rust; `self`/`cls` in
    Python; instance vs static in TS. [cheap][now-ish] — `is_impl` + `kind=Method` gets partway;
    receiver mutability needs new extraction.
27. **Overload-set consistency** — for languages with overloading, do all overloads of a name
    agree on arity progression / return type? [graph][new] — cross-row over `symbols` grouped by
    `(file, name)`.
28. **Curried vs uncurried shape** — function returning a function vs taking all args at once.
    [new] — needs "is the return type itself callable" detection.
29. **Builder/fluent-return convention** — does a method return `Self`/`this`, and is that
    consistent across a type's method set? [join][new] — return-type extraction + group by parent.

## C. Type-level projections

30. **Primitive vs wrapper/newtype** — `u32` vs `UserId(u32)`, `string` vs a branded `Email`.
    [join][now-ish for the *declarations* via `symbols.kind=Struct/Type`; full shape detection
    ("is this struct a single-field newtype") needs [new] — a `struct_fields` table:
    `file, type, field_name, field_type, ordinal`.
31. **Nullability/optionality of a field or param** — `Option<T>`/`T?`/`T | null`/
    `T | undefined`/nullable-by-doc-only. [new]
32. **Openness** — sealed/exhaustive enum vs open union vs `#[non_exhaustive]`. [new] — needs
    attribute presence (have, via `symbol_attributes`) crossed with `type_refs`/
    `symbol_implements` fan-out.
33. **Interning/dedup status** — does this variant's field get interned (stored once, referenced
    by handle) vs stored inline redundantly? This is the load-bearing example the framework was
    stated against (`Value::String` vs interned siblings). [graph][new] — needs per-variant
    field-type classification crossed against known pool/arena types elsewhere in the crate.
    Hard, but the highest-narrative-value instance in this catalogue, worth a dedicated
    extraction pass rather than folding into generic type-shape projections.
34. **Field-ordering convention** relative to size/alignment. [new] — `struct_fields` + a size
    lookup.
35. **Static vs dynamic dispatch** — `dyn Trait`/`Box<dyn Trait>` vs `impl Trait`/generic
    `T: Trait`; TS analog: union-of-classes vs interface-with-generic. [new]
36. **Container choice for "a bunch of X"** — `Vec<T>` vs `HashSet<T>` vs `BTreeMap<K,V>` vs a
    third-party collection, across sibling fields playing the same conceptual role. [join][new]
37. **Error-type shape** — `String` errors vs `enum MyError` vs `anyhow::Error` vs
    `Box<dyn Error>`; TS: thrown string vs `Error` vs typed error classes. [new]
38. **Unit-of-measure encoding** — bare numeric (`f64` for seconds) vs wrapper (`Duration`). A
    semantically-loaded special case of #30, not a separate extraction pass.
39. **Type alias vs independently-redeclared structurally-identical type** — two types with the
    same shape declared separately rather than one aliasing the other. [graph][new] — needs
    structural type equality; expensive, but a strong candidate for surfacing real duplication a
    human wouldn't spot by reading.
40. **Wrapper-stack order** — `Rc<RefCell<T>>` vs `RefCell<Rc<T>>`, `Arc<Mutex<T>>` vs
    `Arc<RwLock<T>>` — the composition *order and choice* of generic wrappers. [cheap][new] —
    regex/parse over signature text; classic "half the codebase does it one way" material.

## D. Position / structural projections

41. **Parent kind** — module, class, impl block, or nested function. [cheap][now] via
    `symbols.parent` join.
42. **Sibling ordinal** within parent (declared 1st, 2nd, last). [cheap][now] via `start_line`
    ordering within the same parent.
43. **File grouping vs kind grouping** — are all `Error` types in `errors.rs`, or scattered?
    [join][now]
44. **Directory depth** from repo root. [cheap][now]
45. **Directory strategy: layered vs feature-sliced** — detectable indirectly by whether import
    direction correlates more with directory-sibling-ness or with kind-sameness. A (P, Q) pair
    over #44 and dependency direction (§G).
46. **Crate/module membership vs file** — same crate, different file: is API surface still
    consistent? [join][now for Rust, via workspace metadata already available through
    `ModuleResolver::workspace_config`]
47. **Colocation of definition and usage** — is a type defined near (same file/dir) its primary
    callers, or far? [graph][now-ish] via `type_refs`/`calls` resolved-file vs defining file,
    distance = directory-path edit distance.
48. **File symbol-density** as a covariate — does a symbol's complexity correlate with how
    crowded its containing file is? [cheap][now]
49. **Position relative to the file's "primary" symbol** — first top-level item (often the
    file's point) vs buried after ten others. [cheap][now]

## E. Visibility / export-surface projections

50. **Raw visibility keyword** — `pub`/`pub(crate)`/`pub(super)`/private; TS
    `export`/`export default`/none. [cheap][now] — `symbols.visibility`, though the current enum
    collapses to four buckets, so Rust's `pub(crate)` vs `pub(super)` vs `pub(in path)` may
    already be flattened to "internal" — worth checking whether that granularity is lost before
    relying on it.
51. **Visibility vs actual external use** — is a `pub` symbol ever referenced outside its own
    crate/module, via resolved targets in `calls`/`type_refs`/`imports`? Flags both
    over-exposure and under-declared/ad-hoc re-export. [graph][now]
52. **Re-export pattern** — is every "primary" type re-exported at the crate root
    (`pub use`), or only some? [join][now] via `imports.is_reexport`.
53. **Visibility of a method vs visibility of its containing type** — a public method on a
    private type, or a private method that's the only one on an otherwise-public type. [join][now]
54. **Export naming vs internal naming divergence** — is the name at the export boundary
    (`imports.alias`) different from the declared name, and is *that* itself consistent (always
    renamed on export vs never)? [join][now]
55. **Visibility stability over time** — does a symbol's visibility change across git history?
    [graph][new] — needs historical visibility diffing (§K).

## F. Effects / purity / control-flow projections

56. **Effect-kind set per function**, from `cfg_effects.kind` ∈ `{Await, Defer, Yield, Acquire,
    Release, Send, Receive}` — does this function have I/O-shaped or concurrency-shaped effects,
    or none? [join][now] — this table already exists and is under-used for exactly this.
57. **Declared-async vs actual-await-effect agreement** — a function whose signature/attributes
    mark it async but whose CFG has zero `Await` effects. (P, Q) pair: P = declared-async, Q =
    has-await-effect. [join][now-ish] — signature text scan + `cfg_effects`.
58. **Purity proxy** — zero effects, no calls to non-pure-looking callees, no mutable-ref
    params. Cross with name-verb (#7): do "pure-shaped" verbs (`compute_`, `to_`) actually score
    pure while "impure-shaped" verbs (`update_`, `save_`) don't? [graph][now] via
    `cfg_effects`+`calls`+params.
59. **Panic/exception surface** — does the function reachably call `.unwrap()`/`panic!`/`throw`,
    and is that consistent with a `Result`/checked-exception-declared signature? [graph][partial
    now via `calls.callee_name` pattern match; full version needs `EffectKind` extended with a
    panic/throw variant — currently absent — [new]]
60. **CFG shape at fixed complexity** — block-kind distribution (branch vs straight-line ratio)
    for functions sharing the same scalar `complexity` value; complexity is a scalar, shape
    isn't. [join][now] via `cfg_blocks`+`cfg_edges`.
61. **Early-return density** — mid-function return edges vs only-at-end. [join][now] via
    `cfg_edges` kind.
62. **Error-consumption shape at call sites** — `match`+explicit arms vs `?`-propagation vs
    `.unwrap_or`/swallow-and-continue. [new] — not currently a table; needs per-call-site
    classification of how a `Result`/`Option`/exception was consumed.
63. **Recursion** — direct self-call [cheap][now] via a self-join on `calls`; mutual/indirect
    recursion [graph][now] via cycle detection over `calls`.

## G. Dependency-direction / graph projections

64. **Import direction vs directory-layer convention** — does `services/` ever import from
    `controllers/` against a declared layering? [graph][now] via `imports.resolved_file` +
    directory taxonomy.
65. **Fan-in / fan-out** per symbol. [join][now] via `calls` grouped both directions.
66. **Dependency depth** — longest path from a leaf, or shortest from an entrypoint. [graph][now]
    via transitive closure over `calls`.
67. **Cross-language boundary role** — for polyglot repos, is this symbol on an FFI/wire
    boundary, and does its naming/visibility convention track the *other* language's convention
    rather than its own file's? [graph][now-ish] — worth checking what
    `crates/normalize-languages/src/ffi.rs` already captures.
68. **Import style** — namespace (`import * as foo`) vs named vs default; Rust
    `use crate::foo::Bar` vs `use crate::foo; foo::Bar`. [cheap][now] via `imports` shape.
69. **Cyclic dependency membership** — is this file/module part of an import cycle? [graph][now]
    — SCC over `imports.resolved_file`.
70. **Hub vs leaf role** — degree centrality in the call/import graph, checked against whether
    hubs systematically differ in naming/visibility/doc-presence from leaves. [graph][now]
71. **Layering violation via `type_refs`** — does a "low-level" type reference a "high-level"
    one (upward dependency), independent of call direction? [graph][now]
72. **Coupling asymmetry** — A calls into B far more than B is called from elsewhere (A is B's
    near-exclusive client) — worth checking whether such pairs have consistent visibility (B
    perhaps shouldn't be `pub`). [graph][now]

## H. Declaration-order / textual-layout projections

73. **Section ordering convention** — within a file/impl block: constructors before methods?
    trait impls before inherent impls? alphabetical vs grouped-by-visibility vs
    grouped-by-CRUD-verb? [cheap][now] via `symbols.start_line` ordering within parent.
74. **Blank-line/grouping density** between symbols as a visual grouping cue. [new] — no
    whitespace-run table currently; cheap to add via a raw-source scan.
75. **Declaration order vs call order** — are helpers declared before or after their first use?
    [join][now] via `symbols.start_line` vs `calls.line`.
76. **Alphabetical-order compliance** within a naturally-alphabetizable group (enum variants,
    export list, match arms). [cheap][now] — string comparison of consecutive siblings.
77. **File-length outlier vs symbol-count-per-file convention**. [cheap][now]

## I. Documentation / comment projections

78. **Docstring presence**, per symbol. [cheap][new] — exists on the in-memory `Symbol.docstring`
    but is not persisted to the `symbols` sqlite table today. **This is a one-column change that
    unlocks #78–#84 at once** — the extractor already produces the value; it's a persistence gap,
    not a missing extraction pass.
79. **Docstring presence vs visibility** — public-but-undocumented or private-but-documented (the
    latter is a real and common "over-documented internals" pattern). (P, Q) pair with #50.
    [new — blocked on #78]
80. **Docstring length distribution** by kind/visibility. [cheap][new — blocked on #78]
81. **Docstring dialect** — freeform prose vs structured (`# Arguments`, `@param`, doc-tests,
    JSDoc `@param {type}`) — consistency of dialect within one file/crate. [new]
82. **Doc-comment vs plain-comment choice** for the same apparent purpose — `///` (tool-visible)
    vs `//` directly above a symbol. [cheap][new] — raw comment-line scan distinguishing
    doc-marker from plain.
83. **TODO/FIXME/HACK annotation presence**, and clustering by author/module (age needs git,
    §K). [cheap][now-ish] — comment-scanning infra already exists (see the `no-todo-comment`
    rule test under `.normalize/rule-tests`).
84. **Doc/code drift** — does the docstring name a parameter that no longer exists in the
    signature? [join][new — blocked on #78, plus structured params from #18]

## J. Test-coverage / test-shape projections

85. **Has-a-test**, per symbol — reachable from a test-tagged root via `calls`, or named
    similarly to a test function. [graph][now-ish] — reachability query over `calls` restricted
    to test-marked roots.
86. **Test-to-code ratio** per module, checked against churn (§K) or complexity as a covariate.
    [join][now]
87. **Test naming grammar** — `test_foo_returns_x` vs `should_return_x` vs `it("returns x")` vs
    bare `foo_works` — consistency of the grammar across the suite. [cheap][now] via `symbols`
    filtered to test-attributed functions + `symbol_words`/regex.
88. **Test structure convention** — table-driven/parametrized vs one-test-per-case, via
    loop/macro presence in test bodies. [new]
89. **Assertion style** — `assert_eq!` vs `assert!(x == y)` vs a custom matcher, per call in test
    bodies. [join][now] via `calls.callee_name` filtered to test callers.
90. **Fixture/mocking convention** — shared helper vs inline duplication across tests in a
    module. [graph][new] — closer to clone detection than a fact-table query.

## K. Git-history projections

91. **Symbol-level churn** — `file_churn.commit_count` exists at file granularity; pushing to
    symbol granularity needs line-range-aware blame, not just file churn. [graph][new]
92. **Author diversity** per file/symbol — low diversity suggests one person's mental model,
    worth crossing with naming-convention outliers (a lone-author file is more likely to drift
    from house style undetected). [new] — not currently in schema.
93. **Co-change coupling without a static dependency edge** — files that consistently change
    together (`co_change_edges`, already exists) but have no static `imports`/`calls` edge
    between them: hidden coupling. [graph][now] — both input tables already exist, no new
    extraction required.
94. **Age since creation** (first commit touching a file/symbol) vs sibling age — is this the
    newest thing in an otherwise-stable module, i.e. hasn't converged to house style yet? [new]
95. **Rename history** — has this symbol been renamed, and did the rename fully converge to the
    codebase's current naming convention, or stall halfway (`getUserData` → `getUser` while a
    sibling still says `fetchUserData`)? [graph][new] — needs git rename tracking; expensive, but
    the kind of finding nobody would think to ask for unprompted, and a close match to the
    partial-rename shape {{user}}'s own prefixed-writers/bare-readers example suggests.
96. **Commit-message convention correlation** — do commits touching a module follow
    conventional-commit style consistently, as a weak proxy for "carefully maintained"? [new] —
    orthogonal to code facts, needs commit metadata.

## L. Syntactic-sugar / idiom-choice projections

97. **Loop form** — `for`/`while`/iterator-chain, chosen for structurally equivalent operations.
    [new] — needs a control-flow-shape classifier over function bodies, e.g. `cfg_blocks` kind
    sequences.
98. **Conditional form** — `if/else` chain vs `match`/`switch` vs ternary for structurally
    similar N-way branches. [new]
99. **Error-propagation sugar** — Rust `?` vs explicit `match`+`return Err`; TS `try/catch`
    wrapping vs `.catch()` chaining vs unchecked. [new]
100. **String-formatting mechanism** — f-string-equivalent vs concatenation vs `.join()`, for
     building "the same kind" of string (e.g. log messages specifically). [cheap][new] —
     callee-name/token pattern over `calls` + raw AST.
101. **Object construction sugar** — struct-literal vs builder-pattern vs `new()`-constructor,
     for types offering more than one. [join][now-ish] via `type_methods` presence of a
     `new`/`build` method vs literal-construction sites.
102. **Immutability declaration ratio** — `const`/`let`/`var` (TS), `let`/`let mut` (Rust) — ratio
     of mutable to immutable locals per function/author/module. [new] — needs local-binding
     extraction, not currently faceted.
103. **Equivalent-import-path choice** — importing the same external symbol via different paths
     across files (e.g. `lodash` vs `lodash/debounce` vs `lodash-es`). [cheap][now] via
     `imports.module` grouped by `imports.name`.
104. *(Deliberately excluded: pure-formatting axes — semicolon/brace/quote style. That's a
     formatter/linter's job, not a projection worth a detector here.)*
105. **Macro vs hand-written function for the same operation** — is a repeated pattern
     implemented as a macro in some places and by hand elsewhere? [graph][new] — needs
     near-duplicate-body detection.

## M. Cross-cutting / meta projections

These operate one level up: instead of applying a fixed projection, they discover what the
projection's vocabulary should be per-codebase, which is where most of the value past the
obvious projections sits.

106. **Mined-affix discovery** — instead of hardcoding `get_/set_/is_`, rank the first (or last)
     token of every name in a `kind` bucket by frequency and treat anything above a threshold as
     a discovered affix. Turns #2 from a fixed list into a self-updating one per codebase.
     [graph][now] via `symbol_words`.
107. **Mined synonym/abbreviation clusters** — cluster `symbol_words` vocabulary by edit-distance
     + containment (`cfg`/`config`/`configuration`, `ctx`/`context`) to build the equivalence
     table #9 needs, rather than hand-writing it. [graph][now]
108. **Projection stability across kind** — does projection P produce the same partition
     restricted to `kind=Function` vs `kind=Method`? A convention holding for free functions but
     not methods is itself worth surfacing, before even getting to a Q. [graph][now]
109. **Projection stability across language** — for a polyglot repo, does a
     cross-language-meaningful projection (visibility, effect-kind, nullability-shape,
     error-shape) produce comparable partitions in every language present, or does the
     convention only hold in one? Worth building "does this projection's definition even
     typecheck across languages" as infrastructure, not just checking it per-instance. [graph][now
     for the projections marked cross-language above]
110. **Second-order pair/shape mining** — rather than hand-picking which projections to compare,
     compute agreement/disagreement statistics between every pair (or n-tuple) of already-
     materialized projection columns and rank by how strongly they look like a candidate
     detector. This is the meta-tool that the "enumerate projections, don't chase patterns"
     framing points toward as an endpoint, not a fact about code — worth naming, not worth
     building until the projection machinery below it exists.

## N. Comment-content projections (extends §I)

§I's #78–#84 cover *whether* a comment exists, how long it is, what dialect it's in, and one
drift check (does the docstring name a param that's since been removed). This section covers
*what's checkable inside the comment's content itself*, prompted by a real specimen
(`packages/http-api-projector/src/dx.ts` in the `fractal` repo, six comments on ~180 lines) that
every projection in §I would have missed entirely, because none of the six were absent, short,
wrong-dialect, or drifted-from-a-param-list. All six were present, reasonably formatted, and each
said something the code already said or something that used to be true.

**The organizing claim — attribution note.** The frame below (a comment should carry the
*unfalsifiable* part — intent, rationale, why-not-the-other-thing — and anything checkable
against the code is either redundant with the code or will rot, so the checkable claim's mere
*presence* is the defect, independent of whether it's currently accurate) is the codebase author's
own framing, arrived at working through this specimen in conversation. It is not drawn from, or
claimed to match, any established practice in the comment-quality or documentation-linting
literature. It's recorded here as the organizing hypothesis for this section, not as settled
methodology.

### Worked example

The six `dx.ts` comments, mapped onto the families below:

| Comment (paraphrased) | Family | Tier |
|---|---|---|
| `// ====...====` divider before each section | #111 non-comment comment | reliable |
| header comment cross-referencing `docs/design/routing-and-transforms.md § DX` | #113/#115 reference format | reliable (existence) / needs classification |
| "it's ~7 lines over `api()` + `op()` + `http.*`" | #118 rotting quantity | noisy proxy |
| "Built from three pieces, none of them new machinery" | #118 rotting quantity | noisy proxy |
| prose restating `opts.transforms`'s own doc comment | #117 signature restatement | noisy proxy |
| "the `library-api` example one level deeper" | #119 unresolvable-by-construction | gated, weak detector |

No item in this table is a §I doc/code-drift case (#84) — nothing here had gone stale relative to
a parameter list. That's the point: this family of finding is orthogonal to what §I already
covers, not a refinement of it.

### Grounding: what exists today for comments specifically

(Checked directly against the source, not assumed — see `crates/normalize-languages/src/traits.rs`
and `crates/normalize-facts-core/src/symbol.rs`.)

- `Language::extract_docstring` (`traits.rs:333`) and `Language::extract_module_doc`
  (`traits.rs:498`) exist and already encode each language's doc-comment marker convention as
  Rust code — Rust `///`/`//!`, Python leading `"""`, Go pre-`package` comments, JS/TS `/** */`,
  Ruby leading `#` block, plus Lua `---`/R `#'` via a shared `extract_preceding_prefix_comments`
  helper. There is **no trait method exposing marker syntax as data** (no "what are this
  language's comment markers" table) — it's implicit in each language's implementation, not a
  fact a detector could read generically.
- `Symbol.docstring` (`symbol.rs:124`) captures doc-marker-prefixed comment text only, per
  symbol, and is not persisted to sqlite (§I's existing #78 note). It has no counterpart for
  "the plain `//` comment that was actually sitting there instead" — that text is never captured
  at all today, by any pass.
- `extract_module_doc` is a **separate code path** from `extract_docstring` — file/module-level
  doc text feeds `ViewReport.summary`, not `Symbol.docstring`. A file-level check can't ride on
  the per-symbol machinery.
- The `no-todo-comment` rule (`.normalize/rules/no-todo-comment.scm`,
  `((line_comment) @match (#match? @match "TODO"))`) is a raw tree-sitter structural query
  matched via `normalize-syntax-rules` — there is no generic "get the comment text associated
  with symbol X" primitive; each rule writes its own query against whatever comment node kind
  the grammar exposes.
- `check_refs.rs`'s `broken-ref` rule is the closest existing reference-resolution logic, but it
  runs **only over markdown prose** (backtick code spans), resolving symbol names and
  filesystem paths — it does not look at comments in source files, and does not parse `§ heading`
  fragments at all.
- Markdown headings are already first-class: `SymbolKind::Heading` (`symbol.rs:63`) is extracted
  by `markdown.rs` for both ATX and setext headings, into the ordinary symbol index. `docs/x.md §
  Heading` resolution can reuse this directly — it's the one piece of this section that needs no
  new extraction at all.
- No comment fact table (per-comment row: file, line range, text, associated symbol) exists
  anywhere in `normalize-facts` or `normalize-facts-core`.

Net: comment text as a queryable fact barely exists yet — only the doc-marker-prefixed subset,
only per-symbol, not persisted. Most of what follows needs a comment→symbol/line association
primitive built first; the doc says so per-item rather than assuming it.

### Reliability tiers

Coordinator's re-read of this section, checked against the above, corrected one framing (#120
below is renamed from "correctness" to "consistency" — see that item) but otherwise holds. These
families are **not peers** — presenting them at uniform confidence would be its own inconsistency.
Four tiers, weakest-assumption-first:

**Tier 1 — cheap and mechanically reliable.** The check is a direct read against ground truth
(filesystem, symbol index), no semantic judgment involved.

111. **Divider / decoration / ASCII-art comments** — `// ====...====`, box-drawing separators,
     banner comments carrying no information beyond visual grouping. [cheap][new] — a content-shape
     check on comment text: repeated-character run above a length threshold, or a low
     alphanumeric-to-symbol-character ratio. Needs no resolution machinery, just comment text
     (which itself needs the association primitive above). Minor known false positive: a comment
     that legitimately reproduces an ASCII diagram or table would also trip this — rare enough not
     to gate the detector on, but worth a size/context escape hatch rather than claiming zero
     false positives.
113. **Bare-path / `path:line` existence** — does the referenced file exist, does the line number
     fall within it. [cheap][new for source-comment case] — plain filesystem/line-count checks once
     a token is classified as path-shaped (has a path separator and a known extension, or an
     explicit `:line` suffix). Reliable *given* the token is correctly recognized as a path in the
     first place — recognition is easy for well-formed tokens (`route.ts`, `route.ts:189`) and is
     exactly what gates into Tier 3 below for anything less lexically distinctive (a bare word like
     "route" is ambiguous with prose).
114. **`§ heading` existence** — does the named heading exist as a `Heading`-kind symbol in the
     referenced markdown file. [cheap][now for the resolution half, since `SymbolKind::Heading`
     extraction already exists in `markdown.rs`] — the one item in this section needing no new
     extraction at all, only a query. Scoped to files normalize has actually indexed; a reference
     into an unindexed file (different repo, generated doc, etc.) can't be checked, which is a
     coverage gap, not an unreliability in what it does check.

**Tier 2 — cheap to compute, but a noisy proxy, not a fact.** The detector runs cheaply; what it
returns is a heuristic classification that will misfire in identifiable, named ways. The doc
should say what it misfires on, not just that it "needs new extraction."

112. **Commented-out code** — a comment whose text is (or once was) a syntactically valid
     statement in the surrounding language, not prose. [new] — attempt-parsing the comment's text
     against the language's own grammar is mechanical (tree-sitter can parse the string, per
     language, the way §L's idiom-choice items already lean on the grammar), but a bare
     "did it parse" signal misfires on short comments that are incidentally valid, e.g. `// noop`
     or `// x` parsing as a valid identifier expression on their own. Needs a length/complexity
     floor — multiple tokens, presence of an operator/assignment/call — before the parse-success
     signal is trustworthy. Inherently per-language (see "Cross-language status" below), unlike
     #111 which is language-agnostic despite living in the same "non-comment comments" family.

117. **Derivable-from-signature restatement** — comment prose that restates a param name, return
     type, or the symbol's own name already visible in its signature. [join][new] — deciding a
     sentence *restates* rather than merely *mentions* a param is a semantic judgment, not a string
     match. A naive param-name substring detector will both **over-fire** on legitimate rationale
     that happens to name a param ("`opts.transforms` is intentionally swappable so callers aren't
     locked into the default pipeline order" — mentions the param, but the sentence's content is
     unfalsifiable rationale, not a restatement) and **under-fire** on paraphrased restatement that
     avoids the literal identifier ("takes the list of route rewriters to apply, in order" said
     right next to a param already typed `transforms?: ReadonlyArray<...>` — restates the type
     without using the token `transforms`). A workable version likely needs semantic similarity
     between the comment span and the structured signature text (#18/#20, themselves [new]
     elsewhere in this doc), not exact matching. Flag output as "restatement-shaped," not "is a
     restatement."
118. **Rotting quantities in prose** — numeric counts/size claims about code ("~7 lines", "three
     pieces", "N cases") embedded in comment text. [cheap][new] — a bare cardinal-number regex
     can't distinguish a claim *about this code's own size or composition* from any other number in
     prose: "retries up to 3 times" or "returns HTTP 404" are numbers, but they describe runtime
     behavior/domain values, not the code's own shape, and aren't rot-prone in the same way (an
     HTTP status code doesn't drift when someone adds a line). The workable signal is a number
     adjacent to a countable-noun phrase whose referent resolves to a code construct — lines,
     functions, pieces, cases, branches, params — rather than a domain concept. Still a proxy: "the
     three retry attempts" (domain constant, stable) and "three pieces, none of them new machinery"
     (code-shape claim, rot-prone) look identical to a bare noun-phrase matcher without that
     distinction built in.

**Tier 3 — gated on an unsolved sub-problem.** The family is real, but the thing it depends on —
detecting that a span of prose *is* a reference at all — doesn't have a general solution, so the
item can't be presented as "buildable," only as "worth naming."

115. **Reference-format consistency** — every reference-shaped token in comment text projects to a
     format class: `docs/x.md § Heading`, bare path, `path:line`, bare filename-in-prose, prose
     symbol-mention. Mixed classes within one file is the finding. [cheap][new] — this inherits
     Tier 1's reliability *only* for lexically well-formed tokens (a path separator, a `§`, a
     `:digit` suffix are distinctive enough to classify mechanically). It silently **undercounts**
     for anything reference-shaped but not lexically marked as such — those fall through to #119
     rather than being classified here, which means "no mixed classes found" can mean either "this
     file is consistent" or "this file's references aren't in a form this detector can see."
116. **`path:line` landing on the intended symbol** — not just "is line N in-bounds" (Tier 1) but
     "does line N still fall inside the *symbol the comment meant*." [join][new] — this needs
     knowing what the reference meant, which the reference itself may not state (a bare `route.ts:189`
     doesn't name a symbol to cross-check against). Workable only when the comment text
     independently names a symbol near the `path:line` token, or via a git-blame join asking "what
     was at that line when this comment was written" (which pulls in §N's history-dependent tier
     below) — not solvable from a snapshot alone in the general case.
119. **Unresolvable-by-construction references** — a reference that points at something by
     description, not by any parseable coordinate: "the `library-api` example one level deeper."
     [new] — the underlying sub-problem, *detecting that a prose span is reference-shaped at all*
     when it carries none of #115's lexical markers, has no general solution here; only a
     backtick-quoted identifier followed by a locating phrase from a hand-maintained, necessarily
     incomplete list ("one level deeper," "above," "the usual way," "elsewhere") is proposable, and
     that's a weak, best-effort detector, not a reliable one. Expect this to be dominated by false
     negatives — most unresolvable references will not match the locating-phrase heuristic and will
     simply not be flagged. Worth naming precisely because it's the worst class for cross-session
     drift (nothing else in this catalogue can even attempt to flag it), not because a good detector
     for it currently exists.

**Tier 4 — depends on a convention the repo hasn't necessarily declared.** The detector needs an
*intended* state to compare against, and that intended state is itself a per-repo choice, i.e.
configuration — this tier can only ever produce a (P, Q) consistency check against a declared or
mined convention, never a standalone correctness check.

120. **Comment-kind consistency** (re-tiered from an earlier "correctness" framing, which
     overclaimed — a plain `//` comment sitting where a doc comment could go is not wrong by any
     language rule, only inconsistent with a convention the repo may or may not have committed to).
     Is comment-shaped explanatory text using the language's doc-comment syntax (`///`, `/** */`,
     `//!`, Python module `"""`, R `#'`, Lua `---`), including at file/module level specifically —
     `extract_module_doc` is a separate path from `extract_docstring`, so this needs its own
     top-of-file scan per language, not just a per-symbol check. [cheap][new] — the per-language
     marker convention already exists as code (`Language::extract_docstring`/`extract_module_doc`);
     the gap is capturing "there was comment-shaped text immediately preceding this symbol that did
     *not* use the doc-marker syntax" at all, which needs a marker-agnostic nearest-preceding-comment
     extraction (a generalization of `extract_preceding_prefix_comments(node, content, prefix)`
     with no `prefix` filter). Whether inconsistency here is a finding at all is exactly what makes
     this Tier 4: a codebase may deliberately reserve doc-comment syntax for exported symbols only,
     in which case a private helper's plain `//` note is correct *for that repo's convention*, and
     the detector needs that convention as an input, not a universal doc-vs-plain rule.

### History-dependent families (not snapshot-computable)

Two more families surfaced in the same conversation as the specimen, and they're a different kind
of thing from #111–120 above: not a text property of the comment, but a property of its *edit
history*. Both require commit history as a first-class input — not "harder to compute from the
sqlite substrate," but categorically outside the [cheap]/[join]/[graph] × [now]/[new]/[unreachable]
tagging this document otherwise uses everywhere, which implicitly assumes a working-tree snapshot.
§K's #91–96 already established this dependency for churn/age/rename projections generally; these
two apply it specifically to comment and doc text, and both ride on gaps §K already flags rather
than introducing new ones.

121. **Freshness** — a comment or doc describing code that has since moved underneath it: the
     annotated symbol's line range churned across commits while the comment lines above it didn't,
     or at doc-file granularity, `docs/foo.md` sat untouched while everything it references
     churned. [graph][new] — symbol-granularity freshness is #91's per-symbol churn primitive
     (line-range-aware blame across renames, not yet built — same blocker, not a new one) applied
     to the comment-span/annotated-code pair specifically. Doc-file-granularity freshness is
     coarser and closer to buildable today: `file_churn` (commit count per file, already exists)
     crossed against the churn of whatever `docs/foo.md` references — reusing #113–115's reference
     extraction to know what a doc file "describes" in the first place, so this item is downstream
     of Tier 1–3 above, not independent of them.
122. **The bandaid effect** — the history *shape* of edits to a comment/doc span: ratio of
     pure-line-additions to rewrites-of-existing-lines, whether additions cluster at the tail, and
     whether earlier text is ever revised when later text is added. [graph][new] — needs per-line
     diff classification (added/removed/modified) across the full commit history of a span, which
     is strictly finer-grained than any existing churn primitive (`file_churn` counts commits per
     file, not lines-changed-vs-lines-added within a file). The boundary is genuinely fuzzy at the
     edges, not just hard to compute: a "rewrite" that preserves some of the original lines while
     changing others reads partly as an append and partly as a revision, so any ratio this produces
     is a continuous signal to threshold against (a §-level "what counts as a finding" question,
     deliberately left as configuration per this doc's framing), not a binary append/rewrite label.
     This is the family the codebase author cares about most, and the reason why: a doc that only
     ever grows by appending, never gets rewritten wholesale when the model underneath it changes,
     is the observable trace of a gap *between agent sessions* — no session that only appended was
     able to see, or revise, the model the earlier text encoded. An unresolvable reference (#119) is
     the same failure caught one step earlier, before it's even had time to accumulate append-only
     history.

### Cross-language status

Per this document's existing standard (a projection defined once against the `Language` trait is
worth more than a same-language-only one) — checked against what's actually shared vs. per-language
here, not assumed:

- **Language-neutral once comment text is available as a string**: #111 (divider detection),
  #113–116, #119 (reference-shaped-token handling — text patterns, not language syntax), #117–118
  (signature-restatement and rotting-quantity detection are textual once a structured signature/
  count exists to compare against — #117's dependency on structured signature data, #18/#20, is a
  pre-existing gap in this doc, not new to §N). #121–122 inherit whatever per-language boundary
  detection §N's other items already need (correctly attributing a comment span to a symbol), so
  they don't add a new per-language surface of their own.
- **Needs a per-language definition, already partly present**: #120 — the doc-marker convention
  itself is inherently per-language (Rust `///` vs Python `"""` vs Lua `---`), but this isn't a gap
  so much as a fact already captured in code via `Language::extract_docstring`/`extract_module_doc`
  per language; what's missing is exposing it as data-a-detector-can-read rather than
  logic-baked-into-each-impl.
- **Needs a per-language definition, not yet present anywhere**: #112 (commented-out code) needs a
  per-language parser/grammar to attempt-parse comment text against — inherently language-specific
  even though the projection concept (§L's territory generally) transfers.

## Near-duplicates worth collapsing

- **#2 (affix presence) / #3 (affix position) / #13 (numbering suffix)** are one "decompose the
  name into (prefix-set, stem, suffix-set)" projection viewed three ways — implement once,
  project three ways.
- **#30 (primitive-vs-wrapper) / #38 (unit-of-measure)** — #38 is #30 specialized to a physical
  unit; no separate extraction pass needed.
- **#56 (effect-kind set) / #58 (purity proxy)** — #58 is #56 plus a filter (zero effects and no
  mutating calls). Implement #56 as the primitive, #58 as a derived view.
- **#64 (import-direction-vs-layer) / #71 (type_refs layering) / #67 (cross-language boundary
  role)** are the same "does dependency direction respect declared architecture" question
  instantiated over three different edge tables (`imports`, `type_refs`, cross-language
  `calls`). Worth one shared layering-violation primitive parameterized by which edge table
  feeds it, rather than three bespoke passes.
- **#78 / #79 / #80 / #81 / #82 / #84** (all docstring projections) share one blocker:
  docstrings aren't persisted to sqlite even though the extractor already produces them on
  `Symbol`. Adding that one column unlocks six projections at once — the single highest-leverage
  "needs new extraction" item in this catalogue, and it isn't really new extraction at all.
- **#91 (symbol-level churn) / #94 (symbol age) / #95 (rename history) / #121 (comment freshness,
  symbol-granularity half)** all need the same underlying primitive: per-symbol git blame/log
  mapped through line-range tracking across renames. Worth one `symbol_history` fact table rather
  than four bespoke passes.
- **#113 (bare-path/path:line existence) / #114 (§ heading existence) / §I's `broken-ref` /
  `check_refs.rs`** are the same "does this reference resolve" question over two different text
  sources (comments in source files vs. markdown prose) that happen not to share an implementation
  today. `check_refs.rs` already does the path/symbol-name half for markdown; extending it to also
  read comment text (once that's captured at all — see §N's grounding) and to parse `§` fragments
  covers both #113/#114 without a second bespoke resolver.

## Illustrative (P, Q) pairs

Shown as one detector-shape family among several (see "The frame," above) — not a claim that
these are configured, thresholded, or ready to ship as rules. Each is here because both sides
are cheap/now against the current substrate, or because the finding shape is otherwise notable:

- **#93**: co-change coupling with no static dependency edge. Both input tables already exist;
  zero new extraction.
- **#56 × #2/#7**: declared/name-implied effect vs actual `cfg_effects` set — e.g. functions
  named like getters that actually have `Acquire`/`Release`/`Send` effects.
- **#33**: interning consistency — the framework's own worked example. Highest narrative value,
  also the most graph-heavy of the type-level projections; likely worth a dedicated extraction
  pass (`struct_fields` + pool/arena cross-reference) rather than folding into a generic
  type-shape projection.
- **#50 × #78**: public-but-undocumented / private-but-documented, once docstrings are persisted.
- **#39**: structural type duplication without an alias — expensive (needs structural type
  equality), but the kind of finding a human skimming the code is unlikely to notice.
- **#95**: a rename that stalled halfway across siblings — expensive, novel, and a close match
  in shape to a partial-rename version of the prefixed-writers/bare-readers example.
- **#117/#118 (§N, Tier 2)**: comment prose restating a signature or carrying a rotting count —
  the specimen that motivated §N. Included here explicitly as a *noisy-proxy* example, not a
  cheap/now one like the rest of this list — see §N's tiering for what it misfires on before
  treating its output as a finding rather than a candidate.

## Where this would live in normalize

Not addressed by this document, left for a follow-up design pass once the projection catalogue
above is agreed:

- which projections graduate from "catalogued" to "extracted" first (the docstring-persistence
  gap in §I is the cheapest starting point — no new extraction, just a schema + pipeline change;
  §N's #114, reusing existing markdown heading extraction, is a similarly cheap starting point for
  the comment-content families specifically)
- whether a general comment→symbol/line association primitive and a comment fact table (file,
  line range, text, associated symbol, marker-kind) get built as shared infrastructure before any
  of §N's Tier 1–3 items, or whether each detector keeps writing its own tree-sitter query the way
  `no-todo-comment` does today — §N's grounding notes this doesn't exist yet in any generic form
- what a projection/detector expresses as — a new fact-rule-adjacent DSL, an extension of the
  existing Datalog engine (`fact-rules.md`) with the projection tables as additional relations,
  or a dedicated `normalize analyze consistency`-style subcommand
- how thresholds, severities, and "is this a finding" configuration are exposed to users, given
  that this document deliberately leaves those undecided — this applies with extra force to §N's
  Tier 2/3 items, whose output is explicitly a candidate signal, not a fact, until thresholded
