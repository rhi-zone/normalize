# strict validation and context surfacing

two problems, one mechanism underneath.

1. **strict validation.** reject most possible programs, without that being painful for whoever is writing.
2. **context surfacing.** someone writing code (a person or an agent) doesn't know what already exists, and duplicates or diverges from it.

hard rule: **no llms and no heuristics in the mechanism.** it has to be deterministic and still do better than guessing.

what came before this doc: `docs/design/ast-compressibility-study.md` (the measurements), the `normalize-mdl-*` crates (the counting, built), and the decision-stream essay in `github-io/docs/decision-stream.md` (the word "codebook").

## 0. what "heuristic" means

a heuristic is a rule that says "probably" and gives you nothing to check. `bits > 12 → bad` is deterministic and still a heuristic: the 12 is a guess. "these two are the same under this way of looking at them" is not a heuristic: you can check it.

things that only *propose* (an llm, a ranking, a fuzzy match) are fine as long as nothing is accepted on their say-so.

transformations are fine. any way of looking at the code is a lens: bytes, tokens, the tree, a control-flow graph, a map that sends a switch and a chain of `k === literal` tests to one dispatch table, anything. the only rule for a lens: it is declared, it is one among many, none is privileged, and it surfaces candidates. what is banned is using a lens to certify that two things are the same, or to rewrite code on its strength alone. where a lens's knowledge came from doesn't matter.

## 1. the mechanism

pick a way to look at the code: bytes, tokens, the tree, names, comment presence, file layout, the control-flow graph's shape, a transformation that sends several shapes to one form, the bag of identifiers and literals a span uses. more than one is fine; each sees different things, and keys can be combined (control shape plus the values used plus the enclosing function puts a switch and its matching chain in one bucket and little else).

what counts as "a place" comes from that pick. under the tree it's this kind of node under that parent; under tokens it's this token after those tokens; under names it's this word in that slot. pick differently and the places change: tree-sitter makes a braced `if` and a bare `if` two choices at one place, another grammar would make them two unrelated things. nothing makes one grouping the right one. so say which you used, use more than one, and where they disagree, that's a finding too.

count what's there. for each place, count which choices were made and how often. a site's cost is `-log₂ p(choice | place)`, counted from the corpus itself. the corpus is its own spec; there is no outside ground truth.

report it: per place, the distribution of choices and the sites of each minority choice, with the numbers. that's the output. things that match are repeats; things that differ at the same place are variation; things that match nothing are rare. what to do about any of it is the reader's.

one pass, linear. no threshold anywhere; the numbers are the report.

the model is a model. pick one (parent kind as the place is what exists), use it. where two models disagree about a borderline entry, leave it alone.

the control-flow lens is the one that turns cross-shape choices into same-place counts: the place is "this control shape" (a three-way dispatch), the choices are the surface forms that produce it (switch, chain, nested ternary), and the report is their distribution. under the tree lens those were two unrelated numbers.

**what it cannot do.** it can show you two things that share a shape, or share content and position. whether they do the same job is yours, and often they don't: a switch and an if-chain are not the same thing. it never knows that two things mean the same, and it never fixes anything on the strength of a lens. two things that look different under every lens you use are invisible to it, and every lens has things it erases.

## 2. the two problems are one thing at two times

validation asks: what in the codebase explains this site? surfacing asks: what in the codebase already does what i'm about to write? same data, opposite directions. type checking versus hoogle.

surfacing is validation done before writing. if a writer asks first, the duplicate is never written and there is nothing to reject later. that is why strictness doesn't have to mean friction: friction comes from rejecting finished work, not from being strict.

surfacing today, with the index normalize has: look up existing names by their first token (`parse…`) and by signature. no vocabulary machinery needed for that.

## 3. what you can build on top (all optional)

the counting says what's usual at a place. it does not say a rewrite is safe at a site, and it does not say a program is right. fixing needs a proof the rewrite is legal there. correctness needs contracts. those are the layers below.

**enforce.** turn a count into a rule: "this place uses form A." then new code is checked against it. a site that doesn't match is either fixed, or kept with a note saying why (a record: what, why, when this stops applying). notes are the meter: many notes means the rules are incomplete. records that just say "because" a hundred times don't compress, so they don't game anything.

