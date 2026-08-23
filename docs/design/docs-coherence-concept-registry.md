# Docs Coherence via Concept Registry (Types-for-Docs)

## Problem

Docs (site + doc comments) drift into incoherence because coherence is a global property produced by local edits, and every *restatement* of a concept is an unchecked copy. Patching individual docs after the fact is a bandaid. Holding the whole corpus in context to check consistency doesn't scale. Hand-maintained mental-model docs (e.g. an "authority map" of which doc owns which concept) are an unacceptable authoring burden — they're just more docs that can drift.

Concrete motivating case: crescent's typechecker docs describe constraint solving in ~3 docs from different eras, with a hand-maintained authority map deciding which one is current. Restatement across those docs is exactly the failure mode this targets.

## Design

Reify the shared vocabulary, the way types make large codebases coherent without anyone holding a full mental model. Coherence becomes referential integrity (local, mechanical) instead of pairwise semantic agreement (global, n²).

### Registry

A directory of tiny declaration files, one per concept.

- Frontmatter: `term`, `aliases`, optional `distinct-from`.
- Body: definition, invariants, home (source file/section).
- One concept = one home.

### Prose rule

Docs and doc comments *reference* concepts (links or `@concept` tags) — they never restate them. Restatement is the incoherence vector.

### Linter (dumb, pre-commit, zero LLM)

1. A declared term/alias appears unlinked in any doc/comment → error.
2. A reference target is missing → error (referential integrity).
3. A new declaration is added → lexical overlap scan against existing terms + aliases → collision requires either linking to the existing concept or an explicit `distinct-from`.
4. A declaration is edited → checker prints the blast radius from the link graph (every doc + comment referencing it) → that list is the only human review surface.

## Why this works

Semantic drift can then only live *inside* one declaration at a time — local and findable, one edit fixes all consumers.

The residual unclosable leak: paraphrase-restatement that avoids the term lexically. Shrinkable via optional flag-only sweeps, never zero.

## Relation to normalize's own `CONTEXT.md`

normalize's `CONTEXT.md` ("Ubiquitous Language") is already a hand-rolled single-file version of the registry half of this design — term + `_Avoid:_` (≈ `distinct-from`) + definition, one entry per concept. It has no linter enforcing rule 1 (unlinked restatement) or rule 4 (blast-radius-on-edit) against the rest of `docs/`. Worth a look as a seed corpus if this scheme gets built out here.
