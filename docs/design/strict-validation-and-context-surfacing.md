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

---

## 1. the substrate: a codebook

the source conversation settled that consistency = compressibility and that a codebase is its own spec. the decision-stream essay names the thing the corpus compresses against: the **codebook**, the small shared dictionary of structure such that every part of the codebase is cheap to describe *given* the dictionary.

this design makes the codebook a concrete, queryable artifact with four kinds of entry. all four are explicit, versioned, and inspectable. nothing in the codebook is inferred at query time.

| entry kind | what it is | what it explains |
|---|---|---|
| **pattern** | a canonical form under a named canonicalizer (see section 3), admitted because it compresses the corpus | "this shape, here, is normal" |
| **word** | a vocabulary entry: lemma, part of speech, contract (checkable constraints on anything named with it), `distinct-from` list | "this name means this concept and nothing else" |
| **operation** | a named, correct-by-construction edit, defined as a fixed composition of tree-edit primitives | "this is how code gets changed" |
| **decision** | reference (a selector, possibly matching many sites) + reason + invalidation condition | "this site deviates on purpose, and here is the license" |

a **hole** (a declared unimplemented step, an empty struct, an unfilled body) is a decision whose reason is "deferred" and whose invalidation condition is "when filled." it is not a separate entry kind. this matters: every in-progress state of a top-down design is fully accounted for under the same rule as a finished one.

the invariant the whole design enforces, stated once:

> **every site in the codebase is explained by exactly one of: a pattern it instantiates, a word contract it satisfies, an operation that produced it, or a decision that licenses it. nothing is anonymous.**

"explained" is a membership test, not a score. this is the refinement of the source conversation's "no anonymous residual": residual was framed there as "costs anomalously many bits." here it is "matched by no codebook entry." the bit cost is used exactly once in the mechanism, at admission (section 3.2), never at the per-site gate.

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

### 2.1 the three surfacing queries

`provide(intent)` is not one lookup. three keys into the same codebook, each deterministic:

1. **by concept path.** the writer names the thing first (`parse ∘ config`), the name is parsed under the naming grammar (section 4), and the resulting path is looked up in the concept trie. hit → "already exists, here." prefix hit (`parse ∘ config` exists, `parse ∘ config ∘ strict` does not) → "this is a variant; extend, don't duplicate." miss → proceed, and the name is now reserved.
2. **by contract.** the writer states the signature (`&Path → Result<Config>`) and the codebook returns everything whose contract unifies with it. this is hoogle. it works even where the vocabulary is thin, and it catches the case where two people used different words for the same shape (section 4.4 says what happens next). it needs type facts, which `normalize-facts` extracts (`type_refs` table) but does not yet expose to rules (`docs/design/inferred-opinionation.md` names this gap).
3. **by position.** the writer says where they are (parent kind, module, enclosing construct) and the codebook returns the patterns admitted for that context, ranked by corpus frequency. this is the top-down encoder's model (`normalize-mdl-ast::top_down`) read in reverse: not "is this child surprising here" but "what children are expected here." the ranking is for display; nothing is gated on it.

the ast compressibility study says parent-kind alone captures 57% of structural entropy. that is the empirical reason query 3 is worth having: position determines most of what the next construct should be, so telling the writer up front is cheap and removes most of the "you did it the unusual way" rejections before they happen.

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

under the codebook's declared encoding. this is exact arithmetic on a declared encoding, not a threshold. it is the mdl principle used as an inequality rather than as an anomaly detector. it also has the self-policing property the source conversation liked: n sites referencing one shared decision compress; n one-off excuses do not, so gaming the gate by spraying decision records makes the description longer and the inequality says no.

note on the landed core: `Model::expected_bits` is documented as an approximation (sums entropy only over observed symbols, ignores the laplace held-out mass). fine for the discovery ranking it currently serves; for the admission inequality the encoding has to be exact and declared, so that function is not the one to build the inequality on. that is a real gap, not a nit.

### 3.3 strictness composes with top-down because each level commits to only what it decides

settled in the source conversation, restated here because it is the reason "reject almost everything" and "no friction" are compatible:

a top-down design at level k is a set of commitments plus holes. `explain` at level k checks only the commitments. holes are decisions (section 1) and are explained by construction. so validation at every level is total, never "wait until the whole thing is done." the friction people associate with strict systems comes from validating a whole freely-generated artifact at the end; here nothing is ever whole-and-unvalidated.

the "empty struct" move is the data-shape instance. the control-flow instance is the same: a function whose body is a sequence of named, unimplemented calls in a committed order is fully validated at that level (the names resolve or are reserved in the concept trie, the order is a commitment, the bodies are holes).

### 3.4 does it go all the way down? (whole program, strictly top-down)

the stronger claim, checked step by step against the pieces above rather than assumed: can an entire program be constructed top-down, from an empty top-level contract to a complete implementation, with no step that has to happen bottom-up?