**style versus not.** if the forms at a place all mean the same thing (proven by a rewrite with its side conditions, e.g. `??` and `||` only when the left side can't be a falsy non-null value), use the most common one and fix the rest; switch forms only when it saves more than the rewrite costs; keep both on a tie. if they don't provably mean the same thing, the corpus can't tell a convention from a widespread mistake; a person says which, once.

**correctness.** a contract is what a declaration promises: the signature (types), effects, and value-level facts (pre/post conditions). types are checked by the language's checker. effects and values need a checker that exists per language in research tools only; until then a declared contract is recorded as unchecked and counted. never put a contract in a comment; declare it, structured, and render the comment from it.

**top-down.** commit only to what's forced (one admissible option given what's above); defer the rest as a hole with a contract (an empty struct is a deferred type); fill holes later. every level is checkable on its own. the parent is verified against the children's contracts before they exist.

**naming.** names are verb+object (functions), noun (types), is/has+adjective (predicates), per project. words carry contracts (`is_` returns bool, `try_` returns Result). two words with the same contract are one word. induce the vocabulary from the corpus; new words are added when a name has a token the vocabulary lacks.

**editing.** the edit primitives are assert a fact, retract a fact; complete for any finite structure. named operations (rename, extract function, add parameter) are compositions that keep references intact; `normalize-refactor` has these. raw text edits are parsed and matched to operations; what doesn't match is counted.

**comments.** a comment may render what a thing is for (its name's concept, or a note's why), what it promises (its contract), or point somewhere. a comment that narrates the body, or restates the signature, or restates another symbol's body, says nothing the code doesn't. what the tool can check: a reference that doesn't resolve, and a comment with no name, note, or contract behind it; both are flagged. whether a sentence restates the code is the reader's call. the only authored prose is a note's "why."

**writing through the tool.** an agent asks "does this exist" before declaring, declares with holes, fills them with operations. the agent proposes; the checks accept or reject; nothing is taken on its word. that is how an llm-driven workflow and a no-llm mechanism coexist.

## 4. what it is general over

anything you can parse into a tree of facts: code, config, filesystem layout, docs, schemas. each loses layers it doesn't have: no types means no type contracts; no lexical names means no naming; a macro or template layer means the tree isn't the program; a domain with no objective "wrong" (prose quality, design) gets consistency and nothing about correctness. a new project with no corpus imports another project's counts and rules.

## 5. limits

- **that two things mean the same** is never known. a lens can put them in one bucket; only a person or a checker can say they're the same, and a checker beyond types doesn't exist yet.
- **which of two equivalent forms is right** has no answer; consistency is the whole requirement.
- **which form is right when they aren't equivalent** is the want; a person decides.
- **what a spec means to say** can't be checked against anything; the spec is what it is. shrink what a person has to certify by forcing more; never zero.
- **every way of looking at code is a choice**; none is the right one. use several; disagreements between them are findings too.
- **a program is its behaviour.** everything else (names, shapes, decomposition, notes) is implementation and can vary. the ideal description is the behaviour and nothing more; no tool can know how far it is from that.

## 6. numbers

fractal (504 ts files): `export function` 627 vs `export const … = () =>` 29; `??` 714 vs `||` 40; `for … of` 526 vs `.forEach` 40; `switch` 52 vs chain-shaped `else if (x === …)` arms 97. real minority forms at every place checked, in a well-kept corpus.

dx.ts (181 lines, half comments): structure is ordinary (one rare construct, a return-ternary with zero corpus hits; ten unrolled identical guard lines); all three exported function names have a first token no other export uses; two defaults hidden in bodies; one comment reference that doesn't resolve (`opts.fallback`, the type has only `idParam`); one comment claim the body contradicts ("wires the rest for you"); and nearly all of the ninety comment lines restate the code or another symbol. this matches the study, which found dx.ts anomalous in names (5.5×) and comments (6.7×), not structure (1.6×).

per file, almost any file written without looking at the counts first gets flagged somewhere, because a file with a few percent of flagged sites has at least one. per site, a few percent. written through the tool, zero.

## 7. what exists

built: the counting (`normalize-mdl-core`, `-ast`, `-fs`; library and examples, no cli), exact clone detection (`analyze duplicate-*`), 94 builtin rules (about one with a fix), `normalize-refactor` recipes with `.refactor.scm` for nineteen languages, `normalize-cfg` (blocks and typed edges per function) for sixty-four, `normalize-ratchet` (counts), lsp/http/mcp, the daemon, `normalize init`.

missing: the per-place report and a cli for it; anonymous tokens, identifiers, and tree-sitter field names as streams (the encoders record node kind only today, and that is where most of the real variation lives); a canonical shape hash over the cfg and cfgs cut per statement rather than per function; the identifier/literal bucket and the switch-and-chain map; exposing `type_refs` to rules; the operation-matching for raw edits; a checker beyond types (per language, research-grade).

install path: `cargo install normalize` or `install.sh`, `normalize init`, findings on the first run with nothing configured.
