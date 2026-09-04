# strict validation and context surfacing: one codebook, two queries

design pass on the two threads left open at the end of the mdl / naming-grammar conversation (session `session_017sWkYmVGo9GnUbuvihPRto`, 2026-09):

1. **strict validation.** reject the vast majority of possible programs without that turning into friction for whoever is writing (human or agent).
2. **context surfacing.** an agent (or person) writing code without knowing what already exists, producing duplication and inconsistency.

hard constraint carried in from that conversation: **no llm and no heuristic anywhere in the mechanism.** not minimized, banned. and it still has to beat the heuristic approaches.

this doc is a design, not a roadmap. it says what the mechanism is, why the two threads are one substrate, where the earlier conclusions get refined, and where determinism can't reach. anything speculative is marked as such. the empirical grounding is `docs/design/ast-compressibility-study.md`; the companion essay for the "codebook" vocabulary is `github-io/docs/decision-stream.md` (`/home/me/git/rhizone/github-io`).

---

## 0. what "heuristic" means here, so the ban is checkable

the ban is only enforceable if "heuristic" is defined sharply enough to test a design against. working definition:

> a heuristic is a decision rule whose output is not a certificate. it says "probably X" and offers nothing you can check independently of how it was computed.

three consequences that matter for everything below:

- **deterministic is not the same as non-heuristic.** `bits > 12.0 → inconsistent` is fully deterministic and is a heuristic: the threshold is a guess about where "anomalous" starts, and a site on either side of it carries no certificate. same for `jaccard > 0.85 → duplicate`. the landed `normalize-mdl-*` crates compute exact bit costs (fine) and then expose them as top-n rankings (also fine, for a human looking at a list). the moment a ranking or threshold decides accept/reject, it is a heuristic in the gate.
- **"indistinguishable under the declared model" is not a heuristic.** it is an exact statement: given this model, these two things map to the same canonical form. the model is declared and inspectable, the map is a function. this replacement (similarity → indistinguishability under a stated quotient) is the single most load-bearing move in this design, and it is what lets the mechanism stay deterministic without being useless.
- **the mechanism is the gate, not the tooling around it.** things that *propose* codebook entries for a human to ratify (an llm, minhash, a ranking by bits) are not in the mechanism, because a wrong proposal costs nothing: nothing is accepted on the proposal's say-so. this is the same shape as the decision-stream essay's "generator proposes, exact oracle ratifies, author ratifies." the ban applies to anything whose output is *acted on without a certificate*. under this reading the existing `similar-blocks` / `similar-functions` minhash commands are legitimate as discovery tools and illegitimate as anything ci gates on. that is already how `docs/design/duplicate-detection.md` positions them.

everything below is designed against this definition. where a piece can't meet it, section 8 says so instead of softening the definition.

**the doc's tests, applied to the doc.** this document introduces structures (sets, orders, selectors, examples) and it is subject to its own rules (1.4: self-application). several drafts of later sections failed for one reason: a structure was introduced to answer the question at hand and was not run through these tests before it was written. so, stated once, the tests a new claim in this doc has to pass before it is written down, in the order they bite:

1. **certificate** (this section): does the claim's output come with something checkable, or is it "probably"? popularity, a reference corpus, a maintainer's pick, and a heuristic ranking all fail here.
2. **closure** (1.3): if the claim is a list, a partition, an ordering, or "exactly n kinds," what proves it complete? no proof, no cardinality, no sum type means it is open, and it is written as open.
3. **style or semantic** (3.6): if the claim picks a form, is it picking among proven equals (then no form is correct, and the pick is a recorded convention) or asserting correctness (then it needs the want, or a proof)?
4. **equivalence with side conditions** (3.7): if the claim says two things are the same, what rule says so, and what are its side conditions? an example that "looks" equivalent is not admitted until they are stated.
5. **relative or absolute** (section 12): is the claim about the program, or about the pair (program, codebook)? "derived" means derived from the codebook and the sites above; "correct" means the behaviour.
6. **verified** (`CLAUDE.md`): if the claim is empirical (what codebases do, what a tool does, what a file contains), was it checked against the source, or asserted?

a claim that fails one of these is not fixed by wording; it is withdrawn and re-derived from the sections that already hold.

---

## 1. the substrate: a codebook

the source conversation settled that consistency = compressibility and that a codebase is its own spec. the decision-stream essay names the thing the corpus compresses against: the **codebook**, the small shared dictionary of structure such that every part of the codebase is cheap to describe *given* the dictionary.

this design makes the codebook a concrete, queryable artifact. its entries are **explainers**: each is a deterministic function from a site to "explained by this entry" or not, admitted with a statement of what grounds it. the kinds of explainer are an open set (1.3 says why); the ones this doc uses are:

| explainer kind | what it is | what it explains |
|---|---|---|
| **pattern** | a verdict on a decision class: which canonical forms (under a named canonicalizer, section 3) are admitted at that class. every class has a verdict by construction, see 1.1 | "this shape, here, is normal" |
| **word** | a vocabulary entry: lemma, part of speech, contract (checkable constraints on anything named with it), `distinct-from` list | "this name means this concept and nothing else" |
| **operation** | a named, correct-by-construction edit, defined as a fixed composition of tree-edit primitives | "this is how code got here" |
| **contract** | a commitment on a declaration (1.2); explains a site that is forced by unification against committed use sites, or by dataflow between committed steps (3.4) | "nothing else could go here" |
| **decision** | reference (a selector, possibly matching many sites) + reason + invalidation condition | "this site deviates on purpose, and here is the license" |

the decision explainer is special in one way only: it is the one whose license is written by a person rather than derived, so its count is the meter (section 6).

a **hole** (a declared unimplemented step, a deferred type, an unfilled body) is a decision whose reason is "deferred" and whose invalidation condition is "when filled," and which carries a **contract**: the commitment the level above verifies against and the eventual fill is verified against (3.4). it is not a separate kind. this matters: every in-progress state of a top-down design is fully accounted for under the same rule as a finished one.

the invariant the whole design enforces, stated once:

> **every site in the codebase is explained by at least one admitted explainer. nothing is anonymous.**

"explained" is a membership test, not a score. (an earlier draft said "exactly one of" four fixed kinds; a site can be both a pattern instance and an operation's output, and the four were not exhaustive, see 1.3.)

**explained is not fixed. the claim is total detection, not total resolution.** two different claims, and only the first is made:

- **detection is total, asymptotically.** every site is either explained or rejected; nothing is silently neither. what "explained" can mean grows by admission (1.1, 8.3) toward covering everything, and the pair no admitted relation connects is still two visible things, never a silent miss (3.7). when a later section says the mechanism "catches" or "rejects" almost all real code, that is this claim: every inconsistency is *flagged*, with a certificate.
- **resolution is partial, on purpose, and stays partial.** of what is flagged: a style-class site conforms automatically (2.2, 3.6); a semantic-class site waits for a person to ratify the verdict and then conforms; and a site whose deviation is intended gets a decision record and is **never corrected**, because the record *is* its explanation. a decision record is a licensed exception, and licensed exceptions are permanent residents, not a queue that empties. so "every site explained" is reached by a mix of fixing and licensing, and the licensed share is exactly the note-burden meter, which the design drives down and never to zero (8.4).

so the mechanism promises that nothing slips through, not that nothing stays. a reader who takes "rejects 99.99% of programs" (section 11) as "auto-fixes 99.99% of programs" has read the second claim into the first. this is the refinement of the source conversation's "no anonymous residual": residual was framed there as "costs anomalously many bits." here it is "matched by no codebook entry." the bit cost is used exactly once in the mechanism, at admission (section 3.2), never at the per-site gate.

### 1.1 complete by construction, open by admission: which sets are which

"the codebook grows by admission" and "the codebook is complete by construction" sound contradictory. they are about different sets, and the design has to say which is which or "open" quietly becomes "has gaps."

complete by construction, meaning there is no state in which a thing is neither covered nor rejected:

- **the decision-class space, per canonicalizer and per grammar version.** a decision class is a place a canonicalizer's domain offers more than one alternative (for the positional canonicalizer: a parent kind with more than one admissible child kind, enumerable from the grammar's `node-types`; for the naming canonicalizer: a symbol kind that needs a name; for the layout canonicalizer: a directory that needs children). each canonicalizer declares its class space as part of its admission, and each such space is finite and closed in the source conversation's legitimate sense: it mirrors a sum type the canonicalizer's domain already has. what is open is the set of canonicalizers and the grammar version, and a change to either is a whole-corpus transaction like any other. so the codebook holds a **verdict for every class**, never "no entry": *forced* (one admitted form), *multimodal* (m admitted forms, each an explicit entry), or *free* (no admitted form; every site in this class needs its own decision record). the default verdict for a class nobody has tightened is *free*, which is the strict one: it accepts nothing without a record. openness is only ever "which classes have been tightened from free to forced/multimodal," and tightening is what mdl admission (3.2) does. a class can never be in an "unvisited" state that silently accepts.
- **the accepted corpus.** the gate rejects any site with no explanation. so at every commit, every site in the codebase is explained. a gap in the pattern, word, or operation sets does not produce an unexplained site; it produces a rejection or a decision record. the codebook is complete over the codebase by construction, independent of how mature its entries are.
- **edits.** tree-edit primitives are provably complete for tree transformations; every edit is an operation or a counted raw write. no edit is unreachable and no edit is unaccounted.

open by admission, meaning the set grows and growth is an explicit reviewable event:

- which classes have been tightened (verdicts move free → multimodal → forced, and back when a verdict turns out wrong; never silently in either direction).
- which words exist (a name whose tokens do not all resolve is rejected, so the vocabulary is complete over accepted names).
- which named operations exist.
- which canonicalizers exist.

one rule ties them: **changing the codebook is a whole-corpus transaction, in both directions.** a new verdict, word, operation, or canonicalizer is re-run against the whole codebase before it lands, and every site it newly rejects or newly explains is resolved in the same commit. retracting one is the same transaction with the sign flipped: every certificate that used the retracted entry is recomputed, every site that was explained only through it is reopened, and each is re-explained, deferred, or recorded in the same commit. that requires certificates to be derivations that name their premises (which entries they used), so that a retraction can enumerate its blast radius instead of hoping. the invariant holds at every commit, not eventually, and nothing in it requires the codebook to only ever grow.

the bootstrap cost this implies is real and is the meter, not a gap: on day one against a legacy corpus, every class is *free* and the decision-record burden is the entire codebase, which is `KL(taste ‖ empty codebook)` from the decision-stream essay, said in the design's own units. the discovery lane (mdl rankings, or anything else, section 0) exists to propose tightenings for the high-frequency classes first. a pragmatic variant that some deployments will want: a fourth verdict, *unreviewed*, that accepts sites provisionally and counts them, with the count held by `normalize-ratchet` so it can only go down. that is still complete by construction (the state is explicit and counted, nothing is anonymous); it is a strictness dial, and whether a project turns it on is the project's call, not this design's.

### 1.2 what a contract is, concretely

"contract" is used for holes (section 1), words (4.2), and top-down verification (3.4). one definition:

> a contract is the set of propositions a declaration commits to, that anything above it may rely on and anything filling it must satisfy.

it has layers, the layer boundary is exactly "what the current checker's language can carry," and the ladder is open (a new checker is a new rung). the current rungs:

| layer | example proposition | who discharges it |
|---|---|---|
| **type** | `fn load(path: &Path) -> Result<Config, LoadError>` | unification. the parent already wrote `let cfg: Config = load(p)?;`, so the callee's return type is forced to `Result<Config, _>` and a body returning `Config` is rejected |
| **effect** | `load` performs io; `parse` performs none | an effect system, where the language has one. in rust this layer is not in the type language, so it is value-level for rust today |
| **value** | precondition `!src.is_empty()`; postcondition `Ok(c) ⇒ 1 ≤ c.port ≤ 65535`; invariant on the deferred type `Config`: "whenever a `path` field is added, it is absolute" | entailment in a decidable fragment (refinement types over a decidable theory, smt-backed obligations, bounded checks with the bound in the certificate). none in the fact base today |

the type/value line moves as the type language grows: `port: u16` is type-level and `1 ≤ port ≤ 65535` is value-level in rust, and the same proposition is type-level in a refinement-typed language (`port: {n: u16 | 1 ≤ n ≤ 65535}`). so "no checker for contracts beyond types" means, concretely: propositions about *which* values (not which *kinds* of values) have no discharger until the fact base carries a decidable value theory. an example of a top-down obligation that lives there: `main` commits "if `load` returns `Ok` then `run` receives a config whose `path` is absolute"; it follows from `load`'s postcondition and `run`'s precondition, and only a value-level checker can say so.

section 8 refers to the fragment the checker can discharge as `L`. everything below is relative to that `L`, and `L` is a thing the design chooses and grows, not a fixed fact about the world.

### 1.3 register of closed sets, each with its grounding

rule applied to the whole doc: **anything without an objective truth behind its closure is open by admission.** a closed set is legitimate only when it mirrors something already closed (a proof of completeness, a cardinality, a sum type the domain has). the sets this design keeps closed, and why:

| closed set | grounding |
|---|---|
| edit primitives: assert a fact, retract a fact | complete for transforming any finite set of facts into any other (retract `A∖B`, assert `B∖A`), and minimal as an idempotent pair (neither alone is complete; the single primitive "toggle" is complete but its effect depends on prior state, so it is not a function with a stated postcondition). insert/delete/relabel on tree nodes is the derived form for one encoding; see 1.4 |
| verdict kinds: forced, multimodal, free | the cardinality of the admitted subset of a class: 1, more than 1, 0. exhaustive by arithmetic. context-conditional verdicts are the same three indexed by context; "unreviewed" (1.1) is a dial on *free*, not a fourth kind |
| "forced" | admissible set has cardinality 1 |
| the two query directions, `explain` and `provide` | a binary relation has exactly two directions |
| the two edit layers, primitives and compositions | basis versus span; a partition, not a taxonomy |
| the decision-class space of one canonicalizer at one grammar version | mirrors the sum types of that canonicalizer's domain (1.1) |

everything else that looks like a fixed list in this doc is open, and the earlier drafts had several of them closed by convenience. corrected:

- **explainer kinds** (section 1): were four, presented as exhaustive; they were not (forcedness by unification explained sites and was none of them). open; the table lists the current five.
- **surfacing keys** (2.1): were "three keys"; they are the admitted explainers read in the `provide` direction, so one per explainer, open.
- **contract layers** (1.2): type / effect / value is the current ladder, the same one `inferred-opinionation.md` lists; the ladder is open (a new checker adds a rung).
- **the forcedness table** (3.4): one row per explainer, open.
- **the identifier splitter** (4.1): an earlier draft called snake/camel/pascal/kebab splitting "unambiguous." camel case with initialisms (`parseHTTPRequest`) is not; a split rule is a convention, admitted per project like the rest of the naming grammar.
- **the decision-record schema** (section 6): reference, reason, invalidation are *required* fields; they are the minimal schema by the user's judgement, which is not a proof of completeness, so further fields are open by admission (a `supersedes` link, an `alternatives` list, whatever a project needs), never silently.
- **what a canonicalizer erases** (3.1): named-nodes-only, leaf-text erasure, body erasure are choices grounded in an empirical study, not in a proof; each is part of that canonicalizer's declaration, not a fixed rule of the design.
- **the naming grammar's productions and prefixes** (4.1): already open per project; restated here so the example grammar is not read as the grammar.

### 1.4 is it infinitely extensible? unbounded in kind, self-limiting in bulk, one structural constraint

the question, asked directly: with everything open by admission, is there a ceiling anywhere, a place where "add one more" stops being possible or stops being free? worked through per layer.

**the primitive layer is a base, not a ceiling, and it is not tree-shaped, and not graph-shaped either.** two earlier drafts stopped early in the same way. the first said insert/delete/relabel is complete "for trees" and a graph would need "its own basis." the second generalized to graphs and carried insert/delete/relabel along unexamined. both were defaults, not derivations. the derivation:

- *the substrate.* the most general finite discrete thing is a **finite set of facts over a finite signature**: tuples `r(a₁, …, aₙ)` where `r` is a relation name and the `aᵢ` are values. trees (parent-child and sibling-order facts), dags, graphs (binary facts), hypergraphs (n-ary facts), functions (facts with a functional constraint), orders, weights, sorts, nesting, relations over relations (by reification: a fact gets an id and becomes a value) all encode into it without loss, and they are inter-encodable among themselves (any finite relational structure encodes into a plain graph with polynomial blow-up). so "graphs" was not more general than "trees" in any way that matters; both are presentations of the same thing, and the choice among presentations is a cost decision (reification adds values; hyperedges avoid it). this is the finite-model-theory setting, and it is the right level to state the mechanism at because everything past it is an encoding, not an extension. the signature is open by admission like everything else.
- *the basis, re-derived rather than carried over.* to go from fact set `A` to fact set `B`: retract every fact in `A∖B`, assert every fact in `B∖A`. so **assert** and **retract** are a complete basis, two primitives. "relabel" is retract plus assert; "insert node" and "delete node" are assert and retract of the facts a value appears in (or of a unary existence fact). minimality: neither primitive alone is complete (assert-only cannot shrink a structure, retract-only cannot grow one). a *single* primitive is complete, toggle (symmetric difference with one fact), but its effect depends on the prior state, so it is not a function with a state-independent postcondition, and "a move is a function" (section 5) needs exactly that. so the design's basis is the two idempotent primitives, which is also the delta form every incremental engine and every datalog evaluation already uses. a consequence worth having: codebook entries, decision records, and certificates are facts too, so the same two primitives edit the codebook, and "changing the codebook is a whole-corpus transaction" (1.1) is literally a set of assert/retract facts applied under one commit.
- *cost, separated from completeness.* what tree edit distance adds over this is that the *minimal* edit between two trees is computable in polynomial time; the general version (graph edit distance) is np-hard. the design never needs minimal edits, only a complete basis and a deterministic lift (section 5), so nothing is lost.
- *canonical forms* (the dedup canonicalizer, 3.1). on trees, subtree hashing is linear because subtrees are well-defined. on graphs the same job is canonical labeling, which is the graph isomorphism problem: decidable, with exact tools (nauty-style canonical forms), at a cost that is quasi-polynomial in theory and fast in practice. the exact form is required; hashing schemes that can collide non-isomorphic structures (weisfeiler-leman and the like) would be a heuristic if used as "same," and stay in the discovery lane. a cost, not a wall.
- *positional context* (the top-down canonicalizer). "parent kind" becomes "typed neighborhood": the labels of incoming relations and the kinds of their sources. grammar-grounded class enumeration then needs a schema for the structure (the graph analogue of a grammar); without one, classes are corpus-observed, the same fallback section 10 already lists for trees.
- *holes and top-down construction* (3.4). refining a node into a subtree becomes refining a hyperedge into a subgraph, which is hyperedge replacement, a studied graph-grammar formalism that generates cyclic structures without difficulty. the hole-with-a-contract story is unchanged.
- *forcedness, contracts, transactions, records.* constraints over a structure; nothing about shape.

so the closed thing is "assert and retract over finite fact sets," one closed set with one proof, not one per substrate, and "finite fact set" is the class of everything that has a finite discrete representation at all (1.5 takes that to its widest form). what is tree-specific is the current implementation (tree-sitter, `normalize-mdl-ast`, `normalize-refactor`), and generalizing it is unbuilt with known costs, never impossible. the same holds for every closed set in 1.3: a set closed by proof or cardinality is a floor that never needs to move. a ceiling would be a set closed *without* a proof that blocks growth, and the audit removed those.

**count is unbounded and its cost is linear, not compounding.** `explain(site)` runs every admitted explainer, so a whole-corpus pass is `sites × explainers`, and a transaction is bounded by its blast radius under dependency tracking. adding an explainer adds its own cost once; nothing multiplies. certificates grow one premise per explainer that contributed. all linear.

**the one structural constraint: joint decidability is not automatic.** 8.3 requires every version of `L` to be decidable. that has to hold for the *combination*, not per explainer, because forcedness (3.4) intersects admissible sets across explainers, and two decidable constraint languages do not combine into a decidable one for free: unification modulo an equational theory is undecidable in general, combining decidable theories needs conditions (disjoint signatures and the like, the nelson-oppen shape), a rewrite canonicalizer plus a type layer is exactly such a pair. explainers whose constraint languages do not interact (layout and types, say) compose as a product and need nothing. explainers whose languages do interact must be admitted *with a combination argument*, and some pairs are provably not admittable together. so the extensible space is not "any explainer" but "any explainer whose joint check with the admitted ones stays decidable." that is a constraint on *which* additions, never a cap on *how many*, and it is the only place in the design where adding one more can be structurally impossible rather than merely costly.

**bulk is self-limiting, if the admission inequality is applied uniformly.** an earlier draft applied the mdl inequality (3.2) to patterns only; words, operations, and canonicalizers were admitted by process alone. that leaves the codebook free to bloat, and a codebook of ten thousand entries is not the "reviewable spec" 8.5 promises. the tightening: **every explainer except decisions must pay for itself**, shortening the total description length of corpus plus codebook by more than its own length. a vocabulary word used once compresses nothing and is refused; an operation never applied is refused; a canonicalizer that merges nothing is refused. decisions are exempt on purpose: they are the measured debt, and a single-site decision costing more than it saves is exactly what the meter is for. with that rule the codebook's total length can never exceed what it saves, so growth is unbounded in *kind* and bounded in *bulk* by the corpus it serves. "infinitely extensible" is true in the only sense that matters: nothing is closed that lacks a proof, and nothing is admitted that does not pay.

**self-application terminates.** codebook entries are artifacts with structure, so they are sites, so they need explaining. that does not regress: a codebook whose explainers cover its own entry language explains itself, the way a grammar for grammars is written in the language it describes. a fixed point, not a tower.

### 1.5 scope: any structured artifact, with a per-domain degradation profile

an earlier draft of this section asked "which programming languages does this apply to." that was the wrong axis. nothing in the design is about code: the substrate is *structured artifacts* (section 1's tree, `docs/philosophy.md`'s "the codebase is one tree"), the layout canonicalizer already runs on directories, `docs-coherence-concept-registry.md` is the same mechanism pointed at prose, and every layer is keyed to a property of the artifact, not to a language. programming languages are one instance. config formats, filesystem layout, documentation, build and infrastructure definitions, schemas, ui trees, and anything else with structure are others, each with its own profile on the same table.

each layer assumes one artifact property; a domain that lacks it loses that layer, and the loss is always "more records," never a silent gap (the forcedness check errs toward *not forced*, 3.4).

