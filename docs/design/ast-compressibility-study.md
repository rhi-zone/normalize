# AST compressibility study

empirical measurements on how well ASTs compress and where structural complexity concentrates, run against three real codebases (normalize, server-less, fractal). this is evidence for an encoder design that factors a codebase into norms + residual, where the residual should land at semantically meaningful choice sites.

**date:** 2026-08-31
**corpus:** 3,693 files, 63.7 MB source, 16.1M AST nodes across 3 repos
**tool:** normalize syntax ast (tree-sitter based), gzip as lower-bound control
**script:** experiment ran via a node.js script invoking normalize per-file, computing Shannon entropy, conditional entropy, subtree shape frequency, and per-node surprise analysis

## method

for each source file in the three repos:

1. parsed with `normalize syntax ast --json --depth=999` to get the full CST
2. extracted four separate streams from the AST:
   - **structure**: pre-order traversal of all node `kind` values
   - **identifiers**: text content of leaf nodes whose kind is/ends with `identifier`
   - **literals**: text of leaf nodes whose kind contains `literal`/`string`/`number`/etc
   - **comments**: text of comment nodes
3. computed per-file metrics: Shannon entropy per stream, conditional entropy H(child_kind | parent_kind), subtree shape frequency (depth-4 truncated shapes), gzip ratios
4. residual analysis (phase 2): built corpus-wide transition probabilities P(child_kind | parent_kind), then re-walked a stratified 500-file sample computing per-node surprise (-log2 of transition probability), categorized each node as structural_choice / structural_required / identifier_choice / literal_value / comment_content / punctuation

skipped: node_modules, target, .git, build artifacts, binary files, cache dirs. of 6,420 candidate files, 3,693 parsed successfully (rest were unparseable extensions or empty).

## finding 1: AST structure is massively more compressible than raw source

gzip on raw source averages 0.39 (compresses to 39% of original). but the **structure stream alone** compresses dramatically further. example from dx.ts (the slop probe file):

| stream | gzip ratio |
|--------|-----------|
| raw source | 0.334 |
| identifier stream | 0.283 |
| structure stream | **0.075** |

structure compresses to 7.5% -- 4.5x better than raw source. this means tree structure carries enormous redundancy that a purpose-built encoder can exploit, far beyond what raw-text compression captures.

global subtree shape stats confirm this: only **224,323 unique depth-4 shapes** across **16.1M total nodes** = **72x reuse ratio**. the vast majority of AST structure is repeated pattern.

## finding 2: parent type removes half the structural entropy

| metric | bits/node |
|--------|----------|
| unconditional structure entropy H(kind) | 4.00 |
| conditional entropy H(child_kind given parent_kind) | 1.73 |

knowing the parent's node type cuts entropy by 57%. this is the first-order regularity an encoder should exploit: given a parent type, the child type is substantially determined. a context-aware code model (even just bigram parent-child) captures most of the structural redundancy.

## finding 3: where the irreducible surprise concentrates

after factoring out the corpus-wide transition probabilities, the remaining surprise distributes as:

| category | % of total surprise | node count | mean bits/node |
|----------|-------------------|------------|----------------|
| structural_choice | 45.0% | 897,641 | 2.20 |
| punctuation | 39.2% | 1,068,859 | 1.61 |
| literal_value | 8.9% | 225,300 | 1.74 |
| identifier_choice | 6.2% | 113,277 | 2.38 |
| comment_content | 0.5% | 11,896 | 1.80 |
| structural_required | 0.2% | 20,774 | 0.43 |

the key result: **structural_choice nodes carry 45% of total surprise at 2.2 bits/node mean**. these are the nodes where the code author made a real decision (which statement type, which expression form, which pattern to use). they're NOT anonymous entropy -- they're at syntactically meaningful choice points.

punctuation (39%) is high because tree-sitter models punctuation as separate nodes, and the specific punctuation token depends on context (e.g. which bracket, which operator). this is a grammar artifact more than a real "decision."

