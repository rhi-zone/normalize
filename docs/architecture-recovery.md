# Architecture Recovery: What's Actually Solved

Research survey on mechanically extracting software architecture from source code — as a
field, not as a specific tool comparison. Written to prevent re-treading a known dead end:
"cluster the dependency graph and call the clusters the architecture" has a three-decade
paper trail showing it doesn't work the way it looks like it should.

Scope: software architecture recovery, reflexion models, dependency structure matrices
(DSM), module clustering (Bunch/ACDC/WCA), architecture conformance tools (ArchUnit,
Structure101, Sonargraph, Lattix, NDepend), code property graphs (Joern), Datalog-over-code
systems (CodeQL, Glean, Doop/Souffle), and cross-language fact extraction (SCIP/LSIF,
tree-sitter, Semgrep).

Confidence is marked per claim. Where a claim is this document's own inference rather than
a stated finding from a source, that's flagged explicitly — don't read an unflagged claim as
this document's opinion; it's someone else's stated result.

## 1. Which representations actually carry architectural meaning

Most of what's built in this space is a call/dependency graph with better rendering. Only
three representations were found to carry architectural meaning on their own, and in all
three cases the meaning comes from a human declaration, not from the extraction step:

- **Reflexion models** (Murphy & Notkin, FSE'95). An engineer hypothesizes an intended
  architecture — subsystems plus allowed dependency edges — and manually maps source
  entities onto it. The tool then diffs the source-derived dependency model against that
  intended model: convergences, divergences, absences. The architectural claim lives in the
  human-declared intended side; the source extraction alone is just a dependency graph.
  Validated on NetBSD's VM subsystem (~250K LOC) and Excel, per Murphy's own account.
- **DSM triangularization / layering detection**. A Design Structure Matrix is the same
  edge set as a dependency graph, reshaped into a matrix. What earns its keep is the
  algorithm run on top: reordering rows/columns toward block-triangular form produces a
  checkable claim — "this system is layered" / "here's the cycle that blocks a layering" —
  that a graph rendering doesn't surface on its own. Lattix is the most-cited production
  tool for this.
- **Human-authored conformance rules** (ArchUnit, deptrac, Structure101, Lattix rule sets,
  dependency-cruiser). "Layer X may not depend on layer Y," written by a person, checked
  mechanically. This is the dominant real-world pattern — see §3.

Everything else surveyed is a fact substrate, not an architecture representation: raw
call/import graphs, code property graphs (CPG/Joern — merges AST+CFG+PDG, but built and
used almost entirely for security/taint analysis, not architecture; no dedicated CPG
architecture-recovery literature was found), Datalog fact stores (CodeQL, Doop — operate at
call/type/points-to granularity, no module or layer abstraction), SCIP/LSIF (language-agnostic
but symbol/reference granularity — the cross-language equivalent of a call graph), tree-sitter
ASTs (uniform parsing, not uniform architecture semantics). All of these are precise, but
architectural meaning has to be imposed on top of them, either by a human or by a clustering
algorithm whose output itself needs human validation (§3).

Confidence: high. Convergent across every tool category surveyed, not one source's framing.

## 2. Source-alone vs. requires a human-declared target / labelled corpus / runtime trace

**Computable from source alone**: raw dependency/call graphs, DSM construction and
triangularization, structural clustering output (Bunch, ACDC, WCA), architectural-smell
detection (dependency cycles etc.), CPG construction.

**Requires human or runtime input to be architecturally trustworthy**:
- the intended-architecture side of any reflexion model (never automated away — see below)
- the rule set for any conformance tool (ArchUnit etc.)
- ground truth to *score* any recovery technique against — and this is a bottleneck on
  evaluating the field, not just on running it. Garcia, Krka, Mattmann & Medvidović
  ("Obtaining Ground-Truth Software Architectures," ICSE 2013) built a small ground-truth
  suite specifically because rigorous evaluation had been blocked for years by the lack of
  trustworthy ground truth to compare against — producing one requires sustained access to
  engineers who know the system
- microservice-decomposition tooling, which explicitly reaches for runtime traces and
  version-control history on top of static analysis, because source alone was judged to
  underdetermine the answer for that task

On the reflexion-model side specifically: follow-on work (automated clustering to bootstrap
the mapping, the HuGMe technique, a Naive-Bayes/ML classifier for source-to-module mapping,
arXiv:2109.09525) has partially automated *completing a partial human-declared mapping*. No
work found automates *inventing the intended architecture itself* — that side stays a human
artifact in every source found. This is the actual shape of the bottleneck: not "mapping
source to categories is hard," but "declaring the categories is a human act that hasn't been
automated."

Confidence: high. This split is stated directly across multiple independent lines, not
inferred.

## 3. The clustering-recovery mismatch — is the reputation fair?

Yes, and it's a compound failure, not a single fixable bug. Three converging causes, plus
the sharpest available empirical result:

- **Ground-truth problem, acknowledged as fundamental.** There often isn't a stable "correct"
  decomposition to score against, and building one requires the same expertise the tool is
  trying to substitute for (Garcia et al., ICSE 2013, above).
- **Objective mismatch, stated directly in the clustering literature.** Structural cohesion
  (what algorithms like Bunch optimize — maximize intra-cluster coupling, minimize
  inter-cluster coupling) and developer-intended decomposition are described as being in
  tension: one source on ensemble/hybrid clustering states that heterogeneous methods "often
  gain alignment by drifting from pure dependency modularity, a trade-off between structural
  cohesion and the developer-intended decomposition." Pushing the structural metric harder
  does not reliably converge on the human answer. ACDC's own designers reportedly framed it
  as "not introduced as an architecture recovery method, but as a clustering algorithm with
  the goals of... coming up with system decompositions that are close to those of experts" —
  an admission from within the field that pure structural clustering and expert-recognizable
  decomposition are different targets.
- **A named concrete confound: utility code.** Widely-used utility modules (logging, string
  helpers) have high fan-in from everywhere and structurally look like architectural hubs,
  even though developers don't think of them as an architectural layer. Confirmed only via a
  paper's title/thesis in search results ("Quality of the Source Code for Design and
  Architecture Recovery Techniques: Utilities are the Problem"), not its full empirical body
  — medium confidence on this one specifically.

**The sharpest evidence**: Garcia, Ivkovic & Medvidović ("A Comparative Analysis of Software
Architecture Recovery Techniques," ASE 2013) ran six state-of-the-art recovery techniques
against eight independently-verified ground-truth architectures. Two techniques consistently
outperformed the rest, but — their words — **even the best technique has "surprisingly low
accuracy."** This is the closest thing the field has to a self-assessment, and it's a
directly stated finding, not an inference from this survey.

Confidence: moderate-to-high. Three independent threads converge; the utility-code confound
specifically is weaker evidence (title/thesis only).

## 4. Cross-language architecture facts

Open, not solved, at the architecture level — though there's real, mature infrastructure one
altitude below it.

**Solved (symbol/reference granularity)**: SCIP (Sourcegraph) and its predecessor LSIF are
language-agnostic index formats — go-to-definition, find-references, find-implementations,
uniform across languages. Tree-sitter gives a uniform *parsing* interface across languages
(consistent AST access), though each language's grammar remains distinct — nothing in
tree-sitter itself defines "module" or "layer" language-neutrally. CodeQL and Glean share
analysis-engine infrastructure across per-language frontends. All of this is real and
shipped. None of it is architecture — it's the cross-language equivalent of a call graph.

**Unsolved**: no established, evaluated representation of module boundaries, allowed
dependency direction, layering, or coupling/cohesion that means the same thing across
languages was found. Two candidates exist, both flagged thin:

- **Glean's language-neutral schema layer** (Meta). The mechanism is confirmed real — Glean's
  own engineering writeup describes a schema-level abstraction, "similar to SQL views," that
  can abstract over language-specific data via its Angle query language. But no evidence was
  found that this currently models module/layer/boundary concepts specifically, as opposed
  to more universal facts like symbol definitions/references. **Thin: promising mechanism,
  unconfirmed application.** Would need direct verification against Glean's schema docs
  before treating "Glean has cross-language architecture facts" as true.
- **UniAST / ABCoder-style "universal AST"** efforts — a single named project attempt to
  build a cross-language entity-and-dependency representation on top of tree-sitter-style
  parsing. **Thin: one project's engineering solution, not a benchmarked or field-adopted
  method.**

Inference (flagged as this survey's own reasoning, not a stated finding): the reason this
looks structurally hard rather than merely unbuilt is that "module" and "layer" aren't
uniform syntactic primitives the way "function call" or "type reference" are. Rust's
crate/visibility system and TypeScript's file-as-module-with-no-enforced-visibility don't
share a frontend-level concept a language-neutral extractor could hook into directly. Every
architecture-level abstraction found anywhere in this survey (reflexion models, DSM layering,
conformance rules) is either human-declared or built per-language with no cross-language
claim made — none of them dodge this by finding a shared syntactic primitive.

Confidence: high on "unsolved," moderate on "here's the structural reason why."

**Separately thin, flagged as instructed**: an emerging LLM-based architecture-recovery
thread (named work: ArchAgent, arXiv 2601.13007; SAKE benchmark, arXiv 2606.29520; ECSA 2025
presentations) exists but is very recent — 2025/2026 arXiv numbering, seen only via search
snippets, evaluation rigor not independently verified. Treat as "a nascent thread exists,"
not "LLMs solve architecture recovery" or "LLMs solve the cross-language problem."

## 5. What practitioners actually do instead

The most confident single conclusion of the whole survey: every actively-used,
production-grade tool category found (ArchUnit, Structure101, Sonargraph, Lattix's dominant
use mode, deptrac-style tools) works by **conformance checking against a human-authored rule
set**, not by inferring architecture. The academic recovery literature (clustering,
reflexion, DSM layering) produces real, checkable structural claims, but the field's own best
empirical self-assessment says accuracy is "surprisingly low" even at the state of the art
(§3), and the field's own ground-truth literature treats "a trustworthy correct answer to
compare against" as a hard, mostly-unsolved prerequisite (§2). Mechanically-derived
architectural signal is real and worth extracting, but the field's own three decades of
results say to treat it as a hypothesis generator to check against human judgment — the
reflexion-model posture — rather than as ground truth on its own.

## Relevance to normalize

normalize's direction is inconsistency detection over lossy projections of code constructs,
not architecture recovery — worth being explicit that this survey answers an adjacent
question, not the one normalize is actually asking. Two places the two questions touch:

- **§3's clustering-mismatch analysis is a warning shot for any similarity/clustering step
  normalize builds**, not just for module-boundary clustering. The three-part failure
  (no stable ground truth, objective mismatch between the structural metric and what a human
  would call "the same pattern," and concrete confounds like high-fan-in utility code reading
  as meaningful structure) generalizes to any "cluster these projections and call the
  clusters equivalent" step — including the function-signature clustering and call-pattern
  fingerprinting already sketched in `docs/llm-code-consistency.md`. The Garcia et al. result
  ("even the best technique has surprisingly low accuracy" against verified ground truth) is
  a reason to expect the same shape of failure there without independent verification against
  human judgment, not a reason clustering is useless — it's a reason to treat cluster output
  as a hypothesis, per §5.
- **§4's cross-language finding bears directly on normalize's premise.** If normalize's
  inconsistency detection is meant to hold across languages — a projection of "this function
  handles errors inconsistently" that means the same thing in Rust and TypeScript — that is,
  per this survey, unsolved territory at the architecture/pattern-boundary level, not merely
  under-tooled. The solved layer (SCIP/LSIF/tree-sitter/CodeQL-Glean-engine-sharing) is
  symbol/reference granularity; nothing found extracts a cross-language fact at the "this is
  the same *kind* of structure" altitude that normalize's projections would need. This isn't
  evidence normalize's cross-language ambition is wrong — it's evidence there's no existing
  substrate to lean on for that specific step, and normalize would be building genuinely new
  ground there rather than adapting an established technique.

## Sources

- Murphy & Notkin, "Software Reflexion Models," FSE'95 / later journal treatment
- Garcia, Ivkovic & Medvidović, "A Comparative Analysis of Software Architecture Recovery
  Techniques," ASE 2013
- Garcia, Krka, Mattmann & Medvidović, "Obtaining Ground-Truth Software Architectures,"
  ICSE 2013
- Mancoridis, Mitchell, Chen, Gansner, "Bunch: A Clustering Tool for the Recovery and
  Maintenance of Software System Structures," ICSM'99
- Tzerpos & Holt, ACDC clustering algorithm, WCRE 2000
- Pruijt et al., "The accuracy of dependency analysis in static architecture compliance
  checking"
- Yamaguchi et al., code property graphs (CPG) concept; Joern
- Meta engineering blog, Glean open-source code indexing (2024)
- Le Blincoe et al., systematic mapping study on architectural smells, JSS
- arXiv:2109.09525 (ML classifier for reflexion-model source-to-module mapping)
- arXiv:2601.13007 (ArchAgent), arXiv:2606.29520 (SAKE) — both thin, see §4
- Sourcegraph SCIP / LSIF documentation; tree-sitter; Semgrep (Community vs. Pro
  cross-file/cross-module scope); Software Bertillonage (Davies, Godfrey, German, Hindle,
  MSR'11) — adjacent provenance-matching technique, not architecture recovery itself

## Related

- `docs/prior-art.md` — broader prior-art survey (program synthesis, coding agents)
- `docs/llm-code-consistency.md` — the clustering/fingerprinting approaches this survey's
  §3 warning applies to
- `docs/philosophy.md`