| property the artifact needs | layer it enables | without it |
|---|---|---|
| parses to a tree with a finite, *informative* kind alphabet | structural and positional canonicalizers, class enumeration, verdicts | no tree at all (binaries, images, free prose without a markup grammar): only the layout canonicalizer applies. an **uninformative alphabet** (lisps and other homoiconic languages, where almost every node is `list` and the decision lives in the head symbol's text; json and yaml, where the alphabet is `object`/`array`/`pair` and the decision lives in the key) parses fine but the positional canonicalizer sees little. those need an admitted canonicalizer keyed on leaf text (head symbol, key path), a domain-specific explainer, not a ceiling |
| the tree *is* the artifact | every layer above structure | **a generation step between the tree and the thing that runs**: macros and preprocessors in code (rust macros, c's preprocessor; the study measured `token_tree` as an opaque high-surprise site for exactly this), templating in config and docs (helm charts, jinja2 producing html, kustomize overlays), string-built sql, `eval`. the tree seen is the generator; the generated artifact is not a site until the domain's own expander produces a tree the tool can see. cross-format artifacts (a template in one grammar producing another) are two grammars in one file; embedded-block support makes each part a site in its own grammar, and the seam is a contract at the edge |
| names are lexical words in a splittable convention | naming grammar, vocabulary, concept trie | **symbolic, case-less, or absent names**: apl-family code, minified output, single-letter conventions, scripts without case; directory and file names are names and qualify; json keys and yaml keys qualify; binary formats and images have none. without it the naming layer is empty and duplication prevention falls back to structure and contracts |
| static, lexical binding between references and definitions | correct-by-construction operations (free-variable and capture handling) | **dynamic or string-built binding**: elisp's dynamic vars, shell, `eval`, reflection by string; in config, references resolved at deploy time by an external tool (env-var interpolation, remote state). an operation like extract-function or move-item cannot guarantee reference integrity for that domain, so it cannot be admitted as correct-by-construction there. edits go through primitives and get a record |
| a queryable static type discipline | type-layer contracts, forcedness by unification, `provide` by contract | **untyped or gradually typed** artifacts: the type layer is empty or partial and every commitment types would have forced is a record (section 10 names this the highest-risk obligation). note the ordering this produces across domains: a schema-checked config language (dhall, cue, nickel, a json-schema-validated document, terraform with typed providers) has *more* of this property than python or javascript, so it sits higher on the table than "real code" does. filesystem layout has none of it |
| a decidable contract fragment for the properties the project cares about | value-layer `L` | **concurrency, distribution, interleaving** (a model checker as the rung, tla+-shaped); **performance and resource properties** (a resource-aware type system); **deploy-time invariants in infrastructure** ("this bucket is never public", policy-as-code checkers are exactly a value-layer rung for that domain). real, unbuilt, per section 10 |
| an objective notion of correctness exists for the domain | the correctness half of 8.1 | **domains where "wrong" is not defined** (prose quality, visual design, aesthetics, naming taste as opposed to naming consistency): by this doc's own rule (1.3) nothing there closes, so the mechanism enforces the consistency half only and every correctness claim is a *want* record. the prose instance is `docs-coherence-concept-registry.md`: referential integrity and lexical drift, nothing about whether the prose is right |
| a corpus large enough to have regularities | mdl admission from consensus (3.2) | **a new project, or a one-of-a-kind artifact** has no corpus, so verdicts cannot be derived; they are authored, or **imported**. a codebook is an artifact and is portable: a new project starts from another project's codebook and diverges by admission and retraction like any other change. the "distros compose" line from `docs/philosophy.md` is this |
| the artifact is a finite set of facts over a finite signature (1.4) | the primitive layer and everything on it | **non-tree shapes** (a git history as a dag, a dependency graph, a database schema with cycles, a running system's state and transition log) are *in* scope: the basis is complete for them (1.4), canonical forms cost isomorphism-class work instead of linear hashing, positional classes use typed neighborhoods, holes use hyperedge replacement. an earlier draft put these outside the mechanism; that was the tree default, not a limit. the git case is instructive: the history *is* the mechanism's own edit log, a commit is an edit to be explained as operations, and a merge is two edit sequences whose commutation is a decidable question. live state is explained exactly at the level of its transition log (each transition an edit) and only via the model-checking rung of `L` at the level of "every reachable state." what is out of scope is **not a finite structure at all**: a continuous signal, an unbounded stream (finite prefixes are in), and the want (8.4), which is not an artifact |

some domains placed on the table, to make the profiles concrete:

| domain | tree | informative alphabet | names | static binding | types | corpus | strength |
|---|---|---|---|---|---|---|---|
| rust, typescript (strict) | yes | yes | yes | yes | yes (via external checker, section 10) | usually | full, minus what the macro layer hides |
| python, javascript | yes | yes | yes | mostly | partial or none | usually | structure, naming, operations; types mostly records |
| dhall, cue, nickel, typed terraform | yes | moderate | keys | yes | yes | often small | full for its size; higher than python on the type row |
| json, yaml, toml config | yes | weak (needs a key-path canonicalizer) | keys | external | schema if one is declared | often small | structure and naming by key; correctness only with a schema |
| filesystem layout | yes | weak (dir / file-extension) | yes | n/a | none | yes | layout canonicalizer, naming, operations (mv and mkdir *are* the primitives), records |
| markdown docs | yes | moderate | terms | links | none | yes | the docs-coherence instance: structure, naming, referential integrity; correctness is a want |
| lisps | yes | uninformative without a head-symbol canonicalizer | yes | yes (macros excepted) | none or gradual | usually | structure once the canonicalizer is admitted; naming; the macro layer hides the rest |
| git history (dag) | graph | commit / merge / parent | commit ids, refs | yes | none | yes | in scope as the edit log itself; explaining a commit is explaining its edit as operations; canonical forms cost isomorphism-class work; unbuilt |
| live system state and transitions | graph + log | schema-dependent | schema-dependent | schema-dependent | schema if declared | the log | the transition log is explained exactly; "every reachable state" is the model-checking rung of `L`; unbuilt |

so the honest scope statement: the mechanism applies to any finite set of facts over a finite signature, at a strength set by which of the other properties the artifact has. **full strength** needs all of them, which is the shape crescent is being built to have and which some typed configuration languages already have for their small size. **partial strength** is everything that is a finite structure: the inconsistency half of 8.1 holds in full, the correctness half holds up to whatever layers the artifact's properties support. there is no structured domain for which the mechanism is wrong; there are domains for which most of it is empty, and neither programming languages nor trees are privileged among them.

**the widest form of the claim, and where it stops.** the premise "knowledge is structured information" was put to this section as the top of the axis. checked, it does real work in one direction and over-reaches in the other:

- the class the mechanism covers is precisely **anything with a finite discrete representation**: a finite set of facts over a finite signature (1.4). that is not a slogan; it is everything a computer can hold. every file, database, proof, ontology, knowledge graph, and model checkpoint is one. so every represented knowledge artifact is in scope, and the consistency half of 8.1 applies to it with no domain limit whatsoever. the correctness half applies wherever the domain has an objective notion of correctness (the row above), which is a property of the domain, not of its being knowledge.
- **the axis that matters is legibility, not discreteness and not externalization.** an earlier draft said tacit knowledge "is not an artifact until represented." that conflated two things and gets the llm case wrong: an llm's knowledge lives in a weight tensor, which is a discrete artifact (floats are bit patterns), so it is in scope structurally, and llms are plainly knowledgeable. a brain is a physical representation too. neither is "unrepresented"; both are **illegible**: the regularity that matters is not present as *structure* in the representation the mechanism reads. a tensor's meaning is what its leaf values compute, not the shape of the tensor, so the structural canonicalizers see one node with a billion opaque leaves and the "informative alphabet" row above is what fails, not finiteness. the same is true of raw sensor data and of a scan of a brain. so the honest statement: the mechanism reaches any knowledge for which *some* representation exists in which the relevant regularities are structural, and a discrete-but-illegible representation is in scope in principle and empty in practice until an exact canonicalizer to a legible form exists. interpretability research is precisely the search for that canonicalizer for neural weights (features, circuits); whether an exact one exists for a given network is open, which makes this unbuilt-with-an-open-question, not impossible. until it exists, weight-held knowledge can *propose* and cannot *certify*, which is the section 0 ban restated from the knowledge side, and it matches the intelligence primer's "facts-in-weights: fine as convenience, wrong as architecture" (`docs/design/intelligence-llms-primer.md`). tacit human skill is the same category, further from a canonicalizer.
- the correctness rung for illegible-but-discrete representations is a verifier over the theory the leaves live in (piecewise-linear network verification exists and is exponential; general nonlinear real arithmetic is not decidable). a profile, not a break.
- **infinite bodies of knowledge are not artifacts; finite generators of them are.** the set of all true arithmetic sentences is not representable; a grammar, an axiom set, or a rule system that generates an infinite structure is a finite artifact and is in scope as itself.
- **contested knowledge is multiple codebooks.** two agents with disagreeing bodies of knowledge are two codebooks, each consistent within itself under this mechanism, adjudicated between by the want, which is the "no single ground truth, cross-world disagreement is adjudicated by desires" position from the intelligence primer (`docs/design/intelligence-llms-primer.md`). consistency is intra-codebook; the mechanism never needed one ground truth.

so the reach is: every finite representation, at the strength its *legible* structure exposes; illegible representations are inside the edge and waiting on a canonicalizer; the only thing past the edge is the want, which is not a representation, and that edge is 8.4, which was there from the start.

---

## 2. resolution: validation and surfacing are one property at two times

the source conversation left this open, with a partial answer ("structural dedup is free once the encoder is a queryable index; semantic dedup needs the glossary"). that partial answer is right about the infrastructure and wrong about the framing. here is the closed version.

both threads are the same question asked against the same codebook, in opposite directions:

| | validation | surfacing |
|---|---|---|
| query | `explain(site) → entry \| none` | `provide(intent) → entry \| none` |
| direction | artifact → codebook | codebook → artifact |
| when | after something is written | before something is written |
| analogy | type checking | type-directed search (hoogle) |

these are the same relation. type checking asks "does this term inhabit this type"; hoogle asks "what term inhabits this type." both need the same environment, and if you maintain two environments they drift. so: **one codebook, two queries.** not one mechanism (the query algorithms differ), not two mechanisms (the data must be shared).

and this is why the "zero friction" requirement is satisfiable at all. friction is late rejection of freely generated attempts. `provide(intent)` *is* the early half: if the writer asks the codebook what exists before writing, the duplicate state can't be constructed, because the name/contract they were about to use already resolves. in the limit where every write goes through `provide` first (section 5, structure-editing style), `explain` has nothing left to reject. **surfacing is validation moved to generation time.** the design goal collapses the two into one point on the time axis; today's separation is a fact about tooling maturity, not about the problem.

what surfacing does *not* cover, and the source conversation was right to flag: intent mismatch. a well-formed, non-duplicate function that solves the wrong problem is invisible to both queries. section 8.

### 2.1 the surfacing queries

`provide(intent)` is not one lookup. it is every admitted explainer read in reverse, so the set of keys is open (1.3); the three that exist for the explainers this doc names, each deterministic:

1. **by concept path.** the writer names the thing first (`parse ∘ config`), the name is parsed under the naming grammar (section 4), and the resulting path is looked up in the concept trie. hit → "already exists, here." prefix hit (`parse ∘ config` exists, `parse ∘ config ∘ strict` does not) → "this is a variant; extend, don't duplicate." miss → proceed, and the name is now reserved.
2. **by contract.** the writer states the signature (`&Path → Result<Config>`) and the codebook returns everything whose contract unifies with it. this is hoogle. it works even where the vocabulary is thin, and it catches the case where two people used different words for the same shape (section 4.4 says what happens next). it needs type facts, which `normalize-facts` extracts (`type_refs` table) but does not yet expose to rules (`docs/design/inferred-opinionation.md` names this gap).
3. **by position.** the writer says where they are (parent kind, module, enclosing construct) and the codebook returns the patterns admitted for that context, ranked by corpus frequency. this is the top-down encoder's model (`normalize-mdl-ast::top_down`) read in reverse: not "is this child surprising here" but "what children are expected here." the ranking is for display; nothing is gated on it.

the ast compressibility study says parent-kind alone captures 57% of structural entropy. that is the empirical reason query 3 is worth having: position determines most of what the next construct should be, so telling the writer up front is cheap and removes most of the "you did it the unusual way" rejections before they happen.

### 2.2 day one on a messy codebase: find, fix, keep finding

the point of building this is to point it at a real, currently inconsistent codebase and start making it more consistent *now*. that has to be true on day one, with no codebook yet, and it has to stay true forever after, and the doc's "steady state" language (section 11) can read as if the payoff arrives only after some integration phase completes. it does not. the sequence on a messy corpus is:

1. **populate** (3.6). the automatic pass runs over the corpus: every style class gets its verdict from the inequality, every name token gets an induced word and contract, every declaration with an `L` rung gets its postcondition. no human input for any of that.
2. **find**. the gate (3.2) now runs. every site that does not match its class's verdict, every name outside the induced vocabulary, every declarable-but-undeclared fact, every comment sentence that is not a rendering, is unexplained, and each comes with its reason: "class `if-guard` is forced to `!== undefined`; this site is a truthiness check." that is the inconsistency report, on day one, and it is a list of certificates, not a ranking.
3. **fix**. for a style class the fix is mechanical and needs no one: the conform step rewrites the minority form to the verdict through the operation layer (section 5), which is what `inferred-opinionation.md` calls the autofix gap and names as the load-bearing missing piece. for a semantic class the proposal waits for ratification (3.6) and then conforms the same way. what cannot conform gets a record, and the record count is the meter.
4. **hold and repeat**. the "unreviewed" dial (1.1) and `normalize-ratchet` let a project take the fixes in slices: the count of unexplained sites can only go down. and every commit is a new corpus, so the transaction (1.1) re-runs on every change: new code is checked against the verdicts as it lands, and new regularities in it are candidates for admission. detection is continuous. "0% unexplained" in section 11 is the invariant that holds *between* commits once the fixing has been done; it is not a state in which the tool has nothing to do, because the next commit reopens it.

so "integrated" is not a phase that precedes the payoff; it is the name for having done steps 2 and 3, and it is redone at every commit. the earlier "existing corpus: 0%" row in section 11 describes the invariant, and this section is what producing it looks like.

what is true today versus in the design: normalize's shipped encoders (`normalize-mdl-*`) give step 2 as a *ranking* (discovery lane, section 0), which a person can act on now but which carries no certificate; the deterministic day-one path above needs the population pass and the gate built (section 10, first two obligations), after which step 2 is a list of reasons and step 3 is automatic for style classes.

---

## 3. validation side: a lattice of canonicalizers, membership gate, mdl admission

### 3.1 every encoder is a canonicalizer

the source conversation established that the encoder matters and different encoders have different blind spots, so several are needed. the general shape hiding under that is:

> an encoder is a deterministic function `canon_E : span → term` that preserves some stated equivalence. two spans are duplicates *under E* iff `canon_E(a) = canon_E(b)`.

the landed encoders fit this exactly:

- `bottom_up`: canonicalize by erasing leaf text and hashing shape. preserves "same structure up to renaming."
- skeleton mode (`similar-blocks --skeleton`): canonicalize by erasing bodies. preserves "same control-flow shape."
- `top_down`: canonicalize a node to `(parent_kind, kind)`. preserves "same construct in the same position."
- `normalize-mdl-fs`: canonicalize a directory to its child-layout multiset. preserves "same layout shape."

two are missing and matter most, both flagged in TODO.md as follow-ups and neither a stub:

- **naming canonicalizer**: canonicalize an identifier to its concept path under the vocabulary (section 4). preserves "same concept." this is the one that turns `load_config` / `read_config` / `parse_config` into either one path or three *explicitly distinct* words.
- **rewrite canonicalizer**: canonicalize an expression by an admitted set of semantics-preserving rewrite rules to a normal form. preserves "same meaning under the rule set." this is what sees `!all(required)` and `any(optional)` as one term. it is exactly the "normalization without confluence" mechanism from `inferred-opinionation.md`: no unique normal form is needed, just a terminating one, and where two normal forms survive, that is a decision to surface.

the set of canonicalizers is **open**, by the same admission process as everything else: a new one is admitted with a statement of what equivalence it preserves. it is not a curated list. the closed thing underneath is the tree-edit primitive set (section 5), which every canonicalizer is expressible over.

what this rules out: `minhash → jaccard > t`. minhash is not a canonicalizer (two spans have no canonical form to compare, only an estimated overlap). it stays in the discovery lane.

### 3.2 the gate is membership; bits are spent at admission only

per site, validation is: for each admitted canonicalizer E, is `canon_E(site)` an admitted pattern (or licensed by a decision)? yes for at least one → explained. no for all → unexplained → rejected, with the reason "no codebook entry explains this; either it instantiates a pattern that should be admitted, or it needs a decision record."

that rejection is a certificate: it names the canonicalizers tried and the fact that none matched. there is no score.

where do bit costs go? **admission.** a candidate pattern P (proposed by anything: a ranking from the mdl encoders, a human, an llm in the discovery lane) is admitted iff

```
L(corpus | codebook ∪ {P}) + L(P)  <  L(corpus | codebook)
```

under the codebook's declared encoding. this is exact arithmetic on a declared encoding, not a threshold. it applies to every explainer kind except decisions, not only to patterns (1.4 says why): a word, an operation, or a canonicalizer is admitted on the same inequality, with `P` read as that entry and the corpus description read as including the codebook itself. the inequality is **necessary** for every admission and **sufficient** only where the candidates are style-equivalent (3.6, operation 1): for a semantic class it computes the proposal and a person ratifies.

**where the encoding comes from, since "shorter" depends on it.** an objection this doc had not answered: description length depends on the description language, so "the inequality decides" relocates the judgement to whoever picks the encoding, and nothing proves one encoding right over another under which a different entry would compress. the answer has three parts, and one of them is a real residue:

- **the code is derived, not chosen.** the encoding `normalize-mdl-core` actually computes is the corpus's own adaptive code: a site costs `-log₂ p(symbol | context)` with `p` estimated from the corpus (laplace-smoothed). nobody picks a byte count or a token weight; the corpus's frequencies are the code. this is the standard two-part mdl setup, and it is what makes "consistency = compressibility" a statement about the corpus rather than about a ruler.
- **the model class is chosen by the same inequality, one level up.** what *is* chosen is the model class: what conditions on what (parent kind for the positional canonicalizer, per study finding 2), the smoothing, the alphabet. mdl's own rule for that choice is to pick the model class whose total length, model description included, is shortest. over a declared family of model classes that is computable; over the open family (1.3: canonicalizers are open) it is asymptotic, the same shape as 8.3, reached within the family and approached across it.
- **the residue is bounded, and the bound is used.** the family's starting members are a hand choice. its effect is bounded: lengths under any two reasonable codes differ by at most a constant (the invariance theorem), so an entry whose gain is large (a class at 714 against 40) is admitted under every code, and an entry whose gain is within the disagreement between the admitted model classes is **encoding-marginal**. the design does not force encoding-marginal entries; it leaves the class free. that is the safe direction, it is computable (evaluate the candidate under each admitted class and compare), and it turns "the encoding might be wrong" into "the entries the encoding could get wrong are exactly the ones not forced."

one consequence for 3.6's declared total order, which fixes forms in style classes: it must not sort by length under the corpus's code. an adaptive code makes frequent things short, so "shortest under the corpus's code" is the mode by another name, and the mode was rejected for not being universal. the order has to be a fixed *syntactic* one (token count under the grammar, then lexical, or any other fixed rule), arbitrary and declared as such, so that it is the same under every corpus. it is the mdl principle used as an inequality rather than as an anomaly detector. it also has the self-policing property the source conversation liked: n sites referencing one shared decision compress; n one-off excuses do not, so gaming the gate by spraying decision records makes the description longer and the inequality says no.

note on the landed core: `Model::expected_bits` is documented as an approximation (sums entropy only over observed symbols, ignores the laplace held-out mass). fine for the discovery ranking it currently serves; for the admission inequality the encoding has to be exact and declared, so that function is not the one to build the inequality on. that is a real gap, not a nit.

### 3.3 strictness composes with top-down because each level commits to only what it decides

settled in the source conversation, restated here because it is the reason "reject almost everything" and "no friction" are compatible:

a top-down design at level k is a set of commitments plus holes. `explain` at level k checks only the commitments. holes are decisions (section 1) and are explained by construction. so validation at every level is total, never "wait until the whole thing is done." the friction people associate with strict systems comes from validating a whole freely-generated artifact at the end; here nothing is ever whole-and-unvalidated. what a level is allowed to commit to is not the writer's call; it is the forcedness check in 3.4.

the "empty struct" move is the data-shape instance. the control-flow instance is the same: a function whose body is a sequence of named, unimplemented calls in a committed order is fully validated at that level (the names resolve or are reserved in the concept trie, the order is a commitment, the bodies are holes).

### 3.4 does it go all the way down? (whole program, strictly top-down)

the stronger claim, checked step by step against the pieces above rather than assumed: can an entire program be constructed top-down, from an empty top-level contract to a complete implementation, with no step that has to happen bottom-up?

walking it: declare `main` with a hole (`provide` reserves the name, nothing exists yet). fill the hole with a committed sequence of named calls, each declared-with-hole through `provide`; their argument and return types are declared as deferred types (empty struct, the user's move). fill any of those bodies; when a body needs a field on a deferred type, that is a move on an existing hole, not a new bottom-up fact. when a body needs a callee that does not exist, `declare-with-hole` creates it. when a body needs a capability that has to be threaded from `main` (a database handle, an allocator, an async runtime), that is `add_parameter` applied up the chain as a move, or, done properly, a deferred `Ctx` type threaded from the top at level 0 that the leaf adds a field to. no step in that walk needs a child to exist before its parent commits, because every place a parent would need information from below is a hole with a license.

so the construction order holds. three things had to be pinned down for that to be more than an assertion.

**what a level may commit to: only what is forced, and forcedness is checked, not judged.**

an earlier draft of this section said "commit only what is decidable at this level" and called that the writer's judgement. that bar is wrong: "decidable" still lets a writer pick one of several admissible options and call it a commitment, and a pick can be wrong in a way that is only discovered from below. the bar is **forced**: given the codebook and everything already committed above, the admissible set at this site has exactly one element. that is a check, and it is the same check at every kind of site; the table has one row per explainer and is open with them (1.3):

| site kind | admissible set is computed by | forced iff |
|---|---|---|
| structural form | the class verdict (1.1), including context-conditional verdicts | verdict is *forced* here |
| type / contract | unification against the committed use sites above (the parent already calls `parse(config_path)` and uses the result as `Config`) | the type variable has exactly one solution |
| name | word-contract matching against the declared contract (4.2) | exactly one word's contract matches, so the concept path has one rendering |
| step order | dataflow between committed steps | the partial order is total for these steps |
| representation, algorithm, api shape | the class verdict plus unification, same as the first two rows | same as the first two rows |

size one → commit, no record. size greater than one → not forced: the writer either defers (a hole), or commits *with a decision record* naming the pick, or tightens the codebook (a verdict admission, a whole-corpus transaction per 1.1). size zero → contradiction with something above, rejected. a non-forced commit without a record is rejected, so there is no such thing as an over-commitment that slips: the failure mode the earlier draft was apologising for cannot occur, because the writer's judgement is not on the gate. "reasonable" (the human word for the same thing) is absorbed into the codebook: if the admissible set is larger than what a person would call reasonable, that is a class needing a verdict, recorded once and reviewable, never a per-site taste call.

the classes that are almost never forced early (error types, capability/context shape, field sets, owned-vs-borrowed return) are then simply the classes where the check says "not forced" at level 0, and the writer defers. the codebook can carry that as a default verdict for new declarations (deferred error type, deferred `Ctx` threaded from the top) so the writer does not even have to be told.

where forcedness still bottoms out, said exactly:

- **the content of a decision record and the admission of a verdict are human.** the check tells the writer the set has three elements; it does not pick. for style classes even this goes away (3.6: no form is correct, one is fixed by the declared order, deterministically, with no corpus consulted). for semantic classes the pick is where the want enters, which is the spec-versus-want line in section 8, and it is recorded, never slipped.
- **"forced" is relative to the fact base.** a name that is forced under a fact base that sees signatures may be one-of-two under a fact base that sees effects, because a checkable property is a constraint, and adding a constraint can only split an admissible set while removing one can only merge it. so a deeper fact base can turn "not forced" into "forced" (fewer records) and a retracted property can turn "forced" into "not forced" (more records), and neither direction can manufacture a "forced" that was not there: the direction of error is *toward more records, never toward silent commits*, both when the fact base grows and when it shrinks. a leaf's choice of representation or algorithm is usually not forced by anything above it; section 8 splits that into the part that is style (closeable, mdl picks) and the part that is spec (closeable by putting the property in `L`, e.g. a resource bound) and the part that is want (the spec-versus-want line).
- **this closes the completeness question from 1.1 from the other side.** completeness of the codebook over the corpus no longer depends on the writer deferring correctly; it depends on whether "is this forced" is checkable, and per the table it is, uniformly, to the depth of the fact base.

**deferred types, plainly, instead of "type hole".**

an earlier draft used "type hole" for two different things and then apologised that rust cannot render one. dropping the term. what is meant is the user's own move, named plainly: a **deferred type** is a nominal type whose name is committed and whose structure is not, i.e. an empty struct. that is an ordinary language construct, it is inhabited, it unifies as a nominal placeholder in every signature that mentions it, and adding a field to it later is a move on a hole, not a revision of anything committed. "the error type is not forced yet" renders as `struct ParseError;` (not `enum ParseError {}`, which is uninhabited and therefore commits to "cannot fail"; the deferral pattern checks the placeholder is inhabited, which is deterministic). "owned vs borrowed return is not forced yet" renders as a deferred newtype whose inner representation is decided later. so the earlier "some languages cannot render it" caveat mostly dissolves: everything that is a *type* can be deferred with a nominal placeholder in any language with nominal types. what remains, and is real: **non-type signature properties** (lifetime relationships, `async`, `unsafe`, `const`) cannot be deferred with a placeholder, because they are calling-convention facts, not types. the forcedness check still applies to them (the admissible set is computed, a non-forced pick needs a record) but a deferral is not available, so the pick is a recorded decision from the start rather than a hole.

**verification is top-down too; leaf-first is one option, not the order.**

an earlier draft said behavioural certainty "accrues leaf-first, necessarily." that is false as a necessity; it is only true if the sole oracle is a test of the finished whole. a hole carries a contract (section 1). the level above is verified against its children's contracts, before the children exist: the parent's own contract must follow from the committed sequencing plus the contracts of the steps it calls. that is stepwise refinement (wirth, dijkstra; the refinement calculus; event-b's refinement proof obligations), and it is deterministic. when a leaf is filled, it is verified against *its own* contract, locally. nothing above it is re-verified, because its correctness was established relative to that contract already. so there is no bottom-up phase at all in the strong form: every level is verified when it is written, against the level above, and leaves are verified when they are written, against their own contract.

what discharges the obligation is a checker, and which checker depends on how deep the contract goes, which is the fact-base ladder from `inferred-opinionation.md` again:

- a contract that is a signature is discharged by unification against committed use sites (the forcedness table). exact, available now. thin, and made much less thin by deferred newtypes, which turn the parent's dataflow into something the typechecker can see.
- a contract beyond types (pre/post conditions over values) needs a decidable spec fragment and a checker for it (refinement types over a decidable theory, an smt-backed obligation, bounded model checking with the bound stated as part of the certificate). none of that is in the fact base today.
- a contract the available checker cannot discharge is **not approximated and not trusted**: it is a decision record ("contract asserted, not discharged"), counted, and the count is a meter the same way manual invalidations are (section 6). an earlier draft had the parent run under tests with holes stood in by contract-generated values; that is an approximation of the obligation (a passing run is existential, the obligation is universal), so by section 0 it is not a discharge and it is gone.

tests are outside this mechanism. the one exact thing a test produces is a counterexample, which is a certificate of *failure* for a contract, so a failing test can reject a fill the checker could not have judged, and a passing test certifies nothing the codebook can consume. that is the discovery lane (section 0): allowed to reject, never allowed to accept. it needs no further place in this design.

the limit, stated: verification is relative to contract strength. a contract that says only "returns a `Config`" establishes nothing about the parent beyond types; a contract that says "returns the config at `path`, or `NotFound`" establishes the parent's error handling, if a checker can discharge it. how strong a contract is, is the writer's, and a weak contract is a recorded non-forced commit like any other.

net: the whole-program top-down claim holds for construction and for verification. what a level commits to is what the forcedness check says is forced; what it defers is a hole with a contract; what it decides is recorded. the residual judgement is the content of records and verdicts, and the strength of contracts, all of them recorded, none of them on the gate.

---

### 3.5 comments are sites, and a doc comment is a rendering, not a source

the conversation this doc comes from started at "llm-written comments are garbage," and the doc had not said where comments live in the mechanism. they are named nodes, so they are sites. **presence** is a positional class like any other: (parent kind → `comment`) has a verdict. **content** is where the earlier drafts of this section went wrong twice (first "convert restatements to references," then "delete anything derivable from the code"), and the frame that holds is this: a doc comment on a declaration is the human-facing rendering of three things the design already keeps as structured facts, plus references, and nothing else.

| a comment may carry | its source of truth | how it is checked |
|---|---|---|
| **what the declaration is for** (its purpose) | the concept the name resolves to (the concept path and its word, section 4) plus, where it applies, the decision record for why this exists at all ("the batteries-included default") | the word's contract (4.2) must be entailed by the declared contract. a purpose the vocabulary cannot express is not a free comment; it is a concept the vocabulary lacks, so it is a word-admission event (4.5) whose definition text *is* this prose, and until admitted it is a record |
| **what the declaration does** (its contract, 1.2) | the declared contract, and only that. the type layer lives in the signature. the effect and value layers live in whatever structured form the language offers, and where it offers none, in the codebook's contract entry for the declaration (contract is an explainer kind, section 1), which is the declaration's home for them either way | the type layer is already rendered by the signature, so prose restating it is deleted. effect and value propositions are obligations on the body, discharged by the checker for that rung or held as "asserted, not discharged" (3.4), which is a counted record. **a comment is never the home of a contract.** a contract fact that has no structured declaration yet is declared, structured and undischarged, not written as prose: the structured form is what a future checker discharges without re-authoring, it is counted, and its rendering can be checked for drift against it. a structured claim the body contradicts is **rejected** |
| **references** | the target | must resolve (a reference to a field that does not exist is rejected); a reference to a fact derivable at this site is deleted like any other restatement |
| **how the body does it** | none | this is the body, narrated. zero information given the code, so the admission inequality (3.2) refuses it: **delete**, never convert. restating *another* symbol's implementation here is the same thing one hop away |

two consequences, stated because they are easy to get backwards:

- **"derivable from the body" is the deletion test only for the *how*.** every contract is derivable from the body in that sense; the point of a contract is that the body is checked against it and the reader reads it instead of the body. the deletion test for the *what* is **declarable**, not merely "already in the declaration": if the language can render the fact in the declaration (a default parameter, a narrower return type, an effect annotation), then it must be declared there and the prose is refused, and a contract fact sitting in the body instead (`opts.idParam ?? "id"` on a body line) is not a licence to keep the comment; it is an over-commitment in the wrong place, and the move is to lift it into the declaration. only what the language *cannot* declare is carried by the comment, in structured form, as an obligation on the body. an earlier draft used "derivable from the declaration," which let a fact hide in the body and survive as prose; that was the loophole this closes.
- **prose is rendered from structure, never parsed into it.** turning free prose into a checkable contract or a concept path would need a natural-language parser, which is a heuristic and is banned (section 0). so the direction is fixed: the vocabulary entry, the record, and the structured contract are authored; the comment is rendered from them (or checked for consistency with them, which is a comparison of two renderings, not a parse).
- **which leaves exactly one thing a person writes into a comment: the reason field of a decision record** (section 6 keeps reason as prose on purpose). every other sentence a comment can legitimately contain is a rendering of something structured. an earlier draft allowed a comment to "carry" an effect- or value-layer contract as prose where the language could not declare it; that was the mechanism declining to do its job. the language not having syntax for a contract is why the codebook has a contract entry per declaration; it is not a reason to write the contract as a claim nothing checks.

so the "llm comments" problem is not a separate problem. a comment is explained iff every sentence in it is the rendering of a vocabulary entry, a decision record, a structured contract, or a resolving reference, and its only authored content is record reasons; everything else is the body narrated and is refused by the inequality. the note-burden meter and "how much prose did a person write" are the same number. section 11 walks a real specimen: most of it is *how* and goes; what remains is re-homed as five structured contracts, three vocabulary entries, and two records, then rendered; one contract claim in it is false and fails the moment it is structured.

### 3.6 the codebook populates itself; a person writes the residual

an earlier version of this doc left the loop between discovery and admission implicit: 3.2 said a candidate "proposed by anything" is admitted iff it compresses, and 4.5 described word admission as a process a person drives. that reads as if the codebook is mostly hand-authored with mechanical checking on top. it is the other way round, and it has to be, or the codebook never gets written for a real corpus. the population pass is automatic, deterministic, and made of three exact operations that already exist in the design; a person writes only what those three cannot.

**the three operations.**

1. **per decision class: classify, then admit or propose.** an earlier draft of this item said "for every class, the inequality picks, no human," and then listed semantic classes as needing a person. both cannot be true, and the first was the overclaim. the correct statement is two rules gated by a check that runs first:
   - **classify the class.** a class is *style* iff every pair of its observed alternatives canonicalizes to the same term under the admitted rewrite rules and carries the same contract, so that the choice among them has no correct answer. if `L` cannot show that for every pair, the class is *semantic*. this check is exact relative to `L` and errs toward semantic.
   - **style class: one form is fixed, none is correct, and the fixing is a declared convention.** two earlier drafts got this wrong in opposite directions. the first said "admit the mode": the corpus's majority form, which is not more correct than its minority and on a messy corpus is the mess. the second said "the shortest representative under the encoding is the *correct* verdict," which is a category error against this very definition: a style class is one where the choice has no correct answer, mdl is indifferent among its forms (each costs zero bits once forced, whichever it is; the rendering's byte length is not the description length, section 12), and "shortest" was an extra criterion nothing had argued for. the honest statement: for a style class the design's only job is to force *one* form, and which one is a **convention**: a decision record at the level of the encoding (section 6), paid once, with the reason "some form had to be fixed and all are equal." that record is a **declared total order** on canonical terms; it may order by length and then lexically, or by anything else, and the doc says out loud that the choice is arbitrary. the argument for a fixed universal order over the corpus's mode is not correctness (neither is correct) but **universality**: the byte-for-byte target (section 13) needs the same pick under every codebook, and the mode differs per corpus. the inequality (3.2) still decides whether the class is worth forcing at all (does forcing it shorten corpus plus codebook, given the conform cost); it does not choose the form. context-conditional splits (the decision tree of `inferred-opinionation.md`) remain, as splits of the class, each leaf then fixed the same way.
   - **a warning the example exposed: style is per site when the equivalence rule has side conditions.** an earlier draft used `??` versus `||` as a style pair. it is not one: `a || b` falls through on any falsy `a` (`0`, `""`, `false`), `a ?? b` only on `null`/`undefined`, so they are equivalent only under a type side condition on `a`, and in fractal's own `opts.idParam ?? "id"` the `||` form would differ on `""`. under this classification the pair fails "same contract" as a class and passes only at sites where the condition holds, so the class *splits*: the sites where the side condition is discharged are a style sub-class, the rest are semantic. the same is true of most syntactic alternatives that look like style (`for … of` versus `.forEach`: `break` and `await`; arrow-`const` versus `function`: hoisting and `this`). pure style classes with no side conditions are rarer than they look: layout, trailing commas and semicolons, arm order in a distinct-literal `switch`, `x === undefined` versus `typeof x === "undefined"` on a declared binding. and since shortness can hide a side condition, the selector must never run before the equivalence is established.
   - **semantic class: compute the candidates and their gains and call it a proposal.** the observed forms and what forcing each would save are computed exactly, and the inequality is still *necessary* for admission, but it is not *sufficient*: a person ratifies, because no computation over a corpus can tell a convention from a widespread mistake (the slop trap, below), and no corpus, reference or otherwise, is evidence of correctness here. an unratified semantic class stays *free*.
   
   this is the same computation the mdl encoders already do to produce their rankings, run to completion instead of stopped at "top n," with the classification deciding whether the result is a verdict or a proposal.
2. **per name token: induce the word, its slot, and its contract.** the word is the token; its part of speech is the slot it occupies in the naming grammar (first token of a function name, first token of a predicate, head of a type name); its **contract is the meet of the signature facts over every symbol named with it**: if every `is*` returns `bool`, the contract says `returns bool`; if every `parse*` returns `Result<_, _>` and takes a serialized form, the contract says that. the meet is exact (the strongest property in the fact language that every current use satisfies). it can overfit on few uses, and that is handled the way everything is: a later use that violates the meet is a record, and the relaxation is a retraction transaction (1.1), visible, never silent. `distinct-from` is induced too: two words with equal induced contracts are indistinguishable (4.4), and whether to merge them is itself an inequality (does one word shorten corpus plus codebook, given that merging is a rename transaction), so even synonym collapse is decided, not judged. which spelling survives is a style class and is picked as style classes are: by a contract-to-name rendering rule where one is admitted (the rust api guidelines' `is_` for `returns bool`, `try_` for `returns Result`, are such rules; they are conventions, not derivations, since `has_` would have served, and what is justified about them is only that they are functions of the contract and so render the same everywhere), and otherwise by the declared total order. not by the mode.
3. **per declaration where an `L` rung exists: declare the strongest postcondition.** 3.4 already requires the declared contract to be entailed by the body's strongest postcondition in `L`; the population pass declares it outright. where no rung exists, there are no value-layer contracts to author and none get authored.

everything the comment layer renders (3.5) follows from these: purposes from the induced words, contracts from the declared ones, references from resolved facts.

**what a person writes, and why it cannot be induced.**

- **the ratification of a semantic class** (operation 1, third rule). the modal semantic pattern can be the modal bug (`inferred-opinionation.md`'s slop trap), and no computation over the corpus can tell a convention from a widespread mistake, because the corpus is the only evidence. a person ratifies. as `L` grows, the classification moves classes from semantic to style and they leave this list.
- **the reason on a decision record.** by definition the site was not forced by anything the codebook has, so nothing in the codebook can say why. this is the 8.4 residual and it is the only authored prose (3.5).
- **the correctness code of a new operation** (section 5). its *shape* can be detected (a primitive sequence that recurs across the edit log compresses the log, so it is a candidate), but its guarantee (free-variable capture handled, references kept intact) is a program and a proof obligation, not a pattern.
- **a new canonicalizer** (3.1), for the same reason.

**is 99% automatic realistic.** by count, yes, on any corpus with regularities: a mature codebook holds thousands of class verdicts, hundreds of words with induced contracts, and one declared contract per declaration, against dozens of ratified semantic verdicts, a few dozen operations, a handful of canonicalizers, and one reason per record. by effort, the human part is where the taste is, and its size is exactly the note-burden meter. the honest bound: the human share is not fixed at 1%; it is `|semantic classes needing ratification| + |records| + |operations| + |canonicalizers|`, and the first term shrinks as `L` grows and the second shrinks as the codebook tightens, so the share trends down and is never zero.

**why this stays inside the ban.** each of the three operations is an exact computation with a certificate: an inequality on a declared encoding, a meet over facts, a postcondition in a decidable fragment. nothing proposes-and-is-trusted; the discovery lane (an llm, a ranking) can still suggest candidates, but the population pass does not need it and accepts nothing on its say-so.

### 3.7 same logic, different shape

the code-level form of the paraphrase question: how does anything here tell that two bodies compute the same thing when they look nothing alike? the answer has three levels, each with an exact reach, and the primary one does not look at bodies at all. a running example, three bodies for "does `xs` contain a zero":

```
A:  for x in xs { if x == 0 { return true } }  false
B:  xs.iter().any(|x| *x == 0)
C:  !xs.iter().all(|x| *x != 0)
```

| level | what it compares | reach on the example | reach in general |
|---|---|---|---|
| structural canonicalizers (3.1: shape hash, skeleton) | tree shape up to leaf text | A, B, C are three different shapes. **miss** | same shape up to renaming and literals. linear, exact, small |
| rewrite canonicalizer (3.1, `egg`-style) | the term after admitted rewrite rules | B ↔ C needs two admitted rules, `!all(p) = any(!p)` and `!(x ≠ 0) = (x = 0)`. A ↔ B needs a loop-idiom rule, `for … if p(x) { return true } … false = any(p)`, the kind of rule clippy's `manual_find` encodes. with those three admitted, all reach `any(xs, λx. x = 0)`; without the idiom rule, A stays separate | **exactly the equational theory the admitted rules generate**, under the saturation budget (section 10). the same shape as `L`: bounded by what has been admitted, grows by admission (8.3), never guesses past its rules |
| **contract equivalence** (1.2, 2.1, 8.2) | the declared contracts, in `L` | if each declares `post: result ⇔ ∃x ∈ xs. x = 0`, the three are `L`-equivalent **at declaration**, and the second and third are refused before a body exists. shape never enters | `L`. this is the design's primary answer, and it is why the question is asked where it is decidable: at the declaration, over `L`-formulas, instead of at the body, where it is rice's theorem. it needs contracts to exist, which 3.6 provides where a rung does |
| translation validation (a value-layer rung: smt over loop-free or bounded bodies; alive2 is the working proof this is practical at small scale) | the input/output relation of two bodies | B ≡ C discharges via the iterator combinators' contracts (`any` and `all` as quantifiers) in a decidable theory. A ≡ B needs a loop invariant, which a simple tool finds for this loop and nothing finds in general | exact for loop-free bodies over decidable theories and for loops with declared or structurally derived invariants (3.4). undecidable past that |
| beyond all four | | | **undecidable** (rice), and permanently. a pair no admitted relation can connect is, to the codebook, two concepts: both explained, both with their own declared contracts, no false merge. the failure direction is safe; the cost is a missed deduplication, and it surfaces the moment someone declares a contract that entails the other's |

a second example, because it behaves differently: a `switch` and an if-else chain over one variable and the same discrete literals, same results.

```
S:  switch (k) { case 1: return "a"; case 2: return "b"; default: return "z"; }
I:  if (k === 1) return "a"; else if (k === 2) return "b"; else return "z";
```

| level | on this example |
|---|---|
| structural | `switch_statement` versus a chain of `if_statement`. **miss** |
| rewrite | one admitted rule, `switch(e){case c₁: s₁ … default: s_d}` ↔ `if e = c₁ {s₁} else if … else {s_d}` (variable arity, so a rule over arm lists), plus arm commutativity for distinct literals so both reach one canonical form: a sorted decision table, `table(k; 1 → "a", 2 → "b", _ → "z")`. unlike the loop-idiom rule above, this rule is **the language's own semantics**, not an asserted equivalence: `switch` is defined as a nested conditional. so it is a *style-class* rule (3.6) and admits with no ratification. its safety comes from two things, stated separately because an earlier draft ran them together. **the pattern itself**: a rewrite rule is a match, and the chain side of this one matches only a chain whose every condition is syntactically `e = literal` with the *same* `e` in every arm. `if (x === 1 \|\| y === 2)` is an `\|\|` node and does not match; a range, a compound boolean, a second scrutinee, a call in the condition, none of them match. so "a chain that superficially looks like the rule's shape but encodes what no `switch` can" cannot exist: anything a `switch` cannot represent is, by that fact, outside the pattern, and the rule does not fire. **then the side conditions**, all syntactically decidable (they have to be, or the rule could not be admitted, 8.3): the scrutinee is a local binding (a `switch` evaluates it once and the chain evaluates it per arm, so repeated reads must be idempotent, which rules out a getter, a volatile, a field another thread may write); the comparison is the language's built-in strict equality with no user dispatch (javascript `switch` is `===`, so a chain written with `==` is a different program; python's `match` compares `None`/`True`/`False` by identity, so the rule is admitted per language with that language's equality); the literals are pairwise distinct (otherwise a later arm is dead in the chain and a duplicate case in the `switch`, and the languages disagree on what that means); and, in the `switch` → chain direction only, every arm ends in `break`/`return`/`throw`, because a `switch` arm can fall through and a chain arm cannot. "state mutated by an earlier arm" needs no condition: in an else-if chain at most one body runs, and it runs only after every condition that could see the mutation has already been evaluated, and the conditions themselves are pure reads under the first side condition. when any side condition fails the rule does not fire and the two forms stay two forms, which is the safe direction |
| contract | applies only if S and I are separate declarations; then `post: result = table(k; …)` makes them `L`-equivalent at declaration as before. but this pair usually lives *inside* one body, and then it is not a duplication question at all: it is a **decision class** ("conditional over discrete literals") with two observed forms, and the mechanism's lens is the class verdict (1.1), not contract equivalence. with the rewrite rule admitted the two forms canonicalize to the same term, so the sites where the side conditions hold are style, one rendering of the sorted decision table is fixed by the declared order (`switch`, or `match` in rust, if that is what the order picks), and conform (2.2) rewrites the other form at those sites. this is the "control flow is the #1 decision class" case from `inferred-opinionation.md`, and it is exactly what that doc wanted the mechanism for |
| translation validation | loop-free decision trees over literal equality; equivalence is decidable in equality logic and discharges with no rule at all, given a value rung. it also serves as the **oracle for the side conditions**: with an impure scrutinee it models the double evaluation and correctly reports *not equivalent* |

how it differs from the first example, stated: the rewrite rule is auto-admitted (language semantics, style-class) instead of ratified (an idiom, semantic-class); the primary lens is a class verdict (inconsistency, conform to the fixed form) instead of contract equivalence (duplication, refuse at declaration); the value rung is trivially sufficient (no loops) and doubles as the side-condition check. it is the *easier* case on every level, and the only thing that makes it non-trivial is the side conditions, all of which are syntactic.

a general point this example makes about every rewrite rule in the design: **a rule fails safe by construction on shape, and can only fail unsafe through a side condition.** the pattern excludes everything it does not literally match, so the risk is never "the rule fired on something outside its shape"; the risk is a side condition that is semantic (purity, single evaluation, equality semantics) and was written as if it were syntactic. that is why a side condition must be decidable from the tree or the fact base to admit the rule at all (8.3's "every version of `L` is decidable, jointly"), and why a rule whose soundness depends on a property the fact base cannot see is not admitted as style: it is proposed, and a person ratifies, or the value rung discharges the equivalence per instance instead.

**how much of real inconsistency this is.** checked against what has been measured, because this section's length could suggest that shape-different duplication is a large share of the problem. it is not, and the machinery's real work is elsewhere:

- **cross-declaration "same logic, different shape"** (clone-detection's type-4) is the rare tail. fractal has zero manual `for … if … return true` loops against 77 `.some(` calls, so the loop-idiom rule in the first example would never fire there; the one near-duplicate pair in dx.ts (section 11) was caught by *contract*, not rewrite; normalize's own clone counts (`duplicate-detection.md`) are all shape-based, and there is no measurement of shape-different clones because nothing catches them. the study's slop signal was identifiers and comments, not this. the first example above is a correct trace of a case that is real and uncommon.
- **within-class form choice** is where the rewrite rules earn their place, and it is large: in fractal, `switch` 52 against chain-shaped `else if (x === …)` arms 97; `??` defaults 714 against `|| "…"` 40; `for … of` 526 against `.forEach` 40. every class checked has a real minority form, in a well-kept corpus. this is the study's 45% `structural_choice` term and `inferred-opinionation.md`'s "control flow is the #1 decision class." the rewrite rule's job there is not to find duplicates; it is **classification** (3.6): proving two forms equivalent (with side conditions: `||` and `??` differ on falsy non-nullish values, so that rule has one) is what makes the class *style*, which is what lets the verdict admit and conform with no human. without the rule the class is semantic and waits for ratification.

so the second example, not the first, is the representative one, and the honest weighting is: rewrite rules are load-bearing for classifying form-choice classes (a large, measured share of inconsistency, fixable day one), and marginal for shape-different deduplication (a small, unmeasured share, mostly handled by contracts at declaration anyway). the explainers have different blind spots and none is privileged (3.1); this one's blind spot is that it sees almost no type-4 clones, and that costs little because almost none exist.

three things this settles:

- **there is no "more general" mechanism hiding here.** every level is "equivalent under a declared, decidable relation," and the relations grow by admission the way everything does. the source conversation's "run several encoders" is this table.
- **the order matters more than the reach.** `provide` by contract (2.1) runs before a body is written, so under the tooling the duplicate never exists and no body-level comparison is needed. the body-level rows exist for code that arrived without the tooling (a legacy corpus, an untooled writer), and there they are exactly as good as the admitted rules and the available rung, no better.
- **the loop-idiom rules are where the corpus's own regularities enter.** a rewrite rule like `manual_find → any` is a pattern the mdl encoders can find (a recurring shape that a shorter shape explains), so idiom rules are candidates from the corpus, admitted by the inequality like any pattern (3.6), and they are semantic-class candidates (a person ratifies) because an idiom rule asserts an equivalence, and a wrong one would merge two things that differ.

## 4. the naming layer: grammar, vocabulary with contracts, concept trie

this is the deterministic answer to semantic duplication. the source conversation got as far as "grammar and closed vocabulary, composable primitives, human decides what is new." this section fills in the mechanism, and section 4.4 is the part that makes it deterministic rather than curated.

### 4.1 grammar

an identifier is split by a declared split rule (snake and kebab are unambiguous; camel and pascal are not once initialisms appear, `parseHTTPRequest`, so the rule is a per-project admission like the rest of the grammar) into tokens, and the token sequence is parsed under a grammar per symbol kind. the shape is well-attested prior art (caprile and tonella; rust api guidelines; go's interface-satisfaction naming):

```
function   := verb object? qualifier*
predicate  := (is | has | can | should) (adjective | noun)
type       := adjective* noun
conversion := (as | to | into) noun          ; rust: cost semantics
fallible   := try verb object?               ; rust: must return Result/Option
mutable    := verb object? "mut"             ; rust: must return &mut
```

the grammar is a real grammar: a name either parses or it does not. `config_parse` does not parse as a function name. `parser` parses only if the vocabulary declares `parser` as an admitted derivation of `parse`.

the grammar is per-language and per-project, lives in config, and is itself an open set of productions with admission. what is fixed is that *some* grammar is declared and names are checked against it.

### 4.2 vocabulary entries carry contracts, not just spellings

a word entry is not a string in a list. it is:

```
word:          parse
pos:           verb
contract:      takes a serialized form, returns Result<structured, ParseError>
               (expressed as constraints on the signature the fact base can see)
distinct-from: decode   (decode: bytes → value, no grammar involved)
               load     (load: source location → value, does io)
derivations:   parser (noun), parsed (adjective)
```

the contract is the load-bearing field. rust's api guidelines already do this informally: `into_` must take `self` by value, `is_` must return `bool`, `try_` must return `Result`/`Option`, `iter` must return an iterator, `_mut` must return `&mut`. each is a checkable property of the signature. this design makes that the rule for every word: **a word is admitted with the constraints that anything named with it must satisfy**, to whatever depth the fact base can check (today: signatures, visibility, type refs; later: effects, purity).

two things fall out:

- **names are validated against implementations.** `fn parse_config(path: &Path) -> Config` violates the `parse` contract (no `Result`, and the argument is a location, which is `load`'s domain). rejected at `explain` time with the contract as the reason. under structure editing (section 5) it is rejected at declaration time, before a body exists.
- **synonyms become a structural fact instead of a judgement.** see 4.4.

### 4.3 the concept trie and composition

the vocabulary holds primitives. names are compositions. the codebook stores compositions that actually exist as a trie of concept paths:

```
parse
  └ config            → crates/x/src/config.rs::parse_config
      └ strict        → (none)
  └ url               → crates/y/src/url.rs::parse_url
      └ with(query)   → crates/y/src/url.rs::parse_url_with_query
```

`provide` by concept path is a trie lookup. the combinatorial-explosion objection from the source conversation is answered by this: the vocabulary is small and flat, the trie holds only what exists, and a new composition is a new leaf, never a pre-enumerated one. a qualifier like `with(query)` must itself resolve to something checkable (a parameter, a flag type, a variant), or it is not a qualifier, it is a new word and goes through admission.

### 4.4 indistinguishability replaces similarity

the question the source conversation left at "the user decides": is a new word genuinely new or a synonym for an existing one? the deciding stays human. what changes is what the tool says before the human decides.

the tool never says "parse and decode look similar." it says one of two exact things:

- **distinguishable**: the contracts differ (different signature constraints, different `distinct-from` declarations, different derivation sets). the tool can tell them apart and says how.
- **indistinguishable**: the contracts are identical under the fact base. the tool says: "under the declared model, `parse` and `decode` cannot be told apart. either admit a distinguishing constraint, or merge."

that is an exact statement about the model, not a guess about the words. within `L` (1.2) no human is needed at all: two contracts that are `L`-equivalent are one concept and the second declaration is refused; two that are `L`-inequivalent are two concepts and both are admitted, the distinguishing constraint being the difference itself. the human enters only when the writer claims two words are distinct by a property `L` cannot express; then the choice is a recorded distinction ("distinct by X, X not checkable") or a merge, and both improve the codebook. this is the decision-tree "residual leaf impurity → surface" logic from `inferred-opinionation.md`, applied to words instead of syntax. that human step is not a limit of this mechanism; it is the `L` boundary from section 8, showing up at the vocabulary.

query-by-contract (section 2.1, key 2) is the same machinery from the other side: it finds existing symbols whose contract unifies with what the writer is about to declare, regardless of what they were named.

### 4.5 admission of a word

on an existing corpus, words are induced, not authored: 3.6 derives the word, its slot, its contract (the meet of its uses' signature facts), and its `distinct-from` set, and admits or merges by the inequality. the process below is what happens at the margin, when a writer declares a name whose tokens the vocabulary does not have:

1. the writer declares a name; the grammar parses it; every token resolves to a word or fails.
2. an unresolved token is a candidate word. the tool reports every existing word whose contract is indistinguishable from the candidate's declared contract (4.4). empty report → admit. non-empty → the writer either declares `distinct-from` with a distinguishing constraint the fact base can check, or uses the existing word.
3. admission is a commit to the vocabulary file, reviewable like code. `CONTEXT.md` in this repo is already a hand-rolled version of this (term, `_Avoid:_`, definition) with no contracts and no linter; `docs/design/docs-coherence-concept-registry.md` is the prose-side design with the same `distinct-from` shape. they are the seed.

bootstrap from an existing corpus is where this is slow, and section 8 says so.

---

## 5. the edit layer: complete primitives, open correct-by-construction operations, accounted raw writes

settled in the source conversation and restated with the repo mapping:

- **primitive layer, closed.** assert a fact, retract a fact. closed because provably complete for transforming any finite fact set into any other and minimal as an idempotent pair (1.4 has the derivation; on trees the derived operations are the familiar insert / delete / relabel), which is the only legitimate reason for a closed set. carries no correctness guarantee beyond well-formedness of the structure.
- **operation layer, open.** named operations (rename, extract-function, add-parameter, add-import, declare-with-hole, fill-hole, ...), each a fixed composition of primitives that guarantees a well-formed *semantic* result (extract-function handles free-variable capture by construction). open by admission: a new operation is admitted with its composition and the property it guarantees. `normalize-refactor` already has exactly this layering (actions → recipes → executor, with rename, extract_function, inline_*, introduce_variable, move_item, add_parameter as recipes) and `.refactor.scm` per-language captures underneath. that crate is the operation layer's home; it is not a separate concept.
- **raw text writes are accounted deviations, and the door can be closed.** a write that goes through neither layer (an agent's `Edit` tool, a human in vim) is an edit the codebook cannot explain by an operation. while it is allowed it is a decision record with reason "no operation expresses this" and it is counted, and the count is the meter for where the operation vocabulary is incomplete. but nothing requires allowing it: the primitive layer is complete, so every edit is reachable without raw text, and a deployment can refuse raw writes outright. the escape hatch exists because today's writers (llms, editors) emit text, which is a tooling-maturity fact, not a designed residual. its target count is zero. the deterministic route there is a **lift**: parse the text, diff it against the tree, express the diff as primitives (always possible, the basis is complete), then match the primitive sequence against the admitted operations' compositions. a match *is* that operation and carries its guarantee; only the unmatched residue is a raw write and gets its record. so raw text is never rejected outright and never trusted as-is; it is lifted, and the count measures what the operation vocabulary could not lift.

why this is the frictionless form of strictness: an operation is checked at application with full context and rejects with a local reason ("this name does not parse", "this hole's contract is `Result<_>`, you gave `_`"). rejections are small, early, and about one thing. that is the "dense oracle" the decision-stream essay argues for, and hazel / snap! are the existence proof that full expressiveness is reachable this way without dropping to raw text (the source conversation settled that as "obviously everything").

**moves compose because functions compose.** a move is `codebase → codebase`. the log of applied moves is the decision stream of *edits*, and it is what makes the source conversation's "never regenerate, always delta" concrete: regeneration is a move whose delta is the whole file, and it is exactly as expensive and exactly as accountable as that description implies.

### 5.1 how an llm agent fits, given the ban

the agent is not in the mechanism. it is a proposer of moves. it calls `provide` (section 2.1) with a name and contract, gets back "exists / variant of / free", declares with holes, fills holes with operations. every step is checked by the codebook, deterministically. the agent can be arbitrarily wrong and the worst outcome is a rejected move with a certificate attached. the agent's freedom to emit raw text is preserved and counted (section 5). nothing the agent says is ever accepted on its say-so. that is the whole of how "llm-driven workflow" and "llm banned from the mechanism" coexist.

---

## 6. decision records

the user's minimal schema stands: **reference + reason + invalidation condition.** two constraints on the form of two of the fields, both needed for the zero-heuristic property to hold across time:

- **reference is a selector, not a location.** the unanswered question from the source conversation (does one decision license a class of sites or one site?) is answered: a reference is a query over the codebook / index (a concept path, a canonical form under some E, a tree-sitter query, a symbol path), and a single site is the degenerate case. this is what lets n sites share one decision and compress (3.2), and it is what makes references survive line shifts (the allow-file design in `duplicate-detection.md` already learned this the hard way: `file:symbol:range`, never bare line numbers).
- **invalidation must be executable, or declared manual.** a prose invalidation condition rots into a lying comment; the decision-stream essay's "conventions must self-check" applies to their exceptions too. so the condition is a query the tool re-runs (`until symbol X is removed`, `while dependency Y < 2.0`, `until vocabulary has a verb for Z`, `when this hole is filled`), or it is explicitly `manual`, in which case the decision is listed in every report as unverifiable and the count of manual decisions is itself a meter. `manual` is not a loophole for laziness: the only conditions that cannot be written as a query are the ones that depend on the want ("until the requirement changes"), so `manual` is precisely the tag for decisions that sit on the spec-versus-want line in section 8, and nothing else should carry it.

reason stays prose. it is for the human reading the record, not for the tool.

---

## 7. where this refines or overturns the source conversation's conclusions

stated plainly, since the ask was the best answer and not validation.

1. **"consistency = compressibility" is right as an identity and was being used wrong as a detector.** residual bit scoring is a ranking for discovery. the gate is membership in an explicit codebook. bits enter the mechanism once, at admission, as an exact inequality (3.2). the landed crates are discovery tools until wrapped this way; `expected_bits` is not exact enough to build the inequality on.
2. **"structural dedup is free once the encoder is a queryable index" is true and is not surfacing.** bottom-up hash lookup needs the written implementation, so it is `explain`, not `provide`. surfacing needs the concept trie and contract search (2.1). the source conversation's partial answer conflated the two.
3. **"run several encoders" generalizes to "an open lattice of canonicalizers, each admitted with the equivalence it preserves."** the two that matter most (naming, rewrite-to-normal-form) do not exist yet. minhash is not a canonicalizer and stays out of the gate.
4. **"name before writing" becomes "name and contract before writing."** a name alone under-determines; the contract is what makes synonym detection exact (4.4) and what makes hoogle-style surfacing possible without a mature vocabulary.
5. **"closed vocabulary" is not legitimately closed by the conversation's own rule** (closed only when provably complete). it is open with admission, and drift is prevented not by closure but by indistinguishability reporting plus mandatory `distinct-from`. this is consistent with the user's own refinement, just applied to the vocabulary too.
6. **the closed-vs-open axis: two framings exist in the record and they reconcile.** the spawn synthesis says "consumer is program vs human" was rejected in favour of "closed iff the underlying domain is a closed algebraic structure." the transcript at the relevant point has the user landing on "consumer must exhaustively cover cases vs consumer has open-ended evolving intent." reconciliation, offered as mine and not settled: the algebraic condition is the *supply* side (when a set *can* be closed soundly), exhaustiveness is the *demand* side (when a consumer *needs* it closed). they coincide for visitors over a sum type. when demand is exhaustiveness but the domain is not closed, the answer is the operation layer's shape: open set, each element self-contained, consumers never enumerate it. no consumer of the codebook enumerates patterns, words, or operations; they query by key. so the codebook is open everywhere except the tree-edit primitives.
7. **decision-record schema: reference is a selector, invalidation is executable-or-manual.** additions to form, not to the field list.
8. **holes are decisions.** not in the source conversation; needed so that in-progress top-down states satisfy "nothing anonymous" under the same rule as finished ones.

---

## 8. what is impossible by construction, what is merely unbuilt, and where the want enters

the stated goal is to eliminate all inconsistency and all incorrectness, preferably by making them unconstructible. an earlier version of this section listed "limits" without sorting them, which let unbuilt things read as impossible and let one silent leak stand that is not silent. this version goes through every residual the doc has and puts each in exactly one of three bins:

- **closeable**: impossible by construction in principle; only unbuilt, or only not yet admitted into `L` (8.3).
- **cost**: not a correctness gap at all; something is slower or heavier, nothing is wrong.
- **want**: the point where the want enters the artifact. already settled as the floor before this doc (8.4); listed so the table is complete, not as a finding.

### 8.1 the split that organizes everything

*inconsistency* is a relation between the artifact and the codebook. both are artifacts. *incorrectness* is a relation between the artifact and a specification, and a specification is a stand-in for a want that is not an artifact. so:

- **inconsistency is fully eliminable by construction**, in the sense of section 1: every site explained, by conforming or by a licensed record, with nothing anonymous; not in the sense of every site auto-corrected. every class has a verdict (1.1); every verdict can be *forced*; forced verdicts are enforced by the operation layer so a non-conforming form cannot be constructed (section 5, with raw writes refused). for style classes the pick needs no human and no corpus: no form is correct, one is fixed by the declared order (3.6), and there is no "wrong" style, only a fixed one. names are forced renderings of concept paths (4.3). layout is a canonicalizer like any other. there is no fundamental limit anywhere in this column.
- **incorrectness relative to a stated spec in `L` (1.2) is fully eliminable by construction.** that is soundness: every declaration carries an `L`-contract, every fill is checked against it, every parent is verified against its children's contracts (3.4), duplication is refused at declaration by `L`-entailment (8.2). `L` is a process, not an object, and 8.3 states the rule the process has to obey.
- **incorrectness relative to the want** is the settled floor, 8.4.

### 8.2 each residual, binned

| residual as previously stated | bin | why |
|---|---|---|
| semantic paraphrase leak: two functions for one concept, different names, outside the rewrite rules, *silent* | **closeable** (was miscounted as fundamental) | duplication is refused at *declaration*, before a body exists: `provide` by contract (2.1) returns every existing declaration whose `L`-contract is equivalent to or entails the new one, and the verdict "reuse when entailed" is forced. names never enter into it. the only pair this cannot see is two contracts that are `L`-inequivalent yet semantically equal, and from inside the codebook those are two concepts by definition. if they are "really" one, that is a rule missing from `L`, admitted like any other (8.3), and it is not silent: the writer had to declare two different contracts |
| value-level contracts have no checker | **closeable**, unbuilt | decidable value theories with exact checkers exist (refinement types over linear arithmetic, smt-backed obligations, bounded model checking with the bound in the certificate). building one into the fact base is work, not a theorem |
| effects, purity, io not checkable | **closeable**, unbuilt | type-and-effect systems are decidable. in rust the effect layer is not in the type language, so for rust it is value-level (1.2); in a language with an effect system it is type-level. language-dependent, not fundamental |
| non-type signature properties (lifetimes, `async`, `unsafe`, `const`) cannot be deferred | **closeable**, language-dependent | in a language with effect and lifetime polymorphism or declaration-level inference, a declaration is effect-polymorphic until forced and the deferral exists. rust lacks `async` polymorphism, so for rust the pick is a record from the start. the forcedness check still applies, so never silent |
| "forced" is relative to the fact base | **cost** | deepening the fact base can only split admissible sets, never merge them, so a shallower fact base produces *more records*, never a silent commit. the error direction is safe; the cost is record burden |
| leaf representation and algorithm choices are not forced | splits three ways | if both candidates satisfy the `L`-contract, the difference is style: **closeable**, mdl picks. if the difference is a property the want cares about that `L` does not express (a time bound, a memory bound), it is **closeable** by putting that property in `L` (resource-aware type systems exist; unbuilt). what remains after both is the want itself: **want**, 8.4 |
| contract strength is the writer's | **closeable** | compute the strongest postcondition of a body in `L` (a verification-condition generator does this; for bodies built from `L`-contracted operations and structural iteration it is computable) and require the declared contract to be entailed by it. the gap between them is behaviour the body has and the contract does not promise, i.e. free decisions at the leaf, each forced or recorded like any other. a weak contract then cannot be written silently. loops with no derivable invariant: the invariant is declared and admitted into `L` like any other rule (8.3), or iteration is restricted to structural forms whose invariants derive |
| content of a decision record, admission of a verdict, is human | splits | style classes: **closeable**, one form fixed by the declared order (3.6). semantic classes: the pick is where the want enters: **want**, 8.4 |
| `manual` invalidation conditions | **not a residual** | `manual` is the tag for conditions that depend on the want (section 6). it is 8.4 wearing a label, and nothing else may carry it |
| raw text writes | **closeable** | the primitive layer is complete; refuse raw writes and the count is zero. kept open only for tooling maturity (section 5) |
| human decides new-vs-synonym at the vocabulary | **closeable** | `L`-equivalent contracts are one word, refused; `L`-inequivalent are two, admitted. a distinction outside `L` is a property waiting to be admitted into `L` (8.3) |
| cold start on a legacy corpus | **cost** | the mechanism is correct on day one and every class is *free*, so the record burden is the whole corpus. the discovery lane proposes tightenings; an llm there is faster than a human, and the mechanism accepts nothing on its say-so. nothing is wrong, something is slow |
| "recall vs precision" | **not a residual** | zero false positives, and misses are either visible (records) or not yet admitted into `L`; 8.5 |

### 8.3 `L` is a process, and the rule it obeys

an earlier version of this section presented "no decidable `L` captures every program that has the property" as a wall. that is true of a *fixed* `L` and nobody proposed one; the codebook is open by admission everywhere (1.1) and `L` is no different. rice's theorem and diagonalization forbid one closed-form decidable `L` that is complete; they do not forbid changing `L` whenever a wanted program falls outside it. for any particular program anyone wants, some reachable `L` admits it. the process does not terminate, and that was never the plan.

an earlier draft also said growth had to be monotone. it does not, and the claim was an artifact of writing the process as a chain. a rule that was admitted and turns out wrong is retracted; a rule that is too loose is replaced by a tighter one. what retraction costs is exactly what the whole-corpus transaction in 1.1 already charges: every certificate whose derivation used the retracted rule is recomputed, every site explained only through it is reopened and resolved in the same commit. that is a cost, visible and bounded by the dependency graph, not a breakage. the two things that are actually load-bearing:

- **every version of `L` is decidable, jointly.** a rule is admitted only if the checker can still discharge every obligation *in combination with everything already admitted*, not in isolation (1.4: two decidable constraint languages do not combine into a decidable one for free). an admission that made the joint check undecidable would turn certificates back into guesses, which is the section 0 ban re-entering through the spec language.
- **certificates name their premises.** a discharge records which rules it used, so that any change to `L`, in either direction, can enumerate exactly what it invalidates. without that, retraction would have to be forbidden, and *that* is the only sense in which monotonicity was ever "safer": it is what you are stuck with if derivations do not carry dependencies.
- **a decision record is the admission queue.** a record that licenses a property `L_n` cannot check ("holds by X, X not in `L`") is a statement of what `L_{n+1}` needs. the record count is the queue length, and the decision-stream essay's line applies unchanged: a note that should have been a rule is a missing primitive. a record is trusted until it is promoted, so the queue is also the only place a wrong semantic assertion can sit, and it is counted.
- **a project may run with the queue closed.** no semantic records at all; a program outside `L_n` waits for `L_{n+1}` or lives behind a foreign boundary that is itself a contract at the edge. that is a strictness dial, the project's call, and both settings keep the invariant.

so the honest statement is not "soundness costs completeness" as a limit; it is "`L` is open, admission is how it grows, and the queue is the meter." the crescent notes' "subset-widening, not big-bang" is the same process described from the language side.

### 8.4 the want

the point where the want enters the artifact is the non-forced residual: the content of semantic decision records and verdict admissions. that was the settled floor from the source conversation ("the user decides") before this doc existed, and this doc adds nothing to it except the design consequence already carried in sections 2, 3.4 and 6: forced decisions cannot be wrong relative to a want because they were not chosen, so the surface a person certifies is exactly `H(decisions | codebook)`, and every tightening shrinks it.

### 8.5 what "outperform heuristics" means after all that

every rejection is a certificate (an entry, or the absence of one, or a failed `L`-obligation). every admission permanently closes a class instead of being re-guessed next run. the codebook is a reviewable spec, not weights. misses are either visible (records, verdict burden) or not yet admitted into `L` (8.3), never silent. a heuristic approach has none of those properties and one this design lacks: recall on day one against a corpus nobody has tightened yet. that is the trade, and it is the trade the source conversation asked for.

---

## 9. what exists today, mapped (not a roadmap)

for orientation only. which of these get built, and in what order, belongs in TODO.md.

| design piece | repo today |
|---|---|
| canonicalizers: shape, position, fs layout | `normalize-mdl-ast` (`bottom_up`, `top_down`), `normalize-mdl-fs`, `normalize-code-similarity` (normalized ast hashing, skeleton) |
| admission inequality | `normalize-mdl-core` has the model and bit costs; `expected_bits` is documented as approximate, so the exact encoding for the inequality is missing |
| naming canonicalizer, grammar, vocabulary with contracts, concept trie | nothing. `CONTEXT.md` is a hand-written seed vocabulary with no contracts; `docs-coherence-concept-registry.md` is the prose-side sibling design |
| rewrite canonicalizer | nothing; `inferred-opinionation.md` argues the non-confluent-normal-form case |
| operation layer | `normalize-refactor` (actions → recipes → executor), `.refactor.scm` captures, `normalize-edit` / `PlannedEdit` with dry-run and shadow |
| decision records with selector references | allow files in `.normalize/*-allow` use `file:symbol:range` selectors; `load_allow_file` strips `#` comments, so a reason is free text the tool never sees; no invalidation field; per-command instead of unified |
| `provide` by position | the top-down model exists; no query surface reads it in the "what is expected here" direction |
| `provide` by contract | `type_refs` extracted into sqlite; not exposed to rules or queries |
| `explain` as membership gate | nothing; both mdl encoders emit rankings |
| meters (note-burden, raw-write count, manual-invalidation count, and whatever else a project admits) | `normalize-ratchet` holds `f64` counts, which is enough for counts |

---

## 10. feasibility

a real check, per piece, independent of what normalize already has. two earlier drafts of this section got the framing wrong in the same way twice. the first named one composition of tools as "the core," a single canonical build. the second replaced it with "options" per sub-problem, which read as two things it did not mean: that the short list of approaches was the space of approaches, and that each sub-problem was optional. neither is so.

the framing that fits the rest of the design:

- **each sub-problem below is an obligation.** the mechanism does not exist without it. what is undetermined is *how* it is met, never *whether*.
- **the approaches named under each obligation are the ones known today, not the space.** per 1.3, a list without a completeness proof is open. any of these can be replaced by an approach not listed here.
- **the pick is a decision, and it is admitted and retracted like every other codebook decision** (1.1, 8.3): recorded with its reason and its invalidation condition, re-evaluated when a better approach appears, never silently swapped.
- **the list of obligations is itself open.** there is one per mechanism piece, and the mechanism pieces are the explainers and the machinery around them, which are open (1.3). a new explainer brings its own obligation.

"feasible" below means: an approach exists that is built somewhere, or is a straightforward composition of things built somewhere, *after* the adapters are written. the adapters are not free: none of the tools named share a data model with each other or with normalize's sqlite fact base, and the substrate that ties them (codebook, certificates, transactions) is new code, not glue.

| obligation | approaches known today (not the space), with what was verified | state |
|---|---|---|
| structural, positional, layout canonicalizers | exist (`normalize-mdl-*`, `normalize-code-similarity`) | met |
| enumerate the decision-class space per canonicalizer | from the grammar via tree-sitter's `node-types.json`, the parent-to-child-kinds table. verified: it is *not in the repo* for any arborium grammar (`target/grammars/` holds `.so` and `.scm` only; the sole `node-types.json` in the tree is our own jinja2), so the grammar build would have to emit and keep it, and the file has known rough edges (supertypes, `extras` admissible anywhere, `multiple` losing order). or from the corpus: the parent-child pairs actually observed, which the mdl encoders already compute; closed per corpus rather than per grammar, an unseen but grammar-valid pair defaults to *free* (the safe direction), and the "mirrors the grammar's sum type" grounding in 1.3 then holds only for the grammar route | unmet; both known approaches are real, neither is free |
| verdict store, membership gate, exact admission inequality | a declared, versioned code length over the counts the mdl crates already keep (arithmetic coding, or a simpler explicit length) plus a verdict store. the encoding must be exact and reproducible; `Model::expected_bits` is not that | unmet; engineering, low risk |
| whole-corpus transactions with certificates naming premises | `salsa` (rust, what rust-analyzer is built on): dependency-tracked memoization with early cutoff. verified against what it does: it recomputes dependents; it does not hand back an inspectable premise list, and it is in-memory with no persistence, so it fits the daemon (`daemon-as-kernel.md`), not a one-shot cli over sqlite. or dependency tables in the existing sqlite index, hand-maintained: persistent, cli-friendly, more code. or an incremental datalog (differential-dataflow style) in place of the non-incremental ascent engine normalize runs today: the largest change and the most uniform result. under every approach the premise list a certificate carries is recorded by the design itself as part of the certificate value; no engine provides it | unmet; moderate to large, all known approaches are real |
| decision records with executable invalidation | normalize's datalog engine evaluates queries over its relations. verified: the engine does, the relations do not exist yet (the preamble has symbols, imports, calls, cfg, visibility, implements; nothing for codebook entries, vocabulary, holes, or package versions). add the relations, then the conditions are ordinary rules | unmet; engine exists, facts are new, low risk |
| rewrite canonicalizer (normal forms under admitted rules) | e-graphs with equality saturation (`egg`, `egglog`): equivalence under a rule set, extraction of a canonical representative by a cost function. verified against what it does: saturation needs an iteration or node budget and is *incomplete under it*, so "`L`-equivalent" is "equivalent under (rules, budget)" and the budget is part of the certificate; deterministic given fixed rule order and a deterministic cost tie-break. or a plain terminating rewrite system to a normal form (the `inferred-opinionation.md` framing): complete when the rules are confluent, and where they are not, the non-confluence is a decision to surface. under every approach the term language and the rules are per language | unmet; moderate, the caveats belong in the certificate |
| naming grammar, vocabulary with contracts, concept trie, indistinguishability report | identifier parsing is trivial; word contracts are predicates over signature facts normalize already extracts (`type_refs`, not yet exposed to rules); "exactly one word's contract fits" is a small constraint check | unmet; moderate. the cost that dominates is bootstrapping a vocabulary on a legacy corpus (8.2), which is human time |
| operation layer (correct-by-construction moves) | `normalize-refactor` has the layering (actions, recipes, executor); verified: `extract_function` derives parameters from cfg liveness, so its correct-by-construction claim holds. each new operation and each new language is a grind of scope and free-variable handling; `.refactor.scm` exists for five languages | partly met; breadth is the cost. for *agents* this is an api; hazel-grade never-unparseable editing for *humans* across many languages is a research-grade ux and nothing here requires it |
| lift raw writes (section 5) | parse, tree-diff (tree-sitter gives the old and new trees; tree diffing is standard), express as primitives, match against operation compositions. the matcher is new and per-operation | unmet; moderate |
| type-layer contracts and forcedness by unification | **needs a real typechecker per language.** normalize is tree-sitter based and has none. known today: rust via `rustc` or rust-analyzer's crates (unstable api); typescript via `tsc`'s api; python via pyright, partially; javascript and most of the 99 grammars: nothing. none of those export derivations, so premises at this layer are unavailable and the fallback is full re-typecheck on change, which is what compilers do anyway | unmet; **the obligation with the highest risk.** design-sound; practically per-language integration with heterogeneous external tools, met only where a queryable checker exists. everywhere else the type layer is empty and the mechanism degrades to structure plus naming |
| value-layer `L` (refinement types, smt obligations, strongest postconditions) | known today as per-language research-to-early-production verifiers (liquid haskell; dafny, f\*; prusti, creusot, verus, kani for rust), each with its own dialect and heavy annotation burden | unmet; **design-sound and not meetable as a language-agnostic facility today.** meetable inside one language designed to carry it, which is what crescent is. for normalize this rung is a record-and-count rung for the foreseeable future |
| `provide` by contract (hoogle-style search) | type normalization per language, on top of the type layer | follows the type layer |

two obligations are hard regardless of which approach meets them:

1. **the type layer's dependence on external per-language checkers.** the design needs unification against committed use sites. no language-agnostic tool provides that, and building typecheckers for arbitrary grammars is not on the table. what is known: integrate the few checkers that exist (rust first), accept full recomputation instead of dependency-tracked certificates at that layer, and let untyped languages run with an empty type layer. this is where "outperform heuristics" is weakest in practice: for a language with no checker, the mechanism can only enforce structure and naming, and every value-level claim is a record.
2. **value-level discharge across languages.** not a normalize problem; a language-design problem. the `L` rungs above types are unbuilt and stay so until they are built inside a language designed to carry them, not bolted onto ninety-nine grammars.

every other obligation is met by engineering with known tools and real adapters. meeting them, by whichever approaches get picked, delivers the inconsistency half of 8.1 in full and the correctness half up to the type layer of whichever languages have a checker to integrate. how long that takes depends on the picks, and the picks are decisions this doc records the shape of and does not make.

---

## 11. a hand trace on a real specimen

the question this answers: is the design specific enough to *predict* what it does to real code, and does the prediction land near "almost all real programs are rejected"? walked by hand, no build, on the specimen the source conversation already used: `fractal/packages/http-api-projector/src/dx.ts` (181 lines, three exported functions, three exported types, about half the lines are comments). corpus for verdicts: fractal's 504 typescript files, sampled with grep where the trace needed a class's distribution. counts below are from those greps, not estimates.

**what the trace needs, and what it does not have.** a trace is relative to a codebook state. on day one every class is *free* (1.1) and every site needs a record, which rejects the file trivially and says nothing. the informative state is after mdl tightening from the corpus, and the admission inequality (3.2) cannot be run by hand, so each class verdict below is read off the corpus distribution and marked as "would plausibly be forced" or "would stay multimodal." that is the first thing missing: the verdicts are inferred from counts, not computed. the second: fractal has no declared naming grammar or vocabulary, so the naming layer is run against the doc's example grammar (function := verb object?, type := noun phrase) and a vocabulary read off the corpus's own verb distribution. the third: fractal declares no value-level contracts, so that rung is empty and certifies nothing. with those three stated, the rest is mechanical.

**structural layer.** dx.ts's constructs against fractal's distribution:

| class | dx.ts | corpus | likely verdict | result |
|---|---|---|---|---|
| exported function form | `export function` ×3 | `export function` 627 vs `export const … = (` 29 | forced: `export function` | explained |
| optional-field guard | `!== undefined` ×10 | `!== undefined` 522 vs truthiness `if (x.y) {` 16 | forced: `!== undefined` | explained |
| default via `??` | ×2 | 714 occurrences | forced or dominant mode | explained |
| build-up of a `Record<string, T> = {}` by conditional assignment | ×3 | present in 68 files | admitted mode | explained |
| braceless one-line `if (…) x = …` | ×7 | 237 occurrences | admitted mode | explained |
| braceless `if` with the statement on the next line (lines 129–139) | ×3 | ~71 occurrences | admitted, minority mode | explained, or a record if the verdict forces the one-line form |
| `return cond ? a : b` as the whole return | ×1 | 0 hits for a multi-line return-ternary in the corpus | free or unseen | **record** |
| banner comments `// =====` | ×3 | 163 files | admitted mode | explained |

so on the order of several hundred structural sites, roughly one class is unexplained. dx.ts is ordinary typescript by shape, which is what the study measured (structure entropy 1.58× the mean, not extreme).

**naming layer.** functions under verb + object: `crud` (no verb; the corpus's constructor verbs are `create` ×27 and `to`/`from` ×233), `restCrud` (adjective + noun, no verb), `httpProjection` (noun phrase; the corpus has `project` ×7 as the verb). all three exported function names fail the grammar, and none of their tokens is a corpus verb, so each is a candidate word at admission with no word to be forced to. the corpus has a few dozen noun-named exports of its own (`fallback`, `pipe`, `source`, `kebabCase` …) out of 627, so the class "function name without a verb" is a real minority mode; whether it is admitted or forced away is a verdict. types `CrudHandlers`, `RestCrudOptions`, `HttpProjectionOptions`: noun phrases, explained. the type fields `list / create / get / update / delete` are verbs in noun positions; explained only if a verdict admits "operation-map keys are verbs," which api-tree's convention does. locals `children`, `rootChildren`, `idChildren`, `idParam`, `transforms`: nouns, explained; `rewrite` as a function-valued local: verb, needs the verdict "function-valued locals may be verbs," which the corpus's own style supports. **net: 3 of 3 exported function names unexplained**, everything else explained or one verdict away.

**contract layer.** typescript, so a checker exists. the three signatures unify with their use sites (`dx.test.ts`, and `api()` / `op()` / `composeTransforms()` from the imports); nothing is over-committed, nothing is flagged. the `?? "id"` default and `opts = {}` are value-level facts with no declared contract, so they are neither flagged nor certified. this layer explains the signatures and says nothing else, which is what "empty value rung" looks like.

**duplication.** `crud` and `restCrud` each unroll five statements of identical shape (`if (handlers.X !== undefined) children.X = op(handlers.X, http.Y, …)`), ten in all, differing only in leaf text. the bottom-up canonicalizer sees one shape ×10. whether that is unexplained depends on the verdict for "n sibling statements of one shape differing only in leaves"; under the admission inequality a table plus a loop describes it in fewer bits than ten unrolled lines, so the forced form is plausibly the folded one, and the unrolled form is a **record** ("unrolled on purpose because …") or a rewrite. `crud` vs `restCrud` as a pair is the semantic-paraphrase case: different names, overlapping contracts (`CrudHandlers → Node`), and the `restCrud` doc comment spends eleven lines explaining that it is not a duplicate of `crud`. under `provide` by contract (2.1), declaring `restCrud` would have returned `crud` as an entailment candidate, and the distinction ("REST shape, not flat sibling keys") would be a recorded `distinct-from` at declaration instead of prose. one **record**.

**comments (3.5).** about 90 of 181 lines. presence: fractal averages 28 line comments per file and 442 of 504 files carry jsdoc, so comment presence is an admitted mode and dx.ts's density (~50% versus the corpus's ~18% comment-to-code line ratio) is only a record if a density verdict exists, which is unlikely. content is where the flags are:

every comment in the file, classified under 3.5 (purpose → rendered from the vocabulary entry or record; contract → re-homed as a structured contract declaration and rendered, never kept as prose; reference → must resolve; how → delete):

| lines | content | class | verdict |
|---|---|---|---|
| 1–10 | header: lists the exports and what each is for | purpose ×3, restated | rendered once from the vocabulary entries at each declaration; the header copy is a second rendering. **delete** |
| 11 | "see `docs/design/routing-and-transforms.md` § DX" | reference | **keep**; must resolve |
| 25–27, 63–67, 146–148 | banners: "`crud()`, convention constructor for the standard 5-op REST resource" | purpose, restated | same rendering a third time. **delete** |
| 30 | "All optional" | contract, type layer | the five `?` fields already say it. **delete** |
| 30–31 | "pass only the operations the resource supports; `crud()` wires the rest for you" | contract, value layer | "wires the rest" claims behaviour for absent handlers; the body does nothing for them. **a contract claim the body contradicts.** declared as a structured postcondition it fails discharge and is rejected; with no `L` rung yet it sits as an undischarged record, counted, and fails the day the rung exists. it never sits in prose. this is the one false statement in the file, and it is a *what*, not a *how* |
| 42 | "Convention constructor" | purpose | the concept path (a `create` of a resource shape) rendered. **keep as the rendering**, once the vocabulary has the word |
| 42–43 | "returns a node with standard CRUD operations and HTTP method metadata pre-wired via `http.*` bundles" | contract, split by declarability | `→ Node` hides the children, but typescript can declare "a child per provided handler key" as a narrower return type, so that half is **lifted into the signature and the prose deleted**. the method-metadata half (`http.get` on `list`, and so on) is not type-expressible with api-tree's `Node`, so it is **declared as a structured value-layer contract** on `crud` (undischarged until an `L` rung can see `op()`'s contract; counted) and the comment line is a rendering of that declaration. an earlier draft kept the whole sentence as prose; that was the declarability loophole, and a later one kept the remainder as prose, which was the comment-as-home error |
| 44 | "not all five operations are required" | contract, type layer | the `?` fields again. **delete** |
| 46–48, 120–123, 171–175 | usage examples | neither | an example is one instance, not the contract; if wanted as a check it is a test (discovery lane). **delete** from the comment |
| 50–51 | "users can define their own `crud()` trivially, ~7 lines over `api()` + `op()` + `http.*`" | how | the body described. **delete** |
| 51 | "this is the batteries-included default" | purpose, why-it-exists | **a decision record**, rendered at the site |
| 69 | "`restCrud()`'s own options" | purpose of a type | derivable from the type's name and use. **delete** |
| 74 | "defaults to `"id"`" | contract, declarable | the default lives on body line 126 (`opts.idParam ?? "id"`). typescript declares defaults (`{ idParam = "id" }: RestCrudOptions = {}`), so the fact is **lifted into the signature and the prose deleted**. an earlier draft kept it because it was "not in the signature"; it was not in the signature because it had been hidden in the body, which is the over-commitment, not a reason to keep prose |
| 72–73 | "binds `input.bookId` for get/update/delete" | contract, value layer | the link from the argument to the produced node's fallback param is not in the signature and not type-expressible (the result is `Node`). **declared as a structured contract** on the `idParam` field (an obligation discharged via `fallback()`'s contract once a rung can compose them; a counted record until then); the comment line is its rendering. this is the only part of the `idParam` doc that survives, and it survives as a declaration, not as prose |
| 78–80 | "convention constructor, sibling to `crud()`, producing the REST resource shape instead of the flat sibling-key shape" | purpose + `distinct-from` | the concept path plus the distinction from `crud`. **rendered from the vocabulary entry**, whose `distinct-from` is exactly this sentence |
| 82–88 | the route table (`GET /` list, `POST /` create, `GET /:id` get …) | contract, value layer | the produced resource's http shape after `moveTo` collapse: not in the signature, and not type-expressible (the collapse is `applyMoveTo`'s semantics, which no return type carries). **declared as a structured postcondition**, one obligation per row, on `restCrud`; the table in the comment is a rendering of it. stated for honesty: each row is one body line, so the table's information is zero relative to the body and nonzero relative to the declaration, and the design keeps contracts relative to the declaration; if api-tree's types ever carry method metadata, the declaration lifts into the signature and the rendering goes like the defaults did |
| 90–93 | "`crud()` stays as-is … genuinely different combinator, not a backwards-compatible upgrade" | purpose, why-it-exists | **a decision record** (the `distinct-from` reason), rendered |
| 95–99, 105–109 | how `applyMoveTo` resolves `".."`; how the children collapse onto the parent | how, of another symbol | `applyMoveTo`'s implementation narrated here. **delete** |
| 100–104 | "the identical mechanic `library-api`'s `readBook` … already use (see `examples/library-api/src/tree.ts`)" | reference (precedent) | **keep**, as the reason field of the record above; must resolve |
| 110–113 | what `fallback()` constructs instead of a hand-rolled literal | how, of another symbol | **delete** |
| 115–118 | "`opts.fallback` is only set when at least one of get/update/delete is provided" | contract, value layer, with a broken reference | the claim is a real postcondition (no id segment without id-scoped ops). the reference is wrong: `opts` is `RestCrudOptions`, which has only `idParam`; the comment means the produced node's fallback. **reference rejected; the postcondition is declared structured** (on the result's fallback segment, which is what the sentence meant) and the rendering is regenerated with the right reference. an earlier draft said delete; that was the *how* test misapplied to a *what* |
| 151–153 | `transforms`: "defaults to `[applyMethods, applyMoveTo, applyResponse]`" | contract, declarable | the default lives on body line 178 (`opts?.transforms ?? […]`). declarable as a destructured default in the signature, so **lifted and the prose deleted**. same walk-back as line 74 |
| 153–155 | "order matters, `composeTransforms` runs them left to right" | contract, precondition on the argument | part of *this* declaration's contract (how its argument is interpreted), discharged by `composeTransforms`'s contract. **declared as a structured contract** on the `transforms` field and rendered; not kept as prose |
| 159–162 | "one-call `Node => HttpRoute` projection with the standard pipeline pre-composed" | purpose | the concept path rendered. **keep as the rendering** |
| 163–167 | "equivalent to `composeTransforms(…)(naiveTransform(apiTree))`" | how | the body verbatim. **delete** |

so of roughly ninety comment lines, **nothing survives as authored prose except two record reasons.** five contract facts the signature cannot carry (the method metadata, the `idParam` binding, the route table, the `transforms` ordering, the fallback-segment condition) become **structured contract declarations**, undischarged and counted until fractal has a value-layer rung, and are rendered back at the site; three more contract facts are **lifted into the signature** (both defaults, and the children-per-handler half of the return type); three **vocabulary entries** (`crud`, `restCrud`, `httpProjection` as concepts, each with its `distinct-from`) and two **decision records** (why `crud` exists in the library; `restCrud` is distinct from `crud`, with the `library-api` precedent as its reason's reference) are rendered once each instead of three times; **one contract claim is false** and fails the day it is discharged; **one reference is broken** on a contract that is otherwise right and is regenerated correct; and everything else is the body narrated and is refused by the inequality. two earlier tallies kept twenty-five, then fifteen, lines "as contract"; both were the comment-as-home error, and the walk-back went where the rule sends it: into declarations, out of prose.

**tally.** on a codebook tightened from fractal: structural sites, hundreds explained, about one class unexplained; names, three of three exported functions unexplained; signatures, all explained, value rung empty; duplication, one or two records; comments, roughly half the lines refused as *how*, three contract facts lifted into the signature, five declared as structured contracts and rendered, purpose rendered from vocabulary and records, one false contract claim, one broken reference, zero authored prose left except two record reasons. concentrated exactly where the study measured dx.ts as anomalous (identifiers 5.5× the mean, comments 6.7×, structure only 1.58×). the mechanism as designed reproduces the study's finding by membership instead of by entropy, on the same file, with a reason attached to each flag.

**the count, re-run under the rules as they now stand.** the first pass counted "about a dozen" unexplained sites; that was before 3.5 settled that a comment is explained only if every sentence is a rendering of something structured. fractal has no vocabulary, no decision records, and no structured contracts, so on the specimen as it sits:

| explainer | unexplained sites in dx.ts | why |
|---|---|---|
| structure | 1 to 11 | the return-ternary class (0 corpus hits), plus the ten unrolled guard lines if the repetition verdict forces folding |
| names | 3 to 9 | the three exported function names; plus the five verb-named type fields and the verb-named local `rewrite` if no verdict admits them |
| contracts, declarability | 2 | the two defaults hidden in bodies (`?? "id"`, `?? [...]`), declarable and not declared |
| comments | ~26 of ~27 comment nodes | every comment node is authored prose with no structured source behind it. the one possible exception is line 11, a reference, explained iff its target resolves |
| **total** | **~32 to ~48 of roughly 700 named nodes, 5–7%** | |

per *file*, rejected, as before: a conjunction over sites fails at the first one. per *top-level symbol*, 6 of 6 rejected (each function has a name and a comment; each type has a comment).

**what "99.99% of programs" means after this.** the claim is about *files* (or commits), not sites, and it holds, but the reasons are not what the phrase suggests. on fractal's own numbers: 442 of 504 files carry jsdoc, which under 3.5 is authored prose with no structured source, so at least 88% of files are rejected on comments alone before anything else is checked; add the noun-named exports (a few dozen of 627), the 714 `??` sites most of which are declarable defaults, and one structural oddity per file, and the conjunction takes the per-file rate to effectively 100%. so "almost all real programs are rejected" is true for any file written without the codebook in hand, and the reason distribution on a well-kept corpus like fractal is **comments ≫ names > declarable-but-undeclared facts > structure**. structural drift is the smallest term. most of the rejection is unaccounted prose and names outside a vocabulary, which is what "inconsistency" means under section 1 (a site no explainer covers), but is not what most people picture when they hear it.

two honest qualifications. first, a large share of that rejection on a legacy corpus is bootstrap debt (1.1): the structured sources have not been derived yet, so nothing can render, and the per-file rate on day one measures how much of the codebook is missing, not how inconsistent the code is with itself. second, the per-site rate (a few percent) is the number that governs friction, and it is small; the per-file rate is near 100% because of the conjunction, and it is caught one site at a time, at the site, with the reason (3.3). the claim is checkable; it has to be checked per site and read per file.

**the steady state, once the codebook reflects the corpus** (2.2 has run through step 3: the population pass, the findings, the conform; the semantic verdicts are ratified, the record reasons are written; and it re-runs at every commit):

| what is being checked | per site | per file | what the rejected sites are |
|---|---|---|---|
| the existing corpus, *between commits* | 0% | 0% | nothing, by construction: the population transaction (2.2, steps 1–3) has conformed or recorded every site. this is the invariant the fixing produces, not a state in which detection has stopped; the next commit is a new corpus and the transaction re-runs |
| new code written through `provide` and structure editing (section 5) | 0% | 0% | nothing: a duplicate name resolves before it is written, a non-forced commit is a hole or a record at the site, a comment is a rendering |
| new code written without the tooling by a writer fluent in the corpus's conventions | ~1–3% | ~100% for any non-trivial file | almost entirely the **admission queue**: a new concept needing a word, a new value-level fact needing a declaration, a hand-written sentence that is not a rendering; plus the writer's actual deviations, which are few |
| new code written without the tooling by an llm | ~5–7% (the dx.ts profile) | ~100% | the same queue, plus names outside the vocabulary and prose at the study's measured rates (identifiers 5.5×, comments 6.7× the corpus mean) |

so the phrase "rejects 99.99% of programs" is true per file in every row except the ones where the code was written *with* the codebook, and in the steady state what it rejects is the admission queue, a handful of sites per file, each one either a new thing to admit or a real deviation, each caught at the site with its reason. that is the number the design predicts, and it is the number that makes strictness and zero friction the same thing.

**what is still missing to make this a computation instead of a hand trace,** in the order it bites:

1. the admission inequality run on the corpus, so verdicts are computed rather than read off counts (section 10, first two obligations).
2. a declared naming grammar and a seed vocabulary for the project (4.5; `CONTEXT.md` is the shape).
3. the comment explainers wired: comment references as resolvable facts, restatement and paraphrase over prose (3.5, `docs-coherence-concept-registry.md`).
4. nothing else. the type layer already exists for typescript, and the value rung being empty is a true statement about the specimen, not a gap in the trace.

---

## 12. a program is its behaviour; everything else is implementation

two earlier versions of this section looked for the ideal form of a program among artifacts (a residual, an expansion, a history; then "whatever the codebook makes it look like"). both were answering the wrong question, because both took some implementation-layer object to be a candidate for *the program*. the definition that resolves it:

> **a program is its behaviour.** two implementations with the same behaviour are one program, regardless of shape, encoding, or the codebook that happened to produce them. implementation details vary under program identity, so they are not part of what a program is.

this is not new to the design; it is what the contract layer already asserts, taken to its conclusion. what follows is what it means with the machinery already here, and how far the spec itself compresses under the same pressure the rest of the design applies to everything.

**identity, as the design can see it.** the behaviour is the input/output relation, and it is not an artifact (rice; 3.7). what the design *can* see is the strongest specification of an implementation in `L`: its strongest postcondition, `sp_L`, which 3.6 (operation 3) already computes and declares. so:

- to the codebook, **two implementations are one program iff their top-level `sp_L` are `L`-equivalent.** that is decidable, it is exactly 3.7's contract row applied to the whole rather than to a declaration, and it is what `provide` by contract (2.1) uses to refuse a second implementation of an existing program before its body exists.
- `sp_L` is the shadow of the behaviour in `L`, not the behaviour. two implementations `L`-identical may differ outside `L`; the design certifies "one program as far as `L` sees," and 8.3 says `L` grows without completing, so identity converges on behaviour and never arrives. the failure direction is the safe one (3.7): an `L` too weak to separate two behaviours calls them one program, which is a missed distinction that surfaces when `L` grows or a contract is declared, never a silent merge of two things the codebook was told are different.
- "behaviour" is relative to what is observed. the input/output relation is the default; if the want cares about latency, memory, or effects, those are contract layers (1.2) and then they are part of the behaviour. what counts as observation is the want's call, and it enters as contract, not as prose.

**the consequence for everything below the top.** if the program is the behaviour, then a program's *top-level* contract is its identity, and every other thing the design tracks is implementation:

- **intermediate contracts** (the contracts on the declarations a program decomposes into) are choices of decomposition. the top-level contract is entailed by them plus the composition (3.4), so given the top, they are one way among many of realizing it. variable under identity: implementation.
- **names, structure, form choices, the codebook's verdicts** are the codebook's business, and 3.7 shows that the same program has many of them. implementation.
- **decision records and their reasons** explain non-forced *implementation* picks. they are accounting for how this realization was chosen, which is why their count measures the pair (codebook, implementation) and not the program (the last line of the previous draft, now placed correctly). implementation.
- **the codebook itself** is shared across programs and changes under retraction (1.1). implementation, at the scale of the corpus.

so the earlier draft's "residual" was not merely encoding-relative; it was the wrong category. it is implementation debt under a codebook, and no part of it is the program.

**pushing on the spec itself.** the top-level contract is the identity, but it does not follow that it is an irreducible authored blob. apply the design's own minimality discipline to it:

1. **it has a canonical minimal form.** in a decidable `L` with canonical normal forms (propositional logic has one, reduced ordered decision diagrams; decidable arithmetic fragments have normal forms), the shortest `L`-formula equivalent to a contract is computable and unique up to the form's ordering. the contract's *size* is therefore not the writer's; it is how small `L` can make the behaviour, which is an upper bound on the behaviour's own size, never the size itself.
2. **it is derivable from an existing implementation.** `sp_L` of the whole *is* the top-level contract, induced (3.6). for a program that already exists, nothing about its spec is authored; a person only certifies that the induced behaviour is the one wanted (8.4). for a program that does not exist yet, the top-level contract is the only thing authored, and it is authored in `L`, not in prose.
3. **its intermediate structure compresses by entailment.** a set of contracts is redundant where some are entailed by others; the generating set of the theory is computable in a decidable `L` (a minimal one greedily; a minimum-cardinality one is hard in general and not needed). that is a statement about the decomposition, which is implementation, but it means even the implementation's contracts are mostly derived, not written.
4. **recurring reasons are missing rules.** a reason that appears on many records compresses into a codebook entry (the decision-stream essay's line, applied by the inequality); what survives is one-off reasons, which measure the codebook, not the program.

**what survives all of that.** exactly one thing, and it is not an artifact and not prose: **the information that selects this behaviour from the alternatives.** its size is the behaviour's kolmogorov complexity, the floor no description in any `L` goes under (8.3), and it is not computable. it enters the design as the content of the top-level contract, in canonical form, in `L`, either authored for a new program or certified for an existing one. it cannot be derived from anything the design holds, because everything the design holds is either downstream of it (implementation) or is a shadow of it (`sp_L`). that is 8.4 re-derived from "program = behaviour": the want is the choice of behaviour, and its information content is the one irreducible quantity.

**what "ideal" means, and it is not relative.** an earlier draft said "ideal" could only mean "minimal under the codebook in use." that conflated two claims that are different, and only one of them is true:

> **ideal = zero bits beyond the behaviour itself.** a description of a program is ideal when its length is exactly the behaviour's information content: nothing in it is implementation, encoding, or codebook. that is one fixed target, the same for every codebook and every `L`, and it is not computable (it is the kolmogorov floor).

so every codebook-relative minimum (3.2's inequality run to completion under `C`) is a **bounded approximation** to that one target, not an ideal of its own: `H(program | C)` is an upper bound on `K(behaviour)`, and improving `C` (admission, a richer `L`) lowers the bound toward the same fixed floor. "no single correct target" is false, and the earlier draft said it when it meant something else. what it meant, "no computable way to reach it," is true only of one part, and the two-part structure below splits it into three claims:

- **the behaviour's floor is uncomputable and never reached.** this sounds like it contradicts "the behaviour is the program's identity," and it does not, because two different things are being said about the behaviour. *what* the behaviour is: fully fixed, the identity, not in question; given `L`, even decidable to compare (the `sp_L` test above). *how short its shortest description is*: not computable, even for a completely known object. kolmogorov complexity is uncomputable by the same self-reference that makes the halting problem so: no algorithm can, in general, certify that a description is minimal or find a shorter one. so the design can hold the behaviour exactly (as a top-level contract in `L`) and still never know how far that contract's length is from the floor. knowing the thing and knowing its minimal encoding length are different claims, and only conflating them makes "still uncomputable" sound wrong.
- **the conventions, within a fixed explainer family and a fixed `L`, are reached, mechanically.** the forcedness check is decidable (3.4); conform (2.2) makes every forced site cost zero; the mdl-optimal codebook over a *finite* family of candidate entries is computable (exhaustive search in principle; a greedy search is certified for the compression it achieves, not for optimality, which is fine under section 0 because nothing uncertified is accepted, but a claim of "optimal" needs the exhaustive search or it is only "compresses by this much"). so "zero bits per site for everything already conventionalized" is not approached; it is achieved, with a certificate.
- **the conventions across the open explainer set and a growing `L` are asymptotic.** whether some explainer not yet admitted would force more sites is the question "is there a shorter description," which is kolmogorov-flavoured again and has no last step (8.3).

so the descent (8.3) is not wandering among relative optima; within each family it lands, and across families it converges on one point it can never verify it has reached. this sits alongside section 1's "no external ground truth" without contradiction: *consistency* is relative to the codebook (there is no fact of the matter about which convention is right), while *identity and ideality* are relative to nothing (there is a fact of the matter about which behaviour was meant, and about how many bits it takes to say it).

**the ideal implementation: behaviour plus conventions, at zero bits per site.** "zero bits beyond the behaviour" is the ideal of the *program*. an *implementation* has to have a concrete form, and its form is governed by conventions, which are real and cost something. the sharper statement, and it is the two-part code the design already runs on (3.2, `L(codebook) + L(corpus | codebook)`):

> **ideal implementation = the behaviour's irreducible content + the admitted conventions, with every site the conventions force costing zero marginal bits.**

check it against what is established, because it has to be a restatement and not a new rule:

- a forced site has an admissible set of size one (3.4), and `log₂ 1 = 0`: it costs nothing in `L(corpus | codebook)`. a convention's cost sits entirely in `L(codebook)`, paid once.
- the admission inequality (3.2) admits a convention iff `L(codebook)` grows by less than `L(corpus | codebook)` shrinks, i.e. iff the one-time cost is smaller than the per-site bits it saves, summed over the sites it will force. that *is* the amortization condition, so "a convention is paid once, not per occurrence" is not an extra principle; it is what the inequality means. 1.4's bound (the codebook never exceeds what it saves) is the same fact from the other side.
- 3.6 auto-admits style-class conventions with no judgement, which is what makes "zero bits per site" reachable in practice: for a style class the convention is free to establish beyond its own length, because nothing had to be decided.
- the sites that are *not* forced are exactly the ones carrying nonzero bits in `L(corpus | codebook)`, and those are the decision records. so the note-burden meter is literally `Σ` over sites of the bits the conventions failed to force, which is the decision-stream essay's `H(decisions | engine)` in the design's own units.

one thing this sharpens beyond a restatement: the amortization is across the **corpus**, not one program. `L(codebook)` is shared by everything the codebook governs, so a convention's per-program cost goes to zero as the corpus grows, and a one-program corpus can never amortize much. that is why the codebook is a corpus-level object (1.1) and why a new project imports one (1.5): it borrows conventions whose cost was already paid elsewhere.

**so, the ideal form of a program under this design, stated once:** the program is its behaviour and zero bits more. its ideal implementation is that behaviour rendered under admitted conventions, every convention paid for once at the corpus level, every site the conventions force costing nothing, and every site they do not force carrying its bits openly as a record. what the design can produce is the nearest thing it can measure: the top-level contract in canonical minimal form in the richest `L` it has (an upper bound on the behaviour's size that tightens and never closes) plus a codebook whose per-site residual is as small as the inequality can make it. every implementation that satisfies the contract is the same program; the codebook picks one realization and accounts for the picks; none of that is the program. what a person contributes is the behaviour, once, and the semantic conventions the corpus cannot decide for itself, once each; the design's whole job is to make those the *only* things they contribute.

---

## 13. how it is achieved in practice: nothing is shipped but proofs

the adoption constraint, stated by the user: it has to feel like `pnpm i foo` / `pip install foo` / `cargo install foo`, working the moment it is in, with no ritual and no authoring first. and the target it serves, the whole way up: for a given intent there is one correct implementation, byte for byte, of which formatting is the slice already true and automated today.

**four drafts of this section were wrong, and the last one was wrong as a matter of fact.** the first three bootstrapped a codebook from the project's own corpus with more input switched on over time; the fourth shipped a per-language codebook derived by maintainers from a reference corpus. the fourth fails the doc's own rules twice. a blessed reference corpus is a curated closed set with no completeness proof (1.3), and its conventions are a human judgement dressed as ground truth. and the premise under it, that codebases converge on some standard set of conventions, is false: real corpora scatter across variants of every named standard, so "ship the conventions" asserts an empirical claim that does not hold, before any override mechanism could soften it. the same error was sitting in 3.6 as "admit the mode": a project's majority form is not more correct than its minority, and on a messy corpus the majority is the mess. both are fixed the same way.

**the two constraints, held at once.** (a) install-and-go with zero authored input; (b) every verdict called "correct" is one the design can justify, not one that is popular, shipped, or chosen. these are compatible for exactly the verdicts that have a justification independent of anyone's choice, and in tension only where no such justification exists. the design already knows which is which (3.6's classification), so the answer is per kind:

| verdict kind | is there a justified verdict without anyone choosing? | what install delivers |
|---|---|---|
| **style class** (alternatives proven equivalent, side conditions discharged at the site) | **no verdict is correct, and that is the definition** (3.6). so "correct verdict" is the wrong question for this row; the right one is whether the *fixing* of one form is justified, and it is, by the only argument style admits: all forms are equal, one must be fixed for consistency, and a **declared total order** on canonical terms fixes it, the same order for everyone, consulting nobody. that order is a convention, recorded as such (section 6), arbitrary and said to be. an earlier draft called the shortest form "correct"; it is not, and length is at most what the order happens to sort by. the argument for a universal order over the corpus's mode is universality (the byte-for-byte target), not correctness. this is gofmt's actual justification, stated instead of implied | the fixed form, immediately, and conform |
| **the equivalences themselves** (rewrite rules) | yes. a rule is admitted with a **proof** of equivalence from the language's semantics (the `switch` rule's derivation and side conditions, 3.7) or discharged by the value rung. the set is open; each element is grounded (1.3). nothing about which rules exist is a choice of convention | the rules, with their certificates, shipped per language the way grammars are |
| **name spelling** (which of several equally-contracted words renders a concept) | partly. consistency within a codebook is derived (one spelling per concept, 4.4). universality across codebooks is justified only where a **derivation rule from contract to name** is admitted (`returns bool` → `is_`, `returns Result` → `try_`: the rust api guidelines contain such rules, and those are derivations, not tastes); otherwise the declared total order picks, arbitrary and said so | consistency immediately; universal spelling only for concepts a derivation rule covers |
| **semantic class** (alternatives not proven equivalent) | **no.** there is no correct verdict without the want (8.4); no corpus, reference or otherwise, is evidence of which form is right, and a shipped one would be an assertion with nothing behind it | detection only: the class is *free*, its sites are flagged as unresolved, and the ratification shortlist (3.6) waits for a person |

so what ships with the tool is **proofs, and conventions that are shipped as conventions**. the proofs: the per-language rewrite rules with their certificates and side conditions (which make style a per-site property, 3.6), and the mechanism. the conventions, each recorded (section 6) with the reason "one had to be fixed" and no claim of correctness: the declared total order that fixes forms in style classes; the contract-to-name rendering rules (`returns bool` → `is_` is a convention, not a derivation: `has_` would have served; what is justified about such a rule is only that it is a *function of the contract*, so it renders the same everywhere); and the model-class family the encoding starts from (3.2). an earlier draft said "exactly one convention." that was the closed-set overclaim again, caught by the doc's own test (section 0, last paragraph). the verdicts are derived on install from the proofs plus those recorded conventions, and they are the same for every project because nothing project-specific or maintainer-specific enters them beyond conventions that are the same everywhere and are labelled as conventions. the corpus is consulted for what the corpus is evidence *of*: which sites deviate from the derived verdicts (detection), what concepts the project's names denote (vocabulary induction, 3.6), and which semantic forms are in play (the proposals a person ratifies).

**so, literally, what install is.** `cargo install normalize` (or `install.sh`), then `normalize init`, which detects the languages present and takes their proven rule sets. from that moment: classes are enumerated, each site is classified style or semantic by the proofs and their side conditions, every style site is conformed to the form the declared order fixes, every semantic-class site is flagged as unresolved, the vocabulary is induced, the ratchet records the counts, and the hook, ci, lsp, and mcp transports (all existing) carry the result. nothing was authored, nothing was chosen per project, and every rewrite that happened has a proof of equivalence behind it and the one shipped convention as the reason for the form. what the person is then handed is the semantic shortlist and the sites to license, and that list is exactly the set of things for which "correct" does not yet exist.

**where the tension is, said plainly.** install-and-go is total for style classes and equivalences, partial for spellings, and empty for semantic classes, and that last emptiness is not a limitation of the on-ramp: it is constraint (b) refusing to install something with no justification. so the immediate value on install is precisely the set of verdicts that are justified without a person, and the byte-for-byte target is reached on install for that set and approached, by ratification and by growing `L` (which moves classes from semantic to style, 3.6), for the rest. a project that wants more on day one than that is asking the tool to assert things it cannot justify, and the design declines on purpose.

**what exists and what does not.** normalize already ships per-language artifacts and loads them per grammar (grammars, queries, `.refactor.scm`), so the delivery mechanism for proven rule sets exists. the rule sets themselves, with certificates and side conditions, do not; the canonicalizer with a declared total order does not; the gate, the verdict store, and conform through `normalize-refactor` do not (section 10). that is the practical path: prove the rules per language, declare the encoding, build the gate and conform, and install becomes install with nothing shipped that could be wrong.

**where the day-one cycle sits.** 2.2's populate / find / fix / hold runs on install with the derived verdicts, which is why it finds and fixes before the project has contributed anything; what it cannot fix, it flags, and that is the shortlist. what is never unique is the intent (8.4).