walking it: declare `main` with a hole (`provide` reserves the name, nothing exists yet). fill the hole with a committed sequence of named calls, each declared-with-hole through `provide`; their argument and return types are declared as deferred types (empty struct, the user's move). fill any of those bodies; when a body needs a field on a deferred type, that is a move on an existing hole, not a new bottom-up fact. when a body needs a callee that does not exist, `declare-with-hole` creates it. when a body needs a capability that has to be threaded from `main` (a database handle, an allocator, an async runtime), that is `add_parameter` applied up the chain as a move, or, done properly, a deferred `Ctx` type threaded from the top at level 0 that the leaf adds a field to. no step in that walk needs a child to exist before its parent commits, because every place a parent would need information from below is a hole with a license.

so the construction order holds. the checks that are not "construction order" and that this design does not and cannot make top-down:

- **the decidability judgement is the writer's, and over-commitment is only caught late.** "commit only what is decidable at this level" requires knowing what is decidable, which is not mechanizable. the classes that are almost never decidable early are known (error types, capability/context shape, field sets, owned-vs-borrowed return), and the codebook can admit patterns that force deferral by default for those (new declarations take a deferred error type, thread a deferred `Ctx`, etc.). that turns the common over-commitments into holes automatically. it does not catch every one. an over-commitment that slips through surfaces as an upward revision from below, which is still a move (a delta, never regeneration) and every intermediate state stays validated, so it is a cost, not a break in the order.
- **some languages cannot render a type hole without a placeholder commitment.** rust has no `_` in signatures; an empty `enum Error {}` means "cannot fail," the opposite of "undecided." the hole therefore lives in the codebook (decision record, reason "deferred") and the rendered artifact carries a placeholder the codebook knows is provisional. validation reads the codebook, not the placeholder. this is a real reason the hole cannot be "just the language's empty construct."
- **behavioural certainty accrues leaf-first, necessarily.** the codebook validates a hole-containing level *conditionally on its holes*. a test for `main` cannot pass while any transitive hole renders as `todo!()`. so construction is top-down and behavioural verification completes bottom-up, and that is not a flaw in the mechanism, it is what a hole means. structural strictness at every level is what makes this cheap: by the time the leaves are filled, nothing above them has a structural rejection left to deliver.

net: the whole-program top-down claim holds for construction, conditional on deferral discipline the codebook can default but not guarantee, with the language-rendering and verification-order caveats above stated so nobody reads "top-down" as "the tests pass at every level."

---

## 4. the naming layer: grammar, vocabulary with contracts, concept trie

this is the deterministic answer to semantic duplication. the source conversation got as far as "grammar and closed vocabulary, composable primitives, human decides what is new." this section fills in the mechanism, and section 4.4 is the part that makes it deterministic rather than curated.

### 4.1 grammar

an identifier is split by the language's case convention (deterministic: snake, camel, pascal, kebab are all unambiguous splits) into tokens, and the token sequence is parsed under a grammar per symbol kind. the shape is well-attested prior art (caprile and tonella; rust api guidelines; go's interface-satisfaction naming):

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

that is an exact statement about the model, not a guess about the words. the human's decision is then one of two moves, both of which improve the codebook: add the constraint that separates them (the model got sharper) or merge (the vocabulary got smaller). this is the decision-tree "residual leaf impurity → surface" logic from `inferred-opinionation.md`, applied to words instead of syntax. and it is the only place in this design where a human is *required* in the loop, which matches the source conversation's "the user decides, scoped to 'is this new'."

query-by-contract (section 2.1, key 2) is the same machinery from the other side: it finds existing symbols whose contract unifies with what the writer is about to declare, regardless of what they were named.

### 4.5 admission of a word

the process the source conversation said must exist and never specified:

1. the writer declares a name; the grammar parses it; every token resolves to a word or fails.
2. an unresolved token is a candidate word. the tool reports every existing word whose contract is indistinguishable from the candidate's declared contract (4.4). empty report → admit. non-empty → the writer either declares `distinct-from` with a distinguishing constraint the fact base can check, or uses the existing word.
3. admission is a commit to the vocabulary file, reviewable like code. `CONTEXT.md` in this repo is already a hand-rolled version of this (term, `_Avoid:_`, definition) with no contracts and no linter; `docs/design/docs-coherence-concept-registry.md` is the prose-side design with the same `distinct-from` shape. they are the seed.

bootstrap from an existing corpus is where this is slow, and section 8 says so.

---

## 5. the edit layer: complete primitives, open correct-by-construction operations, accounted raw writes

settled in the source conversation and restated with the repo mapping:

- **primitive layer, closed.** insert / delete / relabel on tree nodes. closed because provably complete for tree transformations (tree edit distance's basis), which is the only legitimate reason for a closed set. carries no correctness guarantee beyond well-formedness of the tree.
- **operation layer, open.** named operations (rename, extract-function, add-parameter, add-import, declare-with-hole, fill-hole, ...), each a fixed composition of primitives that guarantees a well-formed *semantic* result (extract-function handles free-variable capture by construction). open by admission: a new operation is admitted with its composition and the property it guarantees. `normalize-refactor` already has exactly this layering (actions → recipes → executor, with rename, extract_function, inline_*, introduce_variable, move_item, add_parameter as recipes) and `.refactor.scm` per-language captures underneath. that crate is the operation layer's home; it is not a separate concept.
- **raw text writes are accounted deviations.** a write that goes through neither layer (an agent's `Edit` tool, a human in vim) is an edit the codebook cannot explain by an operation. it is not forbidden (the primitives are complete, nothing is unreachable) but it is a decision record with reason "no operation expresses this" and it is counted. the count is the meter for where the operation vocabulary is incomplete, the same way note-burden is the meter for where the pattern codebook is incomplete.

why this is the frictionless form of strictness: an operation is checked at application with full context and rejects with a local reason ("this name does not parse", "this hole's contract is `Result<_>`, you gave `_`"). rejections are small, early, and about one thing. that is the "dense oracle" the decision-stream essay argues for, and hazel / snap! are the existence proof that full expressiveness is reachable this way without dropping to raw text (the source conversation settled that as "obviously everything").

**moves compose because functions compose.** a move is `codebase → codebase`. the log of applied moves is the decision stream of *edits*, and it is what makes the source conversation's "never regenerate, always delta" concrete: regeneration is a move whose delta is the whole file, and it is exactly as expensive and exactly as accountable as that description implies.

### 5.1 how an llm agent fits, given the ban

the agent is not in the mechanism. it is a proposer of moves. it calls `provide` (section 2.1) with a name and contract, gets back "exists / variant of / free", declares with holes, fills holes with operations. every step is checked by the codebook, deterministically. the agent can be arbitrarily wrong and the worst outcome is a rejected move with a certificate attached. the agent's freedom to emit raw text is preserved and counted (section 5). nothing the agent says is ever accepted on its say-so. that is the whole of how "llm-driven workflow" and "llm banned from the mechanism" coexist.

---

## 6. decision records

the user's minimal schema stands: **reference + reason + invalidation condition.** two constraints on the form of two of the fields, both needed for the zero-heuristic property to hold across time:

- **reference is a selector, not a location.** the unanswered question from the source conversation (does one decision license a class of sites or one site?) is answered: a reference is a query over the codebook / index (a concept path, a canonical form under some E, a tree-sitter query, a symbol path), and a single site is the degenerate case. this is what lets n sites share one decision and compress (3.2), and it is what makes references survive line shifts (the allow-file design in `duplicate-detection.md` already learned this the hard way: `file:symbol:range`, never bare line numbers).
- **invalidation must be executable, or declared manual.** a prose invalidation condition rots into a lying comment; the decision-stream essay's "conventions must self-check" applies to their exceptions too. so the condition is a query the tool re-runs (`until symbol X is removed`, `while dependency Y < 2.0`, `until vocabulary has a verb for Z`, `when this hole is filled`), or it is explicitly `manual`, in which case the decision is listed in every report as unverifiable and the count of manual decisions is itself a meter.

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

## 8. honest limits: where determinism does not beat heuristics

- **semantic equivalence is undecidable, so the rewrite canonicalizer is always incomplete.** two functions that mean the same thing, name different concept paths, and fall outside the admitted rewrite rules are *silently* two functions. not in the residual, not flagged. the bound on this leak: it requires two distinct admitted words or compositions for one concept, which means an admission event happened where indistinguishability did not fire (the contracts differed in some way the fact base could see). so the leak is exactly "contracts that differ but concepts that don't," shrinkable by deepening the fact base (types → effects → purity), never zero. same residual shape as `docs-coherence-concept-registry.md`'s "paraphrase that avoids the term lexically."
- **cold start on a legacy corpus is where an llm is faster and this design is only correct.** the tool can report the identifier token distribution (verbs seen: `parse` 41, `load` 30, `read` 12, ...) and which of those have indistinguishable contracts. it cannot pick the canonical one. a human does, one word at a time. an llm in the discovery lane could propose a whole vocabulary in one shot for the human to ratify; the mechanism does not need it and is slower without it. that is a cost, stated as one.
- **the fact base is the ceiling on contracts.** a word contract can only constrain what `normalize-facts` can see. today that is signatures, visibility, nesting, type refs (extracted, not yet wired to rules), a shallow cfg. "must be pure" or "must not do io" is not checkable today, so `load` vs `parse` can only be distinguished by argument type, not by effect. `inferred-opinionation.md` already lists this ladder; it applies here unchanged.
- **recall vs precision, stated once.** heuristic approaches catch more with an unknown false-positive rate and no certificate. this design has zero false positives (every rejection cites the entry or the absence of one), and its misses are of two kinds: outside the admitted model (visible as note-burden and admission events, which is the meter) and the semantic leak above (silent, bounded). "outperform" here means: every rejection is trustable, every admission permanently closes a class instead of re-guessing it next run, the codebook is a reviewable spec instead of a model's weights, and query cost is index lookups. it does not mean higher recall on day one against a messy corpus.
- **intent mismatch is permanent.** a spec is a lossy projection of the want; "the user decides" is the non-circular floor. surfacing shrinks the *avoidable* mismatch (the writer did not know X existed) and does not touch the unavoidable one (the writer knew everything and still wanted the wrong thing). nothing here claims otherwise.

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
| meters (note-burden, raw-write count, manual-invalidation count) | `normalize-ratchet` holds `f64` counts, which is enough for all three |