identifiers carry only 6.2% of total surprise -- naming choices are more predictable than structural choices in these codebases.

structural_required (nodes with < 1 bit of surprise given their parent) is negligible at 0.2% -- almost every structural node carries at least some information. the grammar doesn't fully determine the tree.

## finding 4: high-surprise structural nodes ARE idiom decisions

the top decision sites (structural_choice nodes with > 3 bits surprise, count >= 3) are:

| surprise | parent -> child | count | what it means |
|----------|----------------|-------|---------------|
| 17.1 | pair -> parenthesized_expression | 10 | grouping inside object literal |
| 16.4 | token_tree -> break | 3 | break in macro body (unusual) |
| 15.2 | pair -> ternary_expression | 11 | ternary as object value |
| 14.9 | pair -> new_expression | 9 | constructor call as value |
| 14.8 | object -> method_definition | 26 | method in object literal |
| 14.6 | arguments -> async_block | 9 | async block as fn argument |
| 14.4 | pair -> function_expression | 37 | function literal as value |
| 14.1 | arguments -> if_expression | 5 | conditional as argument |
| 13.8 | pair -> as_expression | 8 | type assertion as value |
| 13.3 | pair -> binary_expression | 39 | computed expression as value |

these are recognizable idiom choices: "i put a ternary here instead of a plain value," "i used an async block as an argument," "i defined a method on an object literal." an encoder that flags these as choice points would be labeling something a human reviewer would also notice.

the very highest-surprise nodes (18+ bits) were parse errors and minified JS artifacts -- genuine anomalies but not "decisions." in a clean corpus these would be filtered.

## finding 5: per-language residual structure varies significantly

for Rust (945K bits total surprise):
- structural_choice: 38.9% at 2.95 bits/node
- punctuation: 35.0% at 1.99 bits/node
- identifiers: 17.9% at 2.24 bits/node

for TypeScript (352K bits total surprise):
- structural_choice: 39.8% at 3.06 bits/node
- punctuation: 29.4% at 1.79 bits/node
- identifiers: 15.4% at 2.60 bits/node
- literals: 14.4% at 4.56 bits/node -- TS literals carry much more surprise per node

for HTML (1,705K bits total surprise):
- structural_choice: 64.3% at 1.85 bits/node -- HTML is almost all structure
- punctuation: 35.6% at 1.41 bits/node
- near-zero identifier/literal/comment surprise

for JSON (837K bits total surprise):
- punctuation: 45.7% at 1.25 bits/node
- literals: 31.0% at 1.38 bits/node -- JSON is values + structure, nothing else
- structural_choice: 23.3% at 2.40 bits/node

HTML has the highest shape reuse (151x) and lowest gzip ratio (0.12). Rust and TypeScript are structurally similar in their residual breakdown. JSON's surprise is split between punctuation and literal values.

## finding 6: slop probe (dx.ts) lights up on comments and identifiers

dx.ts (`fractal/packages/http-api-projector/src/dx.ts`) compared to fractal's average:

| metric | dx.ts | fractal mean | ratio |
|--------|-------|-------------|-------|
| structure entropy | 5.31 | 3.37 | 1.58x |
| identifier entropy | 4.85 | 0.88 | **5.5x** |
| comment entropy | 4.25 | 0.64 | **6.7x** |
| identifier reuse ratio | 4.51 | 1.00 | 4.5x |
| unique node types | 73 | 27.8 | 2.6x |
| subtree shape reuse | 6.47 | 26.6 | 0.24x |
| gzip ratio | 0.334 | 0.421 | 0.79x |

the standout signals: **comment entropy is 6.7x the fractal mean** and **identifier entropy is 5.5x**. the comments and naming patterns in this file diverge dramatically from the rest of the codebase. structure entropy is elevated (1.58x) but less extreme -- the code's syntactic choices are unusual but not wildly so; it's the content (names, comments) that's most anomalous.

shape reuse is only 0.24x the mean -- far fewer repeated patterns, consistent with code that wasn't written following the codebase's structural conventions.

note: fractal is ~70% JSON files by count, which pulls down the language-agnostic means. comparing dx.ts to the TypeScript-only fractal baseline would give tighter ratios but the direction is the same.

this is partial confirmation that an entropy-based measure can detect slop, but with a significant caveat: the signal here comes from identifier and comment streams, not from structural decisions. an encoder focused purely on tree structure would see elevated entropy in dx.ts but the strongest signal lives in the leaf-node content.

## implications for encoder design

1. **tree structure is the easy win.** 72x shape reuse and 57% entropy reduction from parent conditioning mean a shape-dictionary + context-aware encoder can remove most structural cost. this is the low-hanging fruit.

2. **the residual is NOT anonymous noise.** 45% of post-conditioning surprise sits at structural_choice nodes that correspond to recognizable idiom decisions. an encoder that outputs "decision at line N: chose X over Y" is feasible because the high-surprise locations genuinely ARE choice points.

3. **identifiers and literals are the hard part.** they carry 15% of total surprise but at higher per-node information (2.4 and 1.7 bits respectively). a name is a decision that can't be predicted from grammar alone -- it requires semantic context (what does this function do? what naming convention is this codebase using?). this is where an LLM-backed model might add value, but also where MDL-flavored compression gets most interesting: a name that costs many bits against the codebase's naming norms IS the kind of anomaly the system should flag.

4. **comments barely matter in the bit budget** (0.5% of surprise) but they're the strongest slop signal in dx.ts (6.7x baseline). for inconsistency detection specifically, comment entropy relative to the codebase norm may be a cheap, high-signal heuristic even though comments are a tiny fraction of the total.

5. **language-specific baselines are necessary.** HTML and JSON have fundamentally different surprise profiles from Rust and TypeScript. a single global model would waste bits modeling HTML's punctuation patterns when processing Rust, or vice versa.

## limitations

- the corpus included some generated/cached files (.normalize/diagnostics.json, .desloppify state files, agent session logs) that aren't human-authored source. a cleaner corpus filtering to git-tracked source files only would be sharper.
- identifier extraction depends on the tree-sitter grammar having `identifier` as a node kind. languages where the grammar doesn't use that name (markdown, HTML, bash, TOML, JSON) show zero identifier entropy, which is a measurement artifact not a real finding.
- the residual analysis used a stratified 500-file sample, not the full 3,693 files.
- surprise is computed from corpus-wide transition frequencies, which mixes all languages. language-specific transition tables would give tighter per-language residual estimates.
- gzip as a control is very conservative -- it doesn't know about tree structure at all. the gap between gzip and a purpose-built encoder is almost certainly larger than gzip vs raw.

## raw data

experiment script: scratchpad session artifact (not committed)
full results JSON: scratchpad session artifact (not committed)

## addendum (2026-09-04): form-choice counts and a single-file trace

measurements gathered while writing `strict-validation-and-context-surfacing.md`, moved here because that doc is about the mechanism and this one is about measurements.

fractal (504 ts files): `export function` 627 vs `export const … = () =>` 29; `??` 714 vs `||` 40; `for … of` 526 vs `.forEach` 40; `switch` 52 vs chain-shaped `else if (x === …)` arms 97. real minority forms in every group checked, in a well-kept corpus.

dx.ts (181 lines, half comments): structure is ordinary (one rare construct, a return-ternary with zero corpus hits; ten unrolled identical guard lines); all three exported function names have a first token no other export uses; two defaults hidden in bodies; one comment reference that doesn't resolve (`opts.fallback`, the type has only `idParam`); one comment claim the body contradicts ("wires the rest for you"); and nearly all of the ninety comment lines restate the code or another symbol. this matches the study, which found dx.ts anomalous in names (5.5×) and comments (6.7×), not structure (1.6×).

per file, almost any file written without looking at the counts first gets flagged somewhere, because a file with a few percent of flagged sites has at least one. per site, a few percent. written through the tool, zero.
