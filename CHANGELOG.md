# Changelog

All notable user-facing changes to the Normalize CLI are documented here.

Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- **`normalize variation [path] [--source NAME] [--facts FILE] [--top N] [--sites N] [--forms N] [--by total|average]`** —
  counts which values appear in each group of some data and reports every group's
  distribution with the sites of each minority value, costed at `-log2` of its share. The
  counting (`normalize_surprisal::report`) takes `(key, value, site)` observations from
  anywhere: `--facts` reads them as JSONL, and five bundled sources produce them from a
  path (`position`, `tokens`, `names`, `shapes` over source code; `layout` over
  directories). None is privileged; all run by default, each section is labelled. No
  threshold anywhere; the flags only change the display. See
  `docs/design/strict-validation-and-context-surfacing.md`.

### Changed

- **`normalize-mdl-core` is now `normalize-surprisal`**, because what it computes is
  surprisal (`-log2` of a value's share of its group under the corpus's own frequencies),
  not minimum description length: nothing in it compares models or charges a model term.
  `normalize-mdl-ast` and `normalize-mdl-fs` are gone; their readings live in the new
  `normalize-observations` crate (code position/tokens/names/shapes, directory layout) as
  plain functions feeding the counting, `shapes` now reuses `normalize-code-similarity`'s
  hashing, and their ranking examples are superseded by the report. `normalize variation`
  itself is wiring only.

- **`normalize sessions blame`** — traces a file's line provenance through AI/coding
  sessions, not just commits. An analog of `git blame` that goes one hop further: for
  each blamed commit, it attempts to identify which session's `Edit`/`Write` tool call
  actually produced that content, by matching the tool call's recorded `old_string`/
  `new_string` against the commit's actual change to the file — content matching, not
  timestamp proximity. Reports each chunk of lines as matched (with session ID, agent,
  and tool), ambiguous (multiple candidates, listed rather than guessed between), or
  unattributed (no session correlation found), since a single commit routinely bundles
  edits from multiple sessions or from a session plus manual touch-ups. See
  `docs/cli/sessions.md` and TODO.md's "sessions blame" entry for the full algorithm and
  its known limitations.
- **Known-broken-grammar visibility for Zsh.** `normalize_languages::known_broken_grammar`
  is a new `grammar name -> reason` registry flagging grammars that load and compile
  queries fine but produce unreliable parses of real source. Zsh is the first (and so
  far only) entry: the vendored `arborium-zsh` grammar ships `"externals": []` and no
  `scanner.c`, so real zsh source parses into error-laden trees instead of proper
  `command`/`if_statement`/etc. nodes — a packaging defect in `bearcove/arborium` (filed
  at https://github.com/bearcove/arborium/issues/213), not fixable in this repo (see
  TODO.md for the full investigation). This is now surfaced instead of silently returning empty results:
  `normalize grammars list` shows a "Known issues" section (and a `known_issue` field
  on each JSON entry); symbol/import/call/complexity extraction (`view`, `structure
  rebuild`, `analyze`, etc.) prints a one-time-per-process stderr warning; `normalize cfg`
  returns a clear error instead of a garbage CFG; `normalize syntax ast` warns before
  showing the (genuinely broken) tree. All five `zsh.*.scm` query files now carry a
  header documenting the same.
- **Language-detection disambiguation for ambiguous extensions.** Five extensions are
  registered by two languages each — `.m` (MATLAB/Objective-C), `.pl` (Perl/Prolog),
  `.s`/`.S`/`.asm` (GNU-asm/x86asm), and `.conf` (INI/Nginx) — and previously resolved
  silently to whichever language happened to register last (`support_for_path` still does,
  unchanged, for backward compatibility). `normalize_languages::resolve_language` now
  layers: explicit language name → `.normalize/config.toml` `[languages]` glob overrides
  (`"*.m" = "matlab"`) → content sniffing (shebang line, then weighted keyword heuristics)
  → the documented deterministic fallback, printed via `tracing::info!` whenever the
  extension was actually ambiguous (`"resolved .m to matlab via --lang"`, `"... via
  .normalize/config.toml [languages] override"`, `"... via shebang"`, `"... via content
  heuristics"`, or `"...: ambiguous with objc, no override configured, defaulting per
  registration order"`). Genuinely inconclusive content (e.g. a near-empty file) is never
  silently guessed — the resolver falls back to the documented default and reports every
  candidate that was in contention. `normalize syntax ast` gained a `--lang <name>` flag as
  the first concrete integration point; other single-file commands still resolve via the
  unchanged `support_for_path`/`support_for_extension` and are candidates for the same
  `--lang` treatment as follow-up work (see TODO.md).
- **Dev-workflow warning for stale `~/.config/normalize/grammars/`.** When
  `NORMALIZE_GRAMMAR_PATH` is unset and a `./target/grammars/` directory exists (i.e. a
  workspace checkout where `cargo xtask build-grammars` was run) with `.so`/`.dylib`/`.dll`
  files newer than the ones actually loaded from the config dir, the CLI now prints a
  one-line stderr warning naming the stale grammars and the remediation
  (`NORMALIZE_GRAMMAR_PATH=target/grammars` or `normalize grammars install --force`).
  Previously a locally rebuilt grammar could silently sit unused behind a stale installed
  copy with no signal. No-op for installed end-user binaries (no `target/grammars` next to
  their cwd).

- **`normalize alias save <name>` writes the previous command as a named alias.**
  Every invocation now records its argv to `.normalize/.last-command`; `alias save`
  reads that state (or an explicit `--command` override), infers the syntax with the
  same heuristic used elsewhere, and writes `[aliases.<name>]` into the project's
  `.normalize/config.toml` — creating the file if needed and preserving all existing
  content. Prompts for an optional description on a TTY (`--description` on non-TTY);
  refuses to overwrite an existing alias without `--force`.
- **Unified alias system with `@` sigil command aliases.** Aliases now support four syntax
  types (`command`, `glob`, `sql`, `path`) via `@property`-style declarations in
  `[aliases]` config sections. Command aliases expand `normalize @vocabulary` into full
  commands (e.g. `structure query "SELECT ..."`). Built-in command aliases: `@vocabulary`,
  `@stable-core`, `@unstable-core`. The `syntax` field is optional with heuristic inference
  (warns when omitted). Bare string values (`name = "pattern"`) and legacy array format
  (`name = ["glob"]`) both supported for backward compatibility.
- **Top-level `normalize aliases` command** lists all registered aliases (built-in and
  configured) with syntax, value, description, and status. Supports `--syntax` filter
  and `--root` override.
- **Ancestor-directory-walking config resolution for aliases.** The `[aliases]` section
  is loaded hierarchically: inner `.normalize/config.toml` overrides outer, up to git root,
  with global config as the outermost layer.
- **Command alias validation against the real CLI tree.** At config load time, command-syntax
  aliases are validated against the full clap `Command` tree — unknown subcommands and
  invalid flags are caught early with warnings.
- **`cargo-bloat` available in dev shell.** Added `cargo-bloat` to `flake.nix` dev shell
  packages for per-crate binary size attribution (`cargo bloat --crates --bin normalize`).

### Fixed (internal)

- **Extraction cache didn't invalidate on Rust-side per-language extraction changes** —
  the third and last hole in the CA-cache's invalidation contract (after `.scm` query
  content and grammar `.so` version, fixed earlier). Editing `build_signature`,
  `node_name`, `extract_imports`, etc. in `crates/normalize-languages/src/<lang>.rs`
  changed extraction output without invalidating any cached entry; the only recourse was
  a human manually bumping a version constant, which is what actually happened for the
  groovy `build_signature` fix (`fc5155a5`) and is exactly the "human must remember"
  failure mode the other two fixes deliberately avoided. `crates/normalize-languages/
  build.rs` now computes a per-grammar `lang_source_fingerprint`: a hash of that
  language's own module file combined with a hash of every module in the crate not
  gated behind a `lang-*` Cargo feature (so a change to a shared trait default like
  `Language::build_signature`'s base implementation invalidates every language relying
  on it, not just the one language whose file happened to change) — folded into the same
  cache-key suffix as the existing query and grammar-version fingerprints. See TODO.md's
  "CA-cache key now folds in per-language Rust-side extraction source" entry for why
  per-language granularity is sound here (and why a fully general `use`-import
  reachability analysis was rejected as unreliable instead).
- **Clojure import extraction silently dropped every `:as` alias.** `clojure.imports.scm`'s
  duplicate-matching (a "with alias" and a "without alias" pattern both matching the same
  aliased `[ns :as alias]` vector, since the grammar has no way to express "no `:as` follows"
  as a pure structural anchor without also breaking `:refer` extraction) meant two matches
  fired per aliased import; the generic dedup in `normalize-facts::symbols` (keyed on
  module/name/line, not alias) always kept whichever duplicate tree-sitter enumerated first —
  which was the alias-less one, discarding the alias every time. Fixed generically in
  `collect_imports_with_compiled_query`'s dedup: when merging duplicate matches for the same
  import, now also fills in `alias` from any duplicate that captured one, not just
  `is_reexport`. This unmasked three further stale `extract_fixtures` expectations recorded
  before their respective languages' 2026-08-14 query-completeness sweeps landed (`hcl` went
  from 0 symbols to full block/attribute extraction after `node_name` stopped returning `None`
  for every HCL node; `objc` function names changed from including the full C parameter-list
  signature to bare names, consistent with every other C-family fixture, once `@definition
  .function` started anchoring on `function_declarator` instead of `function_definition`; `prolog`
  stopped reporting every `use_module`/`initialization` directive as a bogus `Module` symbol
  once the query was restricted to actual `:- module(...)` directives) — all three verified
  against real parse output before accepting.
- **`jinja2_cfg::test_jinja2_loop` snapshot was stale.** `jinja2.cfg.scm`'s `for_statement`
  pattern previously captured `@cfg.loop.condition` twice by accident and never captured
  `@cfg.loop.body` at all (fixed in the 2026-08-14 Jinja2 query-completeness sweep), so the
  CFG builder had no body boundary to work from — `LoopBody` wrongly swallowed the `endfor`
  line, and the `LoopHead` → `LoopExit` false-branch edge was never emitted (leaving
  `LoopExit` an orphaned node in the rendered graph). The recorded snapshot predated that
  query fix. New output correctly emits `true`/`false`-labeled edges from `LoopHead` to
  `LoopBody`/`LoopExit`, matching the already-verified `typescript_cfg` loop shape (`go_cfg`'s
  recorded loop snapshot had the same unlabeled-edge/orphaned-`LoopExit` shape — since fixed,
  see below).
- **`.git/hooks/pre-commit`/`pre-push` were stale copies, not live hooks.** They were
  refreshed only by `flake.nix`'s devShell `shellHook`, so editing `scripts/pre-commit`
  or `scripts/pre-push` had no effect until the next `nix develop`. The installed hook
  is now a thin shim that `exec`s the tracked script by path; the shim's own content
  never changes, so an edit to the tracked script takes effect on the very next
  commit/push. Also collapsed the `.calls.scm` capture-name allowlist that `scripts/
  pre-commit` had duplicated from `scripts/validate-calls-scm.sh` (6eedcbbb had to fix
  the same bug in both copies) — `validate-calls-scm.sh` gained `--files <path>...` and
  is now the single source of truth.

### Fixed

- **Session files with a metadata preamble (`ai-title`, `agent-name`, `agent-setting`,
  `mode`, `permission-mode`, `atis-latch`, `bridge-session`) were silently dropped from
  `normalize sessions` output.** `ClaudeCodeFormat::detect` (`crates/
  normalize-chat-sessions/src/formats/claude_code.rs`) only peeked the first 5 lines of a
  session file looking for a `user`/`assistant`/`summary`/`file-history-snapshot` record;
  newer sessions write a preamble of one or more metadata records before the first
  message record, pushing it past the peek window and making the whole file "Unknown log
  format". `detect` now scans up to 64 lines and also recognizes the preamble record
  types directly. Separately, `sessions messages`, `sessions list`, and `sessions
  ngrams` (and, on audit, `cost`, `blame`, `heatmap`, `parallelization`, `patterns`, and
  `subagents`) dropped any file that still failed to parse with zero indication — a
  quiet day and a parser failure looked identical in the output. All nine now count and
  report unparseable files via a shared `UnparseableFiles` field/notice instead of
  swallowing them.
- **`normalize view` showed an annotated Groovy class/method's signature as just
  its leading annotation** (e.g. `@Immutable class Point { ... }` rendered as
  `@Immutable: L17-26`, with `Point` never appearing). Root cause was in the
  shared `Language::build_signature` default (`crates/normalize-languages/src/
  traits.rs`), which takes the definition node's first source line verbatim;
  Groovy models a leading `annotation` as a child of the definition node itself
  (unlike every other language checked — Java, Python, TypeScript, C#, Rust all
  compute their signature from the extracted name rather than raw first-line
  text), so the unadjusted first line was the annotation, not the declaration.
  Groovy's symbol *name* was always correct (`node_name` uses the `name`/
  `function` field, unaffected) — only the displayed signature was wrong.
  Fixed with a Groovy-specific `build_signature` override that skips leading
  `annotation` children before taking the first line. Also bumped the
  persistent symbol-cache version (`normalize-facts`' `extract.rs`) since this
  is a per-language Rust logic change the cache's query-fingerprint doesn't
  cover — without the bump, machines with a populated cache would keep serving
  the old wrong signature until the entry naturally aged out.
- **Common Lisp complexity/nesting metrics counted every parenthesized expression.**
  `commonlisp.complexity.scm` was a bare `(list_lit) @complexity` / `(list_lit)
  @nesting` — since every Common Lisp form (call, data literal, control flow) is a
  `list_lit` node, a zero-branch function like `(defun add (a b) (+ a b))` scored
  non-zero complexity, the same defect previously found and fixed in
  `elisp.complexity.scm`/`scheme.complexity.scm`. Now discriminates on the leading
  symbol via `#match?`/`#eq?` (if/when/unless/cond/case/ecase/ccase/typecase/
  etypecase/ctypecase/do/do*/dolist/dotimes/handler-case/handler-bind/ignore-errors/
  restart-case/unwind-protect/with-simple-restart/and/or), plus a dedicated
  `(loop_macro) @complexity`/`@nesting` pattern for CL's `loop` macro, which parses
  as its own grammar node rather than a `list_lit`-headed form like everything else.
- **Common Lisp `loop` never appeared in CFGs.** `commonlisp.cfg.scm`'s loop pattern
  matched `list_lit`-headed forms via `#match? "^(do|do\\*|dolist|dotimes|loop)$"`,
  but CL's `loop` macro parses as its own dedicated `loop_macro` grammar node, never
  as a `list_lit` — confirmed via `normalize syntax query` against a real `loop`
  form, which matched zero nodes under the old pattern. `loop` forms produced no CFG
  loop node at all. Fixed by adding a dedicated `(loop_macro) @cfg.loop` pattern
  (same fix already applied to `commonlisp.complexity.scm`) and removing the dead
  `loop` alternative from the `list_lit` regex. `loop_macro` has no single boolean
  condition to expose as `@cfg.loop.condition`, so it renders with the same
  unconditional-loop shape the builder already uses for Rust's `loop` (head falls
  through to body; exit only reachable via a break-like exit) — verified against
  `dolist`'s pre-existing conditional-loop shape and TypeScript's labeled-edge loop
  snapshot as references for what each shape should look like.
- **`go_cfg`'s loop snapshot had an orphaned `LoopExit` with no labeled edges from
  `LoopHead`.** `go.cfg.scm`'s `for_statement` pattern captured `@cfg.loop.body` but
  never `@cfg.loop.condition`, so the CFG builder treated every Go `for` (range,
  condition-only, three-clause) as unconditional — `LoopHead` fell straight through
  to `LoopBody` with no `true`/`false` edges, and `LoopExit` was reachable only via
  `break`. Same class of bug as the `jinja2_cfg` snapshot fix above, flagged there as
  an open follow-up. Go's `for_statement` has no `condition:` field (unlike
  TypeScript/JS); its shape instead varies by which node — `for_clause`,
  `range_clause`, a plain boolean expression, or nothing — precedes the `block`. Two
  mutually-exclusive patterns now capture `@cfg.loop.condition` for the first three
  forms and leave it absent only for bare `for { }`, producing the same labeled-edge
  shape as every other language's loop snapshot.
- **Gleam pipe-target calls (`x |> f`, `x |> module.func`) were entirely absent
  from call extraction.** Applying the query-testing methodology to
  `gleam.calls.scm` found the query only matched `function_call` nodes; the
  pipe operator's right-hand side, when written point-free (no call parens —
  idiomatic Gleam pipeline style, e.g. `values |> list.map(double)` immediately
  followed by `|> double`), parses as `binary_expression(operator: "|>",
  right: identifier)` or `binary_expression(operator: "|>", right:
  field_access)` with no wrapping `function_call` node at all — verified via
  `normalize syntax ast`. Both bare-identifier and qualified point-free pipe
  targets are now captured. Also fixed: `gleam.imports.scm` never captured
  `unqualified_import`'s own `alias:` field (`Some as MySome`, `type Request
  as HttpRequest` — common in real Gleam; the wisp.gleam sample's own imports
  use this form), only the whole-module `import ... as alias` form;
  `gleam.tags.scm` never captured `external_function` (the legacy `external
  fn` FFI-binding node, a distinct node type from `function`) as a
  `@definition.function`, and only handled the `type_identifier` variant of
  `type_name.name`, not the grammar-legal (if semantically invalid)
  `remote_type_identifier` variant; `gleam.decorations.scm` never captured
  `attribute` nodes (`@deprecated(...)`, `@external(...)`, `@target(...)`) —
  Gleam's equivalent of Rust's `#[attr]`/Python's `@decorator`. Added
  `crates/normalize-languages/tests/fixtures/gleam/variants.gleam` and seven
  `gleam_*` completeness/negative tests in `query_fixtures.rs`.

- **KDL tag extraction silently promoted slash-dash-disabled (`/- node`)
  config nodes to real symbols.** Applying the query-testing methodology to
  the newly-authored `kdl.tags.scm` found KDL's "slash-dash" whole-node
  comment syntax (`/- disabled-node "x"` — the entire node is meant to be
  ignored) still parses as a live `node` (not an ERROR, not omitted from the
  tree — verified via `normalize syntax ast`), with only a `node_comment`
  child marking it; the query's unanchored `(node (identifier) @name ...)`
  pattern matched disabled and live nodes identically. Anchoring `.`
  immediately before `(identifier)` excludes the disabled case (a leading
  `node_comment` breaks the anchor) while a second, separately anchored
  `(type) . (identifier)` pair of patterns preserves support for typed node
  names (`(u8)my-node`). Known remaining limitation, documented in the `.scm`
  file: nodes nested inside a slash-dashed *container* are not themselves
  excluded, since the query-predicate engine has no ancestor-check predicate
  to express "an ancestor carries a node_comment". Added
  `crates/normalize-languages/tests/fixtures/kdl/{sample,variants}.kdl` and
  three `kdl_tags_*` tests in `query_fixtures.rs` covering real-world shape,
  the quoted/typed-name completeness matrix, and the slash-dash negative
  case.

- **AsciiDoc `include::` import extraction was broken for every form.** Applying the
  query-testing methodology to `asciidoc.imports.scm` found the query required a
  `block_macro_attr` child to match at all, so the common bare form
  `include::path/to/file.adoc[]` (no bracketed attributes) produced zero captures.
  When attributes were present (`include::file.adoc[lines=1..10]`), the query captured
  `block_macro_attr`'s text — the attribute list itself (e.g. `"lines=1..10"`) — as
  `@import.path`, instead of the actual file path. The path lives in the `target` node,
  a required, always-present child of `block_macro` per `node-types.json`, independent
  of whether any attributes follow; verified via `normalize syntax ast`/`normalize
  syntax query`. Added `crates/normalize-languages/tests/fixtures/asciidoc/{sample,
  variants}.adoc` and three `asciidoc_imports_*` tests in `query_fixtures.rs` covering
  the completeness matrix (bare/single-attr/multi-attr/relative/`{docdir}`-prefixed/
  nested paths) and negative cases (`image::`, prose mentioning `include::`).

- **HTML import extraction silently dropped every unquoted `src`/`href` and all `<img
  src>` references.** Applying the query-testing methodology to `html.imports.scm`
  found that the query only matched the `quoted_attribute_value` node kind; unquoted
  attribute values (`<script src=app.js>`, `<link href=styles.css>` — legal HTML5,
  verified via `normalize syntax query`) parse as the distinct `attribute_value` node
  kind and were never matched at all. `<img src="...">` — a reference-bearing attribute
  as common as `<link href>`/`<script src>` — had no query pattern whatsoever. Also
  fixed: tag/attribute name matching used `#eq?` (case-sensitive), so `<LINK HREF=...>`/
  `<IMG SRC=...>` (legal per HTML's case-insensitive tag/attribute names, confirmed the
  grammar preserves source casing verbatim) silently produced no import. All three now
  use `#match? "(?i)..."` and match both attribute-value node kinds. Added
  `crates/normalize-languages/tests/fixtures/html/{sample,variants}.html` and six
  `html_*` tests in `query_fixtures.rs` covering the completeness matrix and negative
  cases (inline scripts, href/src-less tags, and `<a href>`/`<iframe src>` which remain
  intentionally out of scope for this query).
- **CSS symbol extraction had zero representation for @font-face, @layer,
  @property, @container, @page, and @scope.** Applying the query-testing
  methodology to `css.{tags,imports}.scm`/`css.rs` found that
  arborium-css 2.17.0's grammar declares no `fields` at all (unlike
  field-based grammars such as Rust/C#/SQL), so completeness meant
  auditing every distinct at-rule node type instead of field variants.
  @font-face, @layer, @property, @container, and @page all parse as the
  same generic `at_rule` node (an `at_keyword` child plus an optional
  `block`, with no syntactic way to distinguish them) — none were matched
  by any query, so a CSS file's `@font-face` blocks, layer declarations,
  custom-property registrations, container queries, and page rules never
  appeared as symbols at all. `@scope (...) to (...) { ... }` (CSS
  Scoping) has its own dedicated `scope_statement` node type and was
  likewise entirely uncaptured. Both are now handled: `css.tags.scm` gained
  a generic `(at_rule) @definition.module` pattern plus
  `(scope_statement) @definition.module`, and `css.rs` gained matching
  `node_name`/`build_signature`/`container_body`/`refine_kind` support
  (including correctly omitting the ` { … }` signature suffix for the
  blockless statement form of `at_rule`, e.g. `@layer a, b, c;`). Also
  fixed a related, previously-existing bug in `css.rs`'s declaration
  `build_signature`: multi-token shorthand values (`margin: 0 auto;`,
  `font-weight: 400 700;`, comma-separated `src: url(...) format(...),
  url(...) format(...);`) were silently truncated to their first token
  only — confirmed via `normalize view` on real declarations. Documented
  (not fixed, since the grammar genuinely cannot parse them): CSS Cascade
  Layers'/conditional imports' `layer(name)`/`supports(...)` conditions on
  `@import`, named `@container name (...)` queries, and `@page :first`
  page-selector pseudo-classes all produce ERROR nodes in arborium-css
  2.17.0. Added `crates/normalize-languages/tests/fixtures/css/variants.css`
  (completeness matrix + negative cases) and extended `sample.css` with
  real-world idioms (attribute/pseudo selectors, combinators, CSS Nesting
  `&`, @font-face, @layer, @container); new `css_*_completeness_*`/
  `css_*_negative_*` tests in `query_fixtures.rs` assert capture kind (not
  just text) and exact counts.
- **Lua call/definition extraction missed several grammar-legal callee/target
  variants.** Applying the query-testing methodology to `lua.{tags,calls}.scm`
  (verified against arborium-lua 2.17.0's node-types.json and real parse output)
  found: `function_call.name` allows `bracket_index_expression` (dispatch-table
  calls like `handlers["key"]()`, a common Lua idiom), `parenthesized_expression`
  (IIFE-style `(f)()`), and `function_call` (chained/curried calls like
  `get_fn()()`) in addition to the three variants `lua.calls.scm` already
  handled — none were matched, so calls through dispatch tables and IIFEs were
  silently dropped from the call graph. Separately, the assignment-based
  function-definition pattern in `lua.tags.scm` (`x = function() ... end`) only
  handled a `dot_index_expression` target (`Table.method = function() end`); the
  far more common bare-identifier target (`local f = function() end`/`f =
  function() end`) was silently dropped as a definition entirely. Finally,
  `lua.tags.scm` had no `@reference.call` patterns at all — `lua.calls.scm`
  handled call-site extraction but was never mirrored into tags, the same class
  of gap as bug #5 in `docs/query-testing-methodology.md`'s Rust worked example.
  All three are now fixed, with completeness-matrix and negative-case coverage
  added in `crates/normalize-languages/tests/fixtures/lua/variants.lua`.
- **JSON symbol extraction silently dropped or truncated pairs with unusual string
  keys.** Applying the query-testing methodology to `json.tags.scm`/`json.rs` found
  two real bugs, both verified against real parse output (`normalize syntax ast`):
  empty-string keys (`"": value`) parse as a `string` node with no `string_content`
  child at all (the grammar only emits that child for non-empty runs), which the old
  `(pair key: (string (string_content) @name))` pattern required, silently dropping the
  pair from extraction entirely; and keys containing an escape sequence (`"a\nb"`)
  parse as a `string` node with *multiple* `string_content` children (one literal run
  per side of each `escape_sequence`), which the per-child pattern matched once per
  run — producing duplicate `@definition.var` matches for the same pair and truncating
  the reported name to a single run ("a", never the full "a\nb"). `json.tags.scm` now
  captures the whole `string` key node instead of its `string_content` child, and
  `json.rs`'s `node_name()` derives the name by slicing between the node's own
  start/end quotes rather than depending on child structure — fixing both cases
  uniformly with exactly one match per pair.
- **Content-addressed extraction cache now detects grammar `.so` changes, not just
  `.scm` query changes.** A prior fix (`ecfd1dfa`) folded `.scm` query content into the
  cache key via `query_fingerprint`, but a compiled tree-sitter grammar (`.so`/`.dylib`/
  `.dll`) could still change independently — e.g. a different arborium version producing
  different node types (proven real by the kdl grammar work) — without invalidating any
  cached extraction results. `cargo xtask build-grammars` now embeds each grammar's
  source version directly inside the compiled artifact as an exported
  `normalize_grammar_version` symbol (the arborium crate's semver for arborium-sourced
  grammars, or a content hash for local grammars like jinja2), so the version travels
  with the `.so` itself — no sidecar manifest, no changes needed to the `grammars
  install` tarball format or release CI. `GrammarLoader::grammar_version` reads it via
  the already-`dlopen`'d library, and `normalize-facts::ca_cache::cache_version_suffix`
  folds it into the cache key alongside the query fingerprint. A `.so` with no version
  symbol (a hand-placed third-party grammar, or one built by a release before this
  change) is treated as always-stale — the content-addressed cache is bypassed entirely
  for that grammar (not cached under a version that can't distinguish two different
  builds), with a one-time warning naming the grammar so the resulting cache-miss
  performance hit is never silent.
- **C/C++ header guards no longer reported as symbols.** Today's earlier macro-tags fix
  (`preproc_def`/`preproc_function_def` capture added to `c.tags.scm`/`cpp.tags.scm`) had
  a side effect: a classic header guard (`#ifndef FOO_H` / `#define FOO_H` / `...` /
  `#endif`) got its valueless `#define FOO_H` reported as a `Function`-kind symbol named
  `FOO_H` — pure noise nobody reading `normalize view --types-only` on a header wants.
  Fixed structurally, not by naming convention: a new `preproc_ifdef` pattern in both
  `.tags.scm` files matches a `preproc_def` with no value whose name equals its enclosing
  `#ifndef`/`#ifdef`'s condition (`#eq?` + `!value`), and tags it with a new
  language-agnostic `@_suppress` capture convention — any node so tagged has its
  `@definition.*` capture (from any pattern, in any language's tags query) dropped in
  `collect_symbols_from_tags`. A macro that merely shares its guard's name but carries a
  real value (`#ifndef DEBUG` / `#define DEBUG 1`) is unaffected, since it still has a
  `value` field. Also fixed in passing (uncovered only because this and other stale
  fixtures were masked by fail-fast test ordering): C++ namespace nesting (added earlier
  today) wasn't reflected in the `normalize-facts` end-to-end fixture; Haskell named
  imports (`import Data.Map (empty, insert)`) resolved to `line: 0` and `module: null`
  because the capture pattern never included the enclosing `@import` node, now fixed to
  report the correct line/module; Gleam and Lua `add_numbers` fixtures were stale from
  earlier grammar/query restoration work and are now regenerated to match the (correct)
  current extraction.
- **Elixir query correctness and completeness gaps found applying the
  query-testing methodology (`docs/query-testing-methodology.md`) to
  `elixir.{tags,calls,imports,complexity,types}.scm`.** Cross-referenced
  against arborium-elixir 2.17.0's node-types.json field-by-field and
  verified via `normalize syntax query`/`normalize syntax ast`:
  - **Complexity massively overcounted every function.** The previous
    `elixir.complexity.scm` matched a blanket `(call) @complexity` and
    `(binary_operator) @complexity`, treating literally every function call
    (`IO.puts`, `Enum.reduce`, even `def`/`defmodule` themselves) and every
    arithmetic/comparison operator (`+`, `-`, `==`) as a decision point —
    since Elixir represents control flow as macro calls rather than
    dedicated AST nodes, this made the complexity metric essentially
    meaningless (proportional to how much code a function calls, not how
    much it branches). Rescoped to the specific branching macros
    (if/unless/case/cond/with/for/try/receive), each independent
    `stab_clause` branch arm (so a `case`/`cond` with N arms scores N, not
    1), and only the boolean short-circuit operators (`&&`, `||`, `and`,
    `or`).
  - **Guarded function/macro heads were entirely unmatched by
    `elixir.tags.scm`.** `def name(x) when guard do ... end` puts a
    `binary_operator` (operator `when`) directly under `arguments`, not the
    `call`/`identifier` the four existing def/defp/defmacro/defmacrop
    patterns required — silently dropping every guarded function, one of
    the most common idioms in real Elixir code. Also added `defguard`/
    `defguardp` (structurally identical, always guarded) and `defdelegate`,
    neither previously recognized at all.
  - **Anonymous-function invocation (`fun.(args)`) was unmatched by
    `elixir.calls.scm`.** `dot.right` is optional in this grammar and is
    absent for this form; the existing remote-call pattern required
    `right: (identifier)` and never fires. Also added a best-effort capture
    for dynamic/macro-generated call targets (`unquote(name)(1, 2)` inside a
    `quote` block, where `call.target` is itself a `call`).
  - **Multi-alias form (`alias Foo.{Bar, Baz}`) was unmatched by
    `elixir.imports.scm`.** This extremely common idiom parses as `dot
    right: (tuple (alias) ...)`, not a bare `(alias)` under `arguments`; the
    four existing alias/import/use/require patterns never matched it. Also
    added the dot-qualified single form (`alias __MODULE__.Sub`).
  - Documented (not changed, since it is already the tested contract) that
    `elixir.types.scm`'s `(alias) @type.reference` is intentionally broad —
    Elixir has no separate type namespace from module names, and the query
    engine (`query_predicates.rs`) supports no ancestor-aware predicate that
    would let it scope narrowly to `@spec`/`@type` bodies without also
    dropping legitimate module-as-type references elsewhere.
- **Kotlin query completeness gaps found applying the query-testing methodology
  (`docs/query-testing-methodology.md`) to `kotlin.{tags,calls,imports,types}.scm`.**
  Cross-referenced against arborium-kotlin 2.17.0's node-types.json field-by-field
  and verified via `normalize syntax query`/`normalize syntax ast`:
  - **Implementing an interface without parens (`class Person(...) : Greeter`) —
    by far the most common Kotlin idiom for interface implementation — was
    entirely unmatched** in `kotlin.tags.scm`'s `@reference.class`. Only the
    constructor-call form (`: Base()`, wrapped in `constructor_invocation`) was
    handled; the bare `delegation_specifier -> user_type` form (no invocation)
    was missing a pattern.
  - **`by`-delegation (`class Derived(b: Base) : Base by b`) was also
    unmatched** — the delegate type is nested two levels deep
    (`delegation_specifier -> explicit_delegation -> user_type`), a distinct
    shape from both forms above.
  - **`@Deprecated("...")`/any argument-carrying annotation usage was
    misclassified as a `@reference.class`.** `constructor_invocation` is a
    legal child of both `delegation_specifier` (intended) and `annotation`
    (not intended); the pattern was unconstrained and fired on both.
  - **Secondary-constructor delegation (`this(...)`/`super(...)`) was entirely
    unmatched** in both `kotlin.tags.scm` and `kotlin.calls.scm` —
    `constructor_delegation_call` is a distinct node kind from
    `call_expression`, silently dropping every secondary-constructor
    delegation from call extraction.
  - **Aliased and wildcard imports were double-counted.** `kotlin.imports.scm`'s
    plain-import pattern was unconstrained and additionally matched every
    `import pkg.Class as Alias` and `import pkg.*` statement (same bug class as
    the Java import fix), producing a duplicate `@import` per aliased/wildcard
    import.
  - **A trailing same-line comment after a plain import silently dropped the
    import entirely** once the duplicate-match anchor fix above was applied: a
    `line_comment`/`multiline_comment` immediately following an import
    attaches as a literal trailing child of `import_header` in this grammar,
    and — contrary to tree-sitter's documented anchor behavior for `extra`
    nodes — the trailing `.` anchor does not skip it. Fixed with two explicit
    "identifier, then exactly one comment, then nothing" variants instead of
    an optional-quantified sibling (`(line_comment)? .`, which was tried first
    and silently reintroduced the original duplicate-match bug — a quantified
    sibling combined with a trailing anchor does not constrain matches in this
    query engine the way it does without the `?`).
  - **`kotlin.types.scm`'s `(user_type (type_identifier) @type.reference)`
    pattern was a strict subset of its own blanket `(type_identifier)
    @type.reference` pattern**, producing a literal duplicate `@type.reference`
    capture for every qualified/generic type usage — the common case in real
    Kotlin code (`LinkedList<T>`, `foo.Bar`, any generic container). Removed
    the redundant pattern.
  - **`kotlin.types.scm` had no `@definition.type` patterns at all**
    (class/object/type-alias declarations), unlike the java/go/rust sibling
    convention. Added, matching the existing precedent that a type's own
    declared name legitimately also matches the blanket `@type.reference`
    pattern (same as Rust's struct/enum names).
  Extended `sample.kt` with real-world idioms (sealed classes, interfaces
  implemented without parens, named/unnamed companion objects, secondary
  constructors, extension functions, suspend functions, trailing-lambda
  calls) and added a `variants.kt` completeness-matrix fixture covering every
  node-type variant found, plus a NEGATIVE section (callable references,
  argument-carrying annotations, top-level properties, unnamed companion
  objects — the last two are documented grammar limitations, not bugs).

- **Swift query completeness gaps found applying the query-testing methodology
  (`docs/query-testing-methodology.md`) to
  `swift.{tags,calls,imports,complexity,types}.scm`.** Cross-referenced against
  arborium-swift 2.17.0's node-types.json field-by-field and verified via
  `normalize syntax query`/`normalize syntax ast`:
  - **Every `extension` declaration was completely invisible to tags.** `class`/
    `struct`/`enum`/`actor`/`extension` all share the `class_declaration` node
    type, but `extension`'s target type is wrapped in `user_type` instead of a
    bare `type_identifier` — the exact class of bug the batch-1 Rust sweep found
    for generic/path-qualified `impl` blocks. Since extensions are one of the
    most heavily-used Swift idioms (protocol conformance, computed properties,
    organizing code by feature), this meant no extension ever produced a
    container symbol, and every method/property declared inside one was never
    nested under anything.
  - **Operator-overload function declarations were entirely dropped**
    (`static func == (lhs: Foo, rhs: Foo) -> Bool`, `static func += (...)`,
    custom operators like `+++`) — `function_declaration.name` only matched
    `simple_identifier`, so the near-universal way of implementing
    `Equatable`/`Comparable`/`Hashable`/arithmetic conformance in Swift was
    silently absent from tags. Also documented (not fixed — a real grammar
    quirk, not a query bug): the same `name` field, per `node-types.json`, also
    lists type-expression variants; verified via `normalize syntax query` that
    this is the function's *return type* mistakenly sharing the `name` field —
    a wildcard `name: (_)` pattern would silently capture the return type text
    as the function's name instead.
  - **Member properties (`var`/`let`) were never captured at all.** Fixed by
    restricting `property_declaration` matches to a direct child of
    `class_body`/`enum_class_body` (member position), distinguishing them from
    the same node kind used for local `var`/`let` inside function bodies
    (children of `statements`) — verified this ancestor restriction correctly
    excludes locals with a dedicated negative test. `let`/`var` map to
    `@definition.constant`/`@definition.var` respectively.
  - **Enum cases, protocol requirements, and associated types were never
    captured.** Added `enum_entry` (`@definition.constant`; verified — unlike
    the analogous Go `const_spec` bug — every name in a comma-separated case
    list `case pending, cancelled` IS tagged, no positional workaround needed),
    `protocol_property_declaration`/`protocol_function_declaration`
    (`@definition.var`/`@definition.method`), and `associatedtype_declaration`
    (`@definition.type`) — all distinct node types from their concrete-body
    counterparts, previously entirely absent from `swift.tags.scm`.
  - **Force-unwrap calls (`completion!()`) and generic type-instantiation
    calls (`Array<Int>()`, `Optional<String>(nil)`) were unmatched** in
    `swift.calls.scm`. The former's callee is a `postfix_expression`
    (`target`/`operation: bang`) sitting inside `call_expression`, a distinct
    shape from the plain-identifier and navigation-expression patterns already
    handled. The latter parses as an entirely different node type,
    `constructor_expression` with a `constructed_type: (user_type)` field, not
    `call_expression` at all — the same class of bug as batch 1's Rust
    turbofish-call gap.
  - **`switch` complexity was undercounted for every switch with more than one
    case**, and `guard` (Swift's early-exit branch — an extremely common
    idiom) and short-circuit boolean operators (`&&`/`||`) were entirely
    absent from `swift.complexity.scm`. Added `switch_entry` (one per case,
    matching the convention already used by every other language's
    match/switch construct), `guard_statement`, and
    `conjunction_expression`/`disjunction_expression` (matching Kotlin's
    identical convention for the identically-named node types).
  - Documented (not fixed, since there is no stable callee name to capture):
    immediately-invoked closures (`{ ... }(args)`), curried calls
    (`adder(1)(2)`), and bracket type-literal initializer calls
    (`[Int](repeating:count:)`) remain deliberately excluded from
    `swift.calls.scm`. Also documented: `init`/`deinit` declarations have no
    populated `name`-field child in the real parse tree despite
    `node-types.json` claiming one, and `subscript` declarations are
    genuinely unnamed in Swift — capturing any of the three in
    `swift.tags.scm` without also fixing `Language::node_name` in `swift.rs`
    would produce query matches that silently vanish downstream (no symbol
    emitted), so they are intentionally left uncaptured with the reasoning
    recorded in the query file.
- **PHP query completeness gaps found applying the query-testing methodology
  (`docs/query-testing-methodology.md`) to
  `php.{tags,calls,imports,complexity,types}.scm`.** Cross-referenced against
  arborium-php 2.17.0's node-types.json field-by-field and verified via
  `normalize syntax query`/`normalize syntax ast` (this is a separate, wider
  sweep than the earlier CFG-only remediation of `php.cfg.scm`):
  - **`php.tags.scm` had no `@reference.*` captures at all.** Every function
    call, method call, `new` expression, `extends`, and `implements` was
    entirely invisible to tags — only definitions were ever captured. Added
    `@reference.call` (function/static/instance/nullsafe method calls),
    `@reference.class` (constructor invocation, `extends`), and
    `@reference.implementation` (`implements`), mirroring the coverage
    java.tags.scm/ruby.tags.scm already have for the same construct
    categories.
  - **`require`/`require_once` were entirely unmatched in `php.imports.scm`**
    — a distinct grammar node from `include`/`include_once`, not a variant of
    it. Since `require` is the more common file-inclusion form in real PHP
    (fatals instead of warning on failure), this silently dropped the
    majority of file-inclusion imports in a typical codebase.
  - **Single-segment `use ClassName;` (no namespace separator) was entirely
    unmatched in `php.imports.scm`** — the query only ever matched
    `qualified_name`; a bare `use Exception;`/`use Throwable;` parses as
    `name`. Very common for global/built-in classes.
  - **Grouped `use App\{Foo, Bar};` was entirely unmatched.** Each grouped
    member nests one level deeper (inside `namespace_use_group`) than the
    plain form; tree-sitter query nesting requires a direct-child match, so
    none of the existing direct-child patterns ever matched a grouped
    member.
  - **Trait composition (`use TraitA, TraitB;` inside a class/trait body)
    was entirely unmatched** — a distinct node kind (`use_declaration`) from
    the namespace-import `namespace_use_declaration`. Added to
    `php.imports.scm` (mirroring how `ruby.imports.scm` treats
    `include`/`extend`/`prepend`), not `php.tags.scm`.
  - **Aliased imports were double-counted**: `use X as Y;` produced two
    identical `@import.path` captures (one from the base pattern, one from
    the alias-specific pattern, both unconditionally matching). Fixed with
    tree-sitter's `!field` negation so the base pattern only fires when no
    alias is present.
  - **Union type members were double-counted in `php.types.scm`**: a
    redundant `union_type`-specific pattern duplicated every match the
    already-unanchored `named_type` pattern produced (e.g. `Foo|Bar` yielded
    two captures per member). Removed the redundant pattern.
  - **`named_type`'s `relative_name` variant** (`namespace\LocalType`) was
    unmatched in `php.types.scm`.
  - **Constructor invocation (`new Foo()`) was entirely unmatched in
    `php.calls.scm`** as well as invisible in tags (see above) — not treated
    as a call anywhere. Deliberately kept out of `calls.scm` (matching
    java.calls.scm's precedent that `new` is a class reference, not an
    invocation) but added to `php.tags.scm`'s new `@reference.class`.
  - **Namespaced function calls** (`\Ns\func()`, `Ns\func()`) and several
    computed-callee forms (IIFEs, callable-array syntax, subscript-indexed
    callables, chained call/`new` results) were unmatched in
    `php.calls.scm` — `function_call_expression.function` allows 17 node
    variants; only 2 were handled.
  - **Dynamic static/instance method calls** (`Class::$method()`,
    `$obj->$method()`, `$obj->{$expr}()`) were unmatched in both
    `php.calls.scm` and the new `php.tags.scm` reference patterns —
    `scoped_call_expression`/`member_call_expression`/
    `nullsafe_member_call_expression`'s `name` field allows
    `variable_name`/`dynamic_variable_name`/`expression` in addition to the
    only-handled plain `name`.
  - **PHP 8's `match` expression arms (`match_conditional_expression`) were
    entirely uncounted in `php.complexity.scm`** — the same "distinct node
    type from what the query checks" bug class the CFG remediation found for
    `match_condition_list` nesting. `match_default_expression` is
    deliberately left uncounted, mirroring `switch`'s existing
    `default_statement` exclusion.
  - **Short-circuit boolean operators (`&&`, `||`, `and`, `or`, `xor`) were
    uncounted in `php.complexity.scm`**, unlike the `and`/`or` precedent
    already established for `python.complexity.scm`/`ruby.complexity.scm`.
    Matched via `binary_expression`'s `operator` field (PHP's single generic
    binary-operator node) rather than a dedicated node kind.
- **Scala query completeness gaps found applying the query-testing methodology
  (`docs/query-testing-methodology.md`) to
  `scala.{tags,calls,imports,complexity,types}.scm`.** Cross-referenced against
  arborium-scala 2.17.0's node-types.json field-by-field and verified via
  `normalize syntax query`/`normalize syntax ast`:
  - **Scala 3 `enum` definitions were entirely unmatched** by `scala.tags.scm`
    — `enum Color { case Red, Green, Blue }` produced no symbol at all, despite
    enums being a headline Scala 3 feature that replaces the old
    sealed-trait-ADT pattern. Now tagged as `definition.enum` (a container, so
    methods inside the enum body nest correctly).
  - **Operator-method definitions (`def +(other: Point): Point = ...`) were
    unmatched.** `function_definition.name` allows `operator_identifier` in
    addition to `identifier`; only the latter was handled, silently dropping
    every arithmetic/comparison operator overload on a case class — one of the
    most common reasons to define an operator method in Scala.
  - **`scala.tags.scm` had no `@reference.*` captures at all** (calls, `new`
    instantiation, `extends`/`with` supertypes), unlike the other JVM
    languages already swept (Java, batch 1). Added `@reference.call` (ported
    from `scala.calls.scm`, including the two new call-shape fixes below),
    `@reference.class` for object instantiation (`new Foo()`, `new
    Stack[Int]()`, `new java.util.Date()`, `new java.util.HashMap[String,
    Int]()`), and `@reference.implementation` for `extends`/`with` supertypes.
  - **`with`-mixin traits were invisible to any supertype query.**
    `extends_clause.type` is declared `multiple: true` in node-types.json, but
    in practice only the *first* type after `extends` actually carries the
    `type` field — every subsequent `with X` mixin trait is an unfielded
    direct child. A field-constrained query alone would have silently dropped
    every mixin after the first; fixed by matching unconstrained children,
    which is exactly the "field declared but not populated for every
    occurrence" trap the methodology doc warns about.
  - **Explicit operator-method calls (`obj.+(x)`, `this.n.+(1)`) were
    unmatched** in both `scala.calls.scm` and the new `scala.tags.scm`
    references — `field_expression.field` allows `operator_identifier` in
    addition to `identifier`.
  - **Parenthesized call targets (`(f)(x)`) were unmatched** —
    `call_expression.function` allows `parenthesized_expression` directly
    (mirrors the existing `typescript.calls.scm` treatment of the same shape).
  - **`scala.types.scm` double-counted every qualified type reference.** A
    redundant `(stable_type_identifier (type_identifier))` clause matched the
    same node a plain unconstrained `(type_identifier)` clause already
    covered (tree-sitter queries match nodes anywhere in the tree regardless
    of parent kind), so `java.util.Date` produced two `@type.reference`
    captures for "Date" instead of one. Removed the redundant clause.
  - **`Scala::extract_imports` left raw rename-arrow text in parsed import
    names.** `import scala.util.{Try, Success => S, Failure}` (Scala 2
    `=>` rename) and `import java.util.{List as JList}` (Scala 3 `as`
    rename) — both extremely common idioms for avoiding name clashes — stored
    the literal `"Success => S"` in the parsed `names` list instead of the
    plain name `"Success"`. Now strips the rename suffix from every name, and
    recovers the alias when the braces contain exactly one name (the `Import`
    struct has one whole-statement `alias` field, so per-name aliases in a
    multi-name brace import can't be fully represented). Also fixed brace
    wildcard detection (`{_}`/`{*}`) from a substring `.contains('_')` check
    — which would misfire on any plain snake_case-ish name — to an exact-token
    check.
  - `(enum_definition)` added to `scala.complexity.scm`'s nesting set,
    matching the existing treatment of class/object/trait definitions now
    that enums are extracted as symbols.
- **C# query completeness and correctness gaps found applying the query-testing
  methodology (`docs/query-testing-methodology.md`) to
  `c-sharp.{tags,calls,imports,complexity,types}.scm`.** Cross-referenced against
  arborium-c-sharp 2.17.0's node-types.json field-by-field and verified via
  `normalize syntax query`/`normalize syntax ast`:
  - **`c-sharp.types.scm`'s `@type.reference` matched every identifier in the
    file, not just type positions** — a severe correctness bug, not merely a
    completeness gap. Unlike Java/Rust, this grammar reuses the plain
    `identifier` node for both type and value positions (no distinct
    `type_identifier` kind), so the previous unconstrained `(identifier)
    @type.reference` pattern captured method names, parameter names, and local
    variable names (verified: 103 spurious captures on the pre-existing
    `sample.cs`, including `Push`, `Add`, `item`). Replaced with field-constrained
    patterns for the actual `type`/`returns` positions (variable declarations,
    parameters, method/local-function return types, property types, foreach
    loop variables, catch clauses, casts, `is`/`as` patterns, object creation),
    covering identifier/generic_name/qualified_name leaves plus one level of
    `nullable_type` unwrapping for C# 8+ nullable reference types.
  - **`base_list` (the `class Foo : Base, IBar, IBaz<T>` clause) was entirely
    unhandled in `c-sharp.tags.scm`** — every superclass and every implemented
    interface silently disappeared from tags. Unlike Java/TypeScript, the C#
    grammar has no syntactic extends/implements split (a single undifferentiated
    `base_list`), so — per "be honest about capabilities" — every entry is
    captured uniformly as `@reference.class` rather than fabricating a split the
    CST cannot support. Also added `primary_constructor_base_type` handling
    (`record Person(...) : PersonBase(...)`, a common modern-C# idiom).
  - **`c-sharp.types.scm` had no `@definition.type` at all** (unlike
    `java.types.scm`'s equivalent set) — class/struct/interface/enum/record
    declarations were invisible to type-definition lookups.
  - **Generic and qualified invocation targets unmatched in `c-sharp.calls.scm`
    and `c-sharp.tags.scm`**: unqualified generic calls (`Bar<int>()`),
    qualified generic calls (`list.OfType<T>()`, `Enumerable.Empty<T>()` — a
    near-ubiquitous LINQ idiom), and the entire null-conditional invocation
    chain (`obj?.Method()`, parsed as a distinct `conditional_access_expression`,
    not `member_access_expression`) were all silently dropped.
  - **`base(...)`/`this()` constructor delegation (`constructor_initializer`)
    entirely unmatched** in both `calls.scm` and `tags.scm` — every subclass
    constructor delegating to its base class or a sibling overload disappeared
    from call extraction (the C# analog of Java's `explicit_constructor_invocation`
    gap fixed in batch 1).
  - **Aliased `using` directives produced duplicate/wrong `@import.path`
    captures**: `using Sys = System;` matched both `"Sys"` (the alias) and
    `"System"` (the real path) from the unconstrained plain-path pattern, and
    even after anchoring to the real path, the dedicated alias pattern
    double-fired alongside it — every aliased import produced two `@import`
    records instead of one. Fixed with a trailing `.` anchor plus `!name`
    field negation on the plain-path patterns. Also added previously-missing
    forms: bare generic-type usings (`using static List<int>;`) and bare
    extern-alias-qualified usings (`using global::System;`).
  - **`switch_expression_arm` (the C# 8+ `n switch { 1 => ..., }` expression
    form) was entirely uncounted in `c-sharp.complexity.scm`** — only the
    older statement-form `switch_section` was recognized, despite the
    pre-existing sample fixture already using the expression form.
  Extended `sample.cs` with real-world idioms (LINQ pipelines, async/await,
  records with primary-constructor inheritance, extension methods, nullable
  reference types, base/interface lists, constructor delegation) and added a
  `variants.cs` completeness-matrix fixture. New `csharp_*_completeness_*`/
  `csharp_*_negative_*` tests in `query_fixtures.rs` assert capture kind (not
  just text) via `collect_captures_full`/`collect_tag_pairs`, exact counts, and
  zero false positives — including regression tests for the `@type.reference`
  overmatching bug and the duplicate-`@import.path` bug.
- **Haskell query completeness gaps and extraction bugs found applying the
  query-testing methodology (`docs/query-testing-methodology.md`) to
  `haskell.{tags,calls,imports,complexity,types}.scm`.** Cross-referenced
  against arborium-haskell 2.17.0's node-types.json field-by-field and
  verified via `normalize syntax query`/`normalize syntax ast`/`normalize
  rank complexity`:
  - **Every Haskell function's cyclomatic complexity was inflated, in every
    file, unconditionally.** `haskell.complexity.scm` had `(match) @complexity`,
    but every function equation body (even a zero-branch `f x = x + 1`) and
    every case/lambda_case arm body is wrapped in its own `match` node — so
    the equation-body wrapper itself was miscounted as a decision point.
    Confirmed via `normalize rank complexity`: a trivial one-line function
    reported complexity 2 instead of 1, and a plain 4-arm, no-guard `case`
    reported complexity 7 instead of the correct 5 (base 1 + case 1 + one per
    arm). Fixed by removing `(match) @complexity` and adding `(alternative)
    @complexity` (one decision point per case/lambda_case/lambda_cases arm,
    mirroring `match_arm` in `rust.complexity.scm`).
  - **`multi_way_if`/`lambda_case`/`lambda_cases` (MultiWayIf/LambdaCase
    extensions, in pervasive real-world use) contributed zero complexity**
    regardless of branch count — entirely absent from the query.
  - **Two of Haskell's most common top-level definition shapes were entirely
    absent from tags:** zero-argument/point-free bindings (`main = do ...`,
    `frequencyMap = foldr (...) Map.empty`) use a `bind` node, not
    `function` (which requires ≥1 pattern argument) — `main` itself, and any
    point-free-style definition, never appeared as a symbol.
  - **`where`-bound local helper functions leaked into top-level symbols**
    (confirmed on a `where`-clause fixture: local helpers appeared as
    top-level functions). `function`/`bind` are also the node types used for
    local `let`/`where` bindings; fixed by scoping both tags patterns to
    `(declarations (function|bind ...))` — direct top-level children only.
  - **Multiple `instance` declarations of the same typeclass for different
    types collapsed into one symbol.** `instance.name` holds the *typeclass*
    name (not the instantiated type), so `instance Shape Rectangle` and
    `instance Shape Count` both produced a symbol named "Shape"; a
    kind-unscoped post-processing dedup pass (`dedup_haskell_functions` in
    `haskell.rs`, meant only for multi-equation function collapsing) removed
    every instance after the first with the same class name. Scoped the
    dedup to `Function`/`Method` kinds only.
  - **Custom-operator definitions (`(+++) xs ys = ...`) were unmatched** for
    functions, data types, newtypes, type synonyms, typeclasses, and
    instances alike — all six `name`-field constraints allow `prefix_id` (the
    parenthesized-operator form) in addition to the plain form.
  - **Operator-section-as-prefix-function calls were entirely unmatched in
    `haskell.calls.scm`** — `($) f x`, `(+) 1 2`, `(Prelude.+) 1 2`.
    `apply.function` allows `prefix_id` wrapping a bare or qualified
    operator; `($)` applied directly (e.g. `foldr ($) x fs`) is a pervasive
    point-free idiom. Also added parens-wrapped plain/qualified identifiers
    used as a call target (`(f) 1`, `(Map.lookup) k m`).
  - **Named imports were never extracted at all** — `haskell.imports.scm` had
    no `@import.name` capture whatsoever, silently dropping every name from
    `import Data.List (sort, nub)` and every `hiding (...)` clause.
  - Documented (not fixed) two confirmed-real but vanishingly-rare grammar
    edge cases rather than fabricating error-prone patterns: unparenthesized
    infix type/data declarations (`data a :+: b = ...`) and custom infix
    *type* operators used as a type constructor (`x :: Int :+: String`) — the
    latter would require scoping to type-level `infix` nodes specifically,
    since the same node shape is also used for ordinary value-level operators.

- **Go query completeness gaps found applying the query-testing methodology
  (`docs/query-testing-methodology.md`) to `go.{tags,calls,imports,types}.scm`.**
  Cross-referenced against arborium-go 2.17.0's node-types.json field-by-field
  and verified via `normalize syntax query`/`normalize syntax ast`:
  - **Type aliases (`type MyInt = int`) were entirely unhandled** in both
    `go.tags.scm` and `go.types.scm`. `type_alias` is a distinct grammar node
    from `type_spec` (no `=` in a `type_spec`); only `type_spec` was matched,
    silently dropping every type-alias definition.
  - **Multi-name `const` declarations lost every name after the first**
    (`const (A, B = iota, iota)` — only `A` was found). tree-sitter-go only
    tags the *first* identifier in a comma-separated const_spec name list
    with the `name` field; later names are unfielded children. Fixed by
    matching positionally instead of by field.
  - **Raw-string-literal import paths** (`` import `pkg` ``, grammar-legal
    but rare) were unmatched — only `interpreted_string_literal` paths were
    handled in all four `import_spec` forms (plain/aliased/dot/blank).
  - Documented (not fixed, since there is no stable callee name to
    capture) three `call_expression.function` variants deliberately excluded
    from `go.calls.scm`/`go.tags.scm`'s `@call`/`@reference.call`:
    immediately-invoked closures (`go func(){}()`, `defer func(){}()` — the
    idiomatic Go concurrency pattern), curried calls (`adder(1)(2)`), and
    dispatch-table calls (`funcs[0]()`). Also documented that explicit
    generic-function instantiation calls (`Sum[int](args)`) do not parse as
    `call_expression` at all in this grammar version — a tree-sitter-go
    parsing ambiguity with generic-type conversion, not fixable via query.
- **SQL query completeness gaps found applying the query-testing methodology
  to `sql.{tags,calls,complexity,types}.scm`** (arborium-sql 2.17.0 has no
  separate `imports.scm`/`cfg.scm` for SQL). Cross-referenced against
  node-types.json field-by-field and verified via `normalize syntax
  query`/`normalize syntax ast`:
  - **`CASE ... WHEN ... END` branches contributed zero complexity, ever, in
    any SQL file.** The original `(when_clause) @complexity` was wrong from
    the start: `when_clause` is exclusively the node type for MERGE
    statement's `WHEN MATCHED`/`WHEN NOT MATCHED` clauses — a scalar CASE
    expression's `case` node has no `when_clause` child at all (confirmed via
    real parse). Fixed by matching `keyword_when` directly, which correctly
    counts one branch per WHEN in both CASE expressions and MERGE statements.
  - **`EXTRACT(field FROM source)` (e.g. `EXTRACT(YEAR FROM ordered_at)`)
    produced two spurious function calls instead of one.** `invocation`'s
    `unit` field (the date-part keyword, e.g. `YEAR`) is also an
    unconstrained `object_reference`, and both `sql.calls.scm` and
    `sql.tags.scm`'s `@reference.call` matched it as if it were a second
    function call. Fixed by anchoring to the first child of `invocation`.
  - **`CREATE FUNCTION ... RETURNS <custom_type>` and `CREATE SCHEMA ...
    AUTHORIZATION <role>` each produced a second, spurious definition** — the
    custom return type and the authorization role are both represented as
    unconstrained siblings of the real name (`object_reference`/`identifier`
    respectively) inside `create_function`/`create_schema`, and the
    unanchored queries matched both. Fixed by anchoring each to the position
    immediately after `keyword_function`/`keyword_schema`.
  - **`CREATE TRIGGER`, `CREATE INDEX`, `CREATE SEQUENCE`, and `CREATE
    MATERIALIZED VIEW` were entirely unmatched** in `sql.tags.scm` — no
    definitions were ever produced for any of these common DDL statements.
  - **`sql.tags.scm` had no `@reference.call` at all** — SQL function calls
    never appeared as references in the tags-based symbol view, even though
    `sql.calls.scm` matched them correctly.
  - **Function/procedure parameter types and `DECLARE`d procedural variable
    types were entirely unmatched** in `sql.types.scm` — only column
    definition types were captured. Unlike `column_definition`, neither
    `function_argument` nor `function_declaration` has a `type` field for
    builtin types in this grammar; fixed by enumerating the concrete builtin
    type node kinds directly (an adjacency-based `identifier . type` query
    was tried and rejected: it silently misses unnamed parameters, which are
    grammar-legal, e.g. `CREATE FUNCTION f(INTEGER, TEXT)`).
  - **`CAST(expr AS type)` and `CREATE SEQUENCE ... AS type` target types
    were entirely unmatched** in `sql.types.scm`.
  - **`sql.complexity.scm` had no handling for `UNION`/`INTERSECT`/`EXCEPT`
    set operations, `EXISTS` subquery predicates, or CTE (`WITH`) nesting** —
    all added as `@complexity`/`@nesting` respectively.
  - Documented (not fixed, since the grammar genuinely cannot parse it): a
    *named* `CONSTRAINT fk_name FOREIGN KEY ...` table constraint produces an
    `ERROR` node in arborium-sql 2.17.0 (the unnamed `FOREIGN KEY ...`
    form parses cleanly); PL/pgSQL's `IF ... THEN ... ELSE ... END IF;`
    procedural control flow inside a function body also produces `ERROR`
    nodes (the grammar has no model for it at all — `CASE WHEN` is the
    closest constrained form that parses).
- **`bash.imports.scm` captured every trailing argument of `source file.sh arg1
  arg2` as a spurious `@import.path`**, not just the sourced file — bash passes
  trailing words as positional parameters to the sourced script, a real idiom,
  and the query's `argument:` field constraint matched once per argument since
  `command`'s `argument` field is `multiple`. Fixed with a `.` anchor
  restricting the match to the first argument only (verified via `normalize
  syntax query`: 3 captures for `./utils.sh arg1 arg2` before the fix, 1 after).
- **`bash.complexity.scm` had no handling for `c_style_for_statement`**
  (`for (( i = 0; i < n; i++ ))`) — a structurally distinct node type from the
  word-list `for_statement` the query already covered, so every C-style for
  loop in a Bash script contributed zero complexity/nesting. Affects at least
  4 real loops in this repo's own `.sh` files (`bench.sh`,
  `post-history.sh`, `block-mainsession-exploration.sh`, `agent-id.sh`).
  Also added `ternary_expression` (arithmetic `$(( cond ? a : b ))`) and the
  `&&`/`||` short-circuit operators of `binary_expression`, constrained by
  `operator:` field text — Bash's `binary_expression` node is overloaded for
  every binary operator including plain arithmetic and assignment
  (`+=`, `<`, `==`, ...), so an unconstrained `(binary_expression)
  @complexity` (the pattern other batches used for C-like grammars with a
  dedicated binary-op node) would have wildly overcounted ordinary
  arithmetic-heavy shell scripts; verified via `normalize syntax query` that
  only the `&&`/`||` variants match and plain arithmetic does not.
- **TOML symbol extraction silently dropped every dotted and quoted table/pair
  key.** Applying the query-testing methodology to `toml.tags.scm`/`toml.rs`
  (verified against arborium-toml 2.17.0's node-types.json, which shows no
  named fields at all — the header key of a `table`/`table_array_element`,
  and the key of a `pair`, is whichever of `bare_key`, `quoted_key`, or
  `dotted_key` appears as a direct child) found the query and `node_name()`
  only ever matched `bare_key`. Dotted table headers (`[tool.poetry]`,
  `[workspace.dependencies]`, `[profile.dev.build-override]`) and dotted pair
  keys (`a.b.c = 1`) got no name at all — the same "dotted-key gap class"
  called out for other grammars — and quoted-key headers/pairs (`["quoted
  table"]`, `"quoted key" = 1`) were silently dropped too. This repo's own
  `.toml` files alone contain 40+ dotted table headers and 370+ dotted pair
  keys. Fixed in both `toml.tags.scm` (alternation over all three key kinds)
  and `toml.rs`'s `node_name()`/`build_signature()`. Also removed a dead
  `"array_table"` match arm in `toml.rs` — confirmed via node-types.json that
  arborium-toml 2.17.0 never produces that node kind (`table_array_element`
  is the only `[[...]]` node). Completeness-matrix and negative-case coverage
  added in `crates/normalize-languages/tests/fixtures/toml/variants.toml`.
- **Dockerfile stage aliases and ARG/ENV names had extraction bugs found
  applying the query-testing methodology to `dockerfile.{tags,imports}.scm`
  and `dockerfile.rs`.** Cross-referenced against arborium-dockerfile
  2.17.0's node-types.json field-by-field, verified via `normalize syntax
  query`/`normalize syntax ast`:
  - **`Dockerfile::extract_imports`'s stage-alias extraction was completely
    dead — every `FROM ... AS name` silently lost its alias at the Rust
    trait level.** `extract_stage_name` searched for a child of kind
    `as_instruction` before accepting the following `image_alias`, but `as`
    is a direct field on `from_instruction` and there is no `as_instruction`
    node anywhere in this grammar, so the search condition could never
    become true and the function always returned `None`. Fixed to read the
    `as` field directly.
  - **`dockerfile.tags.scm`'s ARG/ENV name patterns also matched the
    default/value text as a second, spurious symbol.** `(arg_instruction
    (unquoted_string) @name)` and the equivalent `env_pair` pattern were
    unconstrained by field, but `arg_instruction`'s `default` field and
    `env_pair`'s `value` field both allow `unquoted_string` too — so `ARG
    VERSION=1.0` reported both `VERSION` and `1.0` as `@definition.constant`
    symbols, and `ENV KEY1=val1 KEY2=val2` reported `val1`/`val2` alongside
    the real names. Fixed by anchoring both patterns to `name:`.
  - **`dockerfile.imports.scm`'s two FROM patterns double-matched every
    aliased FROM.** The unaliased pattern had no `as:`-absence constraint,
    so it fired alongside the aliased pattern on the same instruction;
    downstream aggregation happened to paper over it by keying on the
    shared `@import` anchor, but it was wasted, confusing work. Consolidated
    to one pattern with an optional `as: (image_alias)?` field.
  - Added `COPY --from=<stage-or-image>` extraction (multi-stage build
    references, by stage name or numeric index) at the `dockerfile.rs`
    trait level — `copy_instruction` has no fields at all in this grammar,
    so the `--from=`/`--chown=`/etc. prefix on each `param` child can only
    be distinguished by text, not by a `.scm` field constraint (documented
    in both `imports.scm` and `dockerfile.rs`). `FROM builder AS test`
    (a stage referencing an earlier stage by name) required no fix — it
    already surfaces identically to an external-image FROM, since the
    grammar itself has no way to tell the two apart.
  Completeness-matrix and negative-case coverage added in
  `crates/normalize-languages/tests/fixtures/dockerfile/variants.dockerfile`.
- **YAML flow-mapping keys (`{key: value}`) were entirely unextracted.** Applying
  the query-testing methodology to `yaml.tags.scm`/`yaml.rs` (cross-referenced
  against arborium-yaml 2.17.0's node-types.json, verified via `normalize syntax
  query`/`normalize syntax ast`) found `flow_pair` — the node type for keys inside
  a flow mapping — had no query pattern at all; only `block_mapping_pair` was
  handled. Real-world density check found 400+ flow_pair keys in this repo's own
  `docs/pnpm-lock.yaml` alone (e.g. `resolution: {integrity: ..., engines:
  ...}`). Separately, double- and single-quoted block-mapping keys (`"key":
  value`, `'key': value`) were also unmatched — the query only handled the
  `plain_scalar` variant of `block_mapping_pair.key`, silently dropping any
  quoted key. Both gaps are now fixed for all three scalar variants (plain,
  double-quoted, single-quoted) on both `block_mapping_pair` and `flow_pair`.
  Also fixed in `yaml.rs`: a block-style key with an inline flow-mapping value
  (`flow_map: {a: 1, b: 2}`) was not recognized as a container, so its nested
  keys became orphaned top-level symbols instead of nesting under `flow_map`;
  `refine_kind`/`container_body` now detect a nested mapping (block or flow)
  through either a `block_node` or `flow_node` value uniformly. Completeness and
  negative-case coverage added in
  `crates/normalize-languages/tests/fixtures/yaml/{sample,variants}.yaml`.
- **Setext-style Markdown headings (`Heading\n===`/`Heading\n---`) were entirely
  unextracted.** Applying the query-testing methodology to `markdown.tags.scm`/
  `markdown.rs` (cross-referenced against arborium-markdown 2.17.0's
  node-types.json, verified via `normalize syntax ast`/`normalize syntax
  query`) found `section.heading_content`-equivalent structure allows both
  `atx_heading` (`# Heading`) and `setext_heading`, but `markdown.tags.scm` only
  matched the former — every setext-style heading (a real-world convention,
  e.g. top-level README/LICENSE titles) silently produced no
  `@definition.heading` at all, and `normalize view` showed no symbol for it.
  Fixing this surfaced a second, structural issue: unlike an ATX heading (which
  this grammar always gives its own dedicated `section`), a setext heading only
  gets its own `section` when it is the first block inside one — anywhere else
  (after prose, or immediately after another setext heading with no body
  between them) it is just another sibling child of whatever `section` is
  already open. Anchoring the new pattern to the enclosing `section` (mirroring
  the ATX pattern) therefore produced wrong, overlapping spans and duplicate
  `@definition.heading` matches on the same `section` node whenever a setext
  heading wasn't first in its section. Fixed by anchoring the setext pattern
  directly to the `setext_heading` node instead, giving every setext heading a
  tight, unique, non-overlapping span regardless of position — an honest
  reflection of what this grammar structurally provides rather than a
  fabricated body region. `markdown.rs`'s `node_name` updated to match (handles
  both a `section`-wrapped ATX/setext heading and a raw `setext_heading` node,
  since consumers like `normalize-ecosystems`'s doc-symbol lookup walk raw
  nodes, not just tag captures). Also confirmed and documented: this grammar
  build has no split inline sub-grammar, so links/images/emphasis/autolinks
  inside heading/paragraph text are opaque byte spans with no distinguishing
  node kind — not a query gap, a real capability boundary. Completeness-matrix
  and negative-case coverage (7-hash non-heading, empty ATX heading, thematic
  breaks vs. setext underlines, headings inside block quotes/list items,
  code-block/table content that merely looks heading-like) added in
  `crates/normalize-languages/tests/fixtures/markdown/variants.md`; sample.md
  extended with task lists, nested lists, a blockquote callout, link/autolink/
  image real-world idioms, and a setext-style "License" section exercising the
  non-first-in-section case.

### Added (internal)

- **OpenCode session source via libsql (Phase 2c).** `normalize-chat-sessions` now ships
  `OpenCodeFormat` under the opt-in `format-opencode` feature flag (NOT included in
  `formats-all` or `default`, because it pulls libsql + tokio). Reads
  `$XDG_DATA_HOME/opencode/opencode.db` (override: `OPENCODE_DB` env var). Detection
  checks SQLite magic bytes and both `session` + `session_message` tables. Discovery
  returns one `SessionRef` per `session` row using `SessionLocation::Database { db_path,
  session_id }` — no message loading at discovery time. Loading queries `session_message`
  ordered by `seq`, reconstructing `Session → Turn → Message → ContentBlock`: user
  messages start new turns, assistant messages map `content[]` items (text → `Text`,
  reasoning → `Thinking`, tool → `ToolUse` + optional `ToolResult`), token usage
  accumulated per turn. Sync-over-async bridge reuses the `block_on` / `spawn_scoped`
  pattern from `normalize-facts/src/ca_cache.rs`.

### Changed

- **Broken `.scm` queries now log loudly instead of silently degrading to "no
  data".** `GrammarLoader::get_compiled_query` previously did
  `tree_sitter::Query::new(...).ok()`, so a query that exists but fails to
  compile (a bug in the `.scm` file — the class of bug behind the 59-query Lua/
  Gleam/R/etc. fix above) looked identical to "this language legitimately has
  no query for this purpose" (e.g. CSS has no `calls.scm`). Both silently
  produced empty results with no diagnostic. `get_compiled_query` now logs a
  `log::error!` the first time a query fails to compile (once per
  grammar/query-type, cached alongside the existing successful-compile cache)
  and records the compile error for introspection via the new
  `GrammarLoader::query_compile_error(grammar, query_type)`. The `Option`
  return type is unchanged — existing callers keep their current fallback
  behavior — but a broken query is no longer invisible. Several call sites
  that previously called `tree_sitter::Query::new(...)` directly (bypassing
  the loader's cache and, as a result, this new logging) were routed through
  `get_compiled_query` instead: `normalize-facts`, `normalize-deps`,
  `normalize-edit`, `normalize-budget`, `normalize-ratchet`,
  `normalize-native-rules`, `normalize-git-history`, `normalize-scope`, and
  `normalize`'s `tree.rs`/`analyze/{complexity,function_length}.rs` — these
  also picked up query-compilation caching (previously some of these
  recompiled the same query on every file).

### Fixed

- **Rust extraction gaps: turbofish calls, generic/path-qualified impls, `self`-imports, and bare wildcard imports were all silently dropped.**
  Cross-referencing `rust.{tags,calls,imports}.scm` against arborium-rust's
  `node-types.json` field-by-field (same completeness methodology as the
  59-query remediation above, now written up at
  `docs/query-testing-methodology.md`) found four real, previously-silent
  gaps, all verified against real parse output and confirmed common in this
  repo's own source before fixing:
  - `call_expression.function` allows a `generic_function` wrapper for any
    turbofish call (`func::<T>()`, `obj.method::<T>()`); neither
    `rust.calls.scm` nor `rust.tags.scm` handled it, so every turbofish call
    site (380+ plain, 326+ method-form in this repo alone) was invisible to
    both the call graph and symbol tags.
  - `impl_item.type`/`impl_item.trait` allow `generic_type` (`impl<T>
    Foo<T>`) and `scoped_type_identifier` (`impl std::fmt::Display for
    Foo`) in addition to plain `type_identifier`; `rust.tags.scm` only
    handled the plain form, so methods inside a generic or path-qualified
    impl block lost their container (47 generic impls, 131+ path-qualified
    impls affected in this repo alone).
  - `use path::{self, Other};` — a `self`-import bringing the module itself
    into scope — was never matched by `rust.imports.scm`, including in the
    pre-existing test fixture's own `use std::fmt::{self, Display};` line;
    the shallow prior test never caught it because it only asserted
    `HashMap` was present.
  - Bare wildcard imports (`use path::*;`, the common form) were unmatched
    because the query only handled the rarer braced form (`use
    path::{*};`) — the two parse to structurally different trees.
  - Scoped calls (`Type::method()`, `module::func()`) were missing from
    `rust.tags.scm`'s `@reference.call` (present in `rust.calls.scm` but
    never ported over).
- **Python `@definition.constant` tag rule matched zero module-level
  constants, ever, in any file.** Applying the same query-testing
  methodology to `python.{tags,calls,types}.scm` found that
  `expression_statement` is a grammar *supertype alias* for `assignment` in
  this position, not a real wrapping tree node — this grammar never
  materializes a separate `expression_statement` node for a bare top-level
  assignment (confirmed via direct `tree_sitter::Query` testing, not
  `node-types.json` alone). The old rule nested a pattern through it
  (`(module (expression_statement (assignment ...)))`), which can never
  match anything since there's no real containment relationship to satisfy
  — every module-level constant (`X = 5`, `__all__ = [...]`, etc.) was
  silently invisible to symbol tags. Fixed by matching `(module (assignment
  ...))` directly, and extended to cover tuple/list-unpacking constants
  (`A, B = 1, 2`), which the prior rule never handled either.
- **Python subscript-dispatched calls (`handlers[event]()`, the
  command/event-routing idiom) were entirely unmatched** in both
  `python.calls.scm` and `python.tags.scm` — `call.function` allows a
  `subscript` variant alongside `identifier`/`attribute`, which neither
  query handled.
- **Python type annotations: generics, unions, and multi-segment dotted
  names were largely unmatched.** `python.types.scm` only handled bare and
  single-level-dotted identifiers, missing the PEP 585/604/612/646/695
  idioms that dominate modern typed Python:
  - `generic_type` (`List[int]`, `Optional[str]`, `Dict[str, int]`, PEP 695
    `Box[T]`) — the base name is a bare `identifier` child, not wrapped in
    another `type` node, so it was invisible to every existing rule.
  - Dotted-module generics (`typing.List[int]`) parse as `subscript`, not
    `generic_type` — a distinct, previously unhandled shape.
  - PEP 604 unions (`int | str`, `int | str | None`) parse as
    `binary_operator`, not the `union_type` node `node-types.json` lists —
    confirmed via real parse output, not the schema alone; added a rule
    scoped to `(type (binary_operator ...))` so it doesn't misfire on
    ordinary runtime bitwise-or (`flag1 | flag2`).
  - PEP 695/646/612 variadic/paramspec type parameters (`def f[*Ts]`,
    `def f[**P]`) and `Callable[[int, str], bool]` argument-list generics
    were unhandled.
  - Multi-segment dotted annotations (`os.path.Kind`, 3+ segments) were
    unmatched — `attribute.object` nests as another `attribute`, not
    `identifier`, past the first segment.
- **C/C++ extraction gaps: union definitions, macros, destructors, operator
  overloads, namespaces, template specializations, and template-argument
  calls were all silently dropped.** Applying the same query-testing
  methodology (`docs/query-testing-methodology.md`) to `c.{tags,calls,imports}.scm`
  and `cpp.{tags,calls,imports}.scm`, cross-referenced field-by-field against
  arborium-c/arborium-cpp's `node-types.json` and verified against real parse
  output via `normalize syntax query`/`normalize syntax ast`, found real gaps
  in both languages — more than Rust's four:
  - **Union definitions were asymmetric with struct definitions in both
    languages.** The query only matched `declaration type: (union_specifier
    ...)`, which fires on a *bodyless* union-typed variable declaration (a
    usage, mislabeled `@definition.class`) while missing every real
    definition — bare (`union Foo { ... };`) and typedef'd
    (`typedef union Baz { ... } BazT;`) unions both parse as a top-level
    `union_specifier`, exactly like `struct_specifier`. Fixed to match
    struct's own pattern shape.
  - **Object-like and function-like macros (`#define NAME ...`,
    `#define NAME(args) ...`) had zero tags coverage** in either language —
    `preproc_def`/`preproc_function_def` were never queried at all. Added as
    `@definition.macro`.
  - **Typedef'd function pointers** (`typedef int (*FuncPtr)(int, int);`, a
    ubiquitous C callback-type idiom) **lost their alias name** — the
    grammar nests it three levels deep
    (function_declarator > parenthesized_declarator > pointer_declarator >
    type_identifier), not as a direct `type_definition.declarator` child.
  - **C++ destructors and operator overloads were completely untagged**,
    inline and out-of-line — `function_declarator.declarator` allows
    `destructor_name`/`operator_name` in addition to `identifier`/
    `field_identifier`, and the out-of-line qualified forms
    (`Class::~Class()`, `Class::operator=(...)`) need the same
    `name:` variants under `qualified_identifier`.
  - **C++ namespaces had zero tags coverage at all** (plain and nested-path
    `namespace a::b::c { ... }` forms), so every symbol inside one lost its
    enclosing container — the same class of bug as Rust's generic/path-qualified
    `impl` gap.
  - **C++ explicit template specializations** (`template <> class Box<int> {};`)
    **lost their class tag** — `class_specifier.name` is wrapped in
    `template_type` for a specialization, not a bare `type_identifier`.
  - **C++ out-of-line methods of a template class** (`template <typename T> T
    Box<T>::get() {}`) **lost their container** — the qualifier before `::`
    is `template_type` (carries the template arguments), not
    `namespace_identifier`.
  - **C++ template-argument calls were entirely unmatched** — plain
    (`identity<int>(5)`), scoped (`std::get<0>(x)`, `ns::helper<int>()`),
    template-method (`obj.method<T>()`), explicit-destructor
    (`obj.~Foo()`), and explicit-base-qualified (`obj.Base::method()`) call
    forms were all silently dropped from `cpp.calls.scm` — the direct C++
    analogue of Rust's turbofish gap.
  - **C++ `using` declarations/directives/aliases had zero imports coverage**
    — only `#include` was tracked; `using namespace X;`, `using X::Y;`,
    `using Alias = Type;`, and `namespace alias = X;` (single- and
    nested-segment) are now recognized, precedented by `c-sharp.imports.scm`'s
    handling of the analogous C# `using_directive`.
  - Investigated and confirmed *not* bugs (documented in the `.scm` files/
    fixtures rather than silently worked around): `Type::~Type() = default;`
    at namespace scope is a genuine `arborium-cpp`/`tree-sitter-cpp` grammar
    ambiguity (parses as an `expression_statement` — a call to
    `Type::~Type` assigned to an identifier named "default" — not a
    `function_definition`; a real body, e.g. `Type::~Type() {}`, parses
    correctly and is unaffected); C's preprocessor conditionals
    (`#ifdef`/`#ifndef`) are deliberately not counted toward cyclomatic
    complexity (compile-time, not runtime, branching).
- **TypeScript/JavaScript extraction gaps: `namespace` declarations, private
  methods, namespaced constructors, class extends/implements, and several
  import forms were all silently dropped.** Applying
  `docs/query-testing-methodology.md` to `typescript.{tags,calls,imports,types}.scm`
  and `javascript.{tags,calls,imports}.scm` (cross-referenced against
  arborium-typescript/arborium-javascript's `node-types.json`) found:
  - **`namespace Foo {}` / `namespace Foo.Bar {}` — the standard, far more
    common TypeScript namespace keyword — parses as a distinct `internal_module`
    node, not `module`; `typescript.tags.scm` only handled the legacy `module
    Foo {}` keyword form, so essentially every real-world namespace declaration
    was invisible to tags. Also added `module`/`internal_module.name`'s
    `nested_identifier` (`module Foo.Bar {}`) and `string` (`declare module
    "foo" {}`) variants.
  - **Private class methods (`#foo() {}`) and computed method names
    (`[key]() {}`) were dropped from both languages' tags and calls.**
    `method_definition`/`method_signature`/`abstract_method_signature.name`
    and `member_expression.property` allow `private_property_identifier`/
    `computed_property_name` in addition to plain `property_identifier`;
    neither was handled, so private methods and their call sites
    (`this.#foo()`) vanished entirely from symbol tags and the call graph.
  - **Namespaced/qualified constructors (`new ns.Foo()`) were dropped from
    TypeScript tags.** `new_expression.constructor` allows `member_expression`
    in addition to plain `identifier`; only the plain form was handled — 4+
    call sites in this repo's own `editors/vscode/src/diagnostics.ts` use this
    idiom (`new vscode.Range(...)`, `new vscode.Position(...)`).
  - **Class `extends`/`implements` had no reference captures at all in
    TypeScript** (`class_heritage`'s `extends_clause`/`implements_clause` were
    unhandled in both `typescript.tags.scm` and `typescript.types.scm`), and
    **JavaScript's `extends` had no reference capture in tags** (`class_heritage`
    unhandled in `javascript.tags.scm`, including the common `extends
    Mixin(Base)` call-expression mixin pattern).
  - **`import { default as alias }` / `export { default as alias } from` (and
    the bare `export { default } from` form) produced zero import captures at
    all** in both languages — `default` is an anonymous grammar token, not a
    named `(identifier)` node, so the existing field constraint silently
    failed to match the entire `import_specifier`/`export_specifier`.
  - **`import X = require(...)` (TS import-equals) and `import(...)` (dynamic
    import expression, both languages) were entirely unhandled** by
    `imports.scm`.
  - Additional `call_expression.function` completeness gaps in both
    languages' `calls.scm`: `subscript_expression` (`obj[key]()`),
    `parenthesized_expression` (`(foo)()`), and chained/curried calls
    (`connect(mapStateToProps)(Component)`); TypeScript also gained
    `non_null_expression` (`foo!()`).
  - Removed a dead, byte-for-byte-redundant `import type { Foo } from`
    clause in `typescript.imports.scm` — the plain named-import clause
    already matched it (the `type` keyword doesn't change the field shape).
- **Lua symbol extraction now recognizes `function Table.method()` and
  `function Table:method()` declarations.** The tags query only matched
  `function_declaration` nodes whose `name` field was a plain `(identifier)`,
  silently missing the standard Lua OOP idioms (`function Stack.new() ... end`,
  `function Stack:push() ... end`) used throughout real-world Lua code —
  tree-sitter query field-type matching requires exact node-type agreement, so
  these forms produced no error, just undercounted symbols. Added patterns for
  `dot_index_expression` and `method_index_expression` name fields. Also fixed
  two latent compile-breaking bugs in the same query file discovered while
  adding test coverage: a `local_function` pattern referencing a node type that
  doesn't exist in this grammar (`local function foo()` already parses as
  `function_declaration`, so the pattern was dead and has been removed), and an
  assignment-form `Foo:bar = function() end` pattern targeting syntax that
  isn't valid Lua (colon syntax cannot be an assignment target) — both caused
  `Query::new` to fail outright, so the entire `lua.tags.scm` query never
  compiled and no Lua symbols were ever extracted.
- **Extraction restored for Gleam, R, Haskell, Erlang, F#, Groovy, MATLAB,
  Caddy, Dockerfile, and Thrift** — a guardrail test found 13 more `.scm`
  query files (of the same bug class as the Lua fix above) that referenced
  node types or field names that don't exist in their grammar, so
  `Query::new` failed and `GrammarLoader::get_compiled_query()` silently
  returned `None`, producing zero symbols/calls/imports/types/complexity at
  runtime with no error surfaced. All four Gleam query purposes
  (`tags`/`calls`/`complexity`/`imports`) were broken — Gleam extraction was
  entirely non-functional. Also fixed: `r.calls.scm` (namespace-qualified
  calls used a nonexistent `namespace_get` node instead of the real
  `namespace_operator`), `haskell.calls.scm` (qualified calls used
  nonexistent `qualified_variable`/`qualified_constructor` nodes instead of
  the real unified `qualified` node), `erlang.calls.scm` (wrong field names
  `target:`/`function:` instead of `expr:`/`fun:`), `fsharp.calls.scm`
  (`application_expression` has no named fields at all — patterns rewritten
  to anchor positionally), `groovy.types.scm` (`qualified_name` only appears
  in import/package statements, never in type positions — rewritten to read
  the `type:` field on `declaration`/`parameter`/`function_definition` and
  descend into `type_with_generics`/`generics` for generic arguments),
  `matlab.imports.scm` (the `command` node has no fields; the `import`
  command name/argument are the terminal `command_name`/`command_argument`
  node types), `caddy.imports.scm` (the node type is `directive_import`, not
  `import`, and only the parenthesized snippet-reference form
  `import (name)` is modeled by this grammar), `dockerfile.imports.scm`
  (`as:` is a direct field on `from_instruction`; there is no intermediate
  `as_instruction` node), and `thrift.imports.scm` (`include_statement`'s
  path child is a `string` node, not `literal`). Verified against real CST
  output via `normalize syntax query`/`normalize syntax ast`, not guessed
  from `node-types.json` alone. Added fixtures for Caddy and Dockerfile
  (previously untested) and extraction-correctness tests (not just
  "compiles") for all ten languages.
- **CFG extraction restored for Ada, Agda, Awk, Bash, C#, CMake, D, Dart,
  Elixir, and Elm** — the same guardrail test extended to `.cfg.scm` files
  found 46 broken control-flow-graph queries (same bug class as the Lua fix
  above: `Query::new` failed on a nonexistent node type or field name, so
  `GrammarLoader::get_cfg()` silently returned `None` and `normalize cfg`
  produced no graph, with no error surfaced). This is the first batch of 10;
  36 languages remain broken and are tracked in `TODO.md`. Notable causes:
  Ada's `if_statement` has no `else_statement_item` node (else is a plain
  `else_statements:` field) and no bare `sequence_of_statements`/
  `return_statement` node types (`_sequence_of_statements` is hidden and
  inlines into fielded children; only `simple_return_statement`/
  `extended_return_statement` exist). Awk's `if`/`while`/`for`/`do` bodies
  are entirely unfielded, so `body`/`consequence`/`alternative` field
  queries never matched; rewritten to match `(block)` by type. Bash has no
  `return`/`break`/`continue` statement node types at all — they're plain
  `command` nodes with `command_name` "return"/"break"/"continue", matched
  via `#eq?` predicates (same technique already used for Elisp). C#'s
  `switch_expression` has no `switch_expression_body` node (hidden rule
  inlines arms directly) and `foreach_statement` uses `left`/`right` fields,
  not `expression:`. CMake's `if_condition`/`foreach_loop`/`while_loop` are
  flat: `if_command`, `body`, `elseif_command`, `body`, ... are unfielded
  siblings with no nesting, and `break`/`continue`/`return` are ordinary
  case-insensitive `normal_command` calls, not dedicated statement types.
  D's `if_statement` has no `body`/`thenStatement` fields, but `then_statement`/
  `else_statement` are themselves real (non-hidden) node types usable
  directly; most other D statements (`for`/`while`/`switch`/`try`) are
  entirely unfielded and matched positionally with anchors. Dart's
  `if_statement` has no `condition:` field (only `consequence:`/
  `alternative:`); the condition is unfielded and anchored to the literal
  `"if"` token, and `for_statement`'s `condition:`/`value:` fields live one
  level down inside the (visible) `for_loop_parts` node, not directly on
  `for_statement`. Elixir's `if`/`case`/`cond`/`for`/`try` are call-macros
  (matched on `target: (identifier)` + `#eq?`, already the existing
  pattern), but `try`'s rescue/catch/after clauses are `rescue_block`/
  `catch_block`/`after_block` node types, not `rescue_clause`/
  `catch_clause`, and sit as siblings inside the same `do_block` as the try
  body. Elm's `if_else_expr` has no `expr`-typed children (condition/then/
  else are all `exprList:`-fielded, flat and repeated for `else if` chains,
  matched positionally with anchors), and `case_of_expr` uses `expr:`/
  `branch:` fields, not bare `(expr)` children. All verified against real
  CST output via `normalize syntax query`/`normalize syntax ast`, with
  fixtures extended (Bash, C#, D, Dart, Elixir) where the existing sample
  lacked the control-flow constructs needed to exercise the fix.
- **CFG extraction restored for Erlang, Fish, F#, Gleam, GLSL, Go, Groovy,
  Haskell, and HCL** — second batch of the `.cfg.scm` remediation; 27
  languages remain broken and are tracked in `TODO.md`. Notable causes:
  Erlang's `if_expr`/`case_expr`/`receive_expr`/`try_expr` all use
  different field names than assumed (`guard:`/`body:` on `if_clause`,
  `clauses:` on `case_expr`/`receive_expr`, `exprs:`/`catch:`/`after:` on
  `try_expr`), there is no `after_clause` node type (`receive_after`/
  `try_after` are distinct), and `erlang:throw/exit/error` calls use a
  `remote`/`remote_module` shape with a `fun:` field, not `function:`.
  Fish's `if_statement`/`for_statement`/`while_statement` have no `body`
  field at all — the body is unfielded, anchored positionally (same
  technique as Bash). F#'s `if_expression` uses `guard:`/`then:`/`else:`
  fields (not condition/then_expression/else_expression), `elif` is a
  separate flat `elif_expression` sibling, `for_expression`/
  `while_expression`/`try_expression` are entirely unfielded (anchored on
  the anonymous `in`/`do`/`with`/`finally`/`try` keyword tokens), there is
  no `for_each_expression`/`return_expression`/`raise_expression` node type
  (`raise`/`reraise`/`failwith` are plain function applications; `return`/
  `yield` are anonymous tokens inside `prefixed_expression`, used in
  computation expressions). Gleam has no if/else-expression node in this
  grammar version at all — a hand-parsed `if x { } else { }` snippet
  produces two bare identifiers plus anonymous blocks, not a branch node,
  so no `@cfg.branch` pattern is emitted; `case`'s arms live under
  `clauses: (case_clauses (case_clause ...))`, not bare siblings. GLSL has
  no `discard_statement` node — `discard;` parses as an
  `expression_statement` wrapping a bare identifier, matched by `#eq?`.
  Go's switch arms are `expression_case`, not `expression_case_clause`.
  Groovy has no `throw_statement` (`throw expr` is a `juxt_function_call`
  matched by identifier text) and no `catch_clause`/`finally_clause`
  wrapper nodes (`catch_body:`/`finally_body:` are flat optional fields
  directly on `try_statement`); `if_statement` uses `body:`/`else_body:`,
  and `for_loop`'s `condition:` lives one level down inside
  `for_parameters`. Haskell's `conditional` uses `if:`/`then:`/`else:`
  fields, and `case`'s scrutinee is unfielded (anchored between the `case`
  and `of` tokens) with arms under `alternatives: (alternatives
  (alternative ...))`, not bare `(match)` nodes. HCL's `conditional` has no
  fields at all — condition/then/else are three positional `(expression)`
  children anchored around the `?`/`:` tokens. All verified against real
  CST output via `normalize syntax query`/`normalize syntax ast`, with
  fixtures extended (all nine languages) where the existing sample lacked
  the control-flow constructs needed to exercise the fix.
- **CFG extraction restored for Idris, Julia, Kotlin, Lean, Lua, MATLAB,
  Meson, Objective-C, and OCaml** — third batch of the `.cfg.scm`
  remediation; 18 languages remain broken and are tracked in `TODO.md`.
  Notable causes: Idris's `exp_if` has `if:`/`then:`/`else:` fields where
  `if:` is a flat, repeated field holding the condition tokens (no wrapper
  node) while `then:`/`else:` wrap `exp_then`/`exp_else`, and `exp_case`
  uses `condition:` (flat scrutinee tokens) plus an unnamed `alts` wrapper
  around `(alt)` arms — there is no bare `exp` node type. Julia's
  `if_statement` has a `condition:` field but no `consequence:` field (the
  then-branch is an unfielded `(block)` child), and `for_statement`/
  `try_statement`/`call_expression` have no fields at all. Kotlin's
  `for_statement`/`while_statement`/`do_while_statement` are entirely
  unfielded (no `loop_range`), and return/break/continue/throw are not
  separate node types — all four are `(jump_expression <keyword>)`,
  matched via anonymous-token patterns. Lean's `if_then_else` has no
  fields at all (flat, anchored on the `"if"`/`"then"`/`"else"` keyword
  tokens); the grammar has no while-loop node type and no break/continue/
  throw nodes, only `do_return` — documented as absent rather than
  fabricated. Lua has no `function_call_statement` node (a bare call
  statement is just `(function_call)` directly), and the existing if/elseif
  patterns over-matched across sibling clauses because their then-bodies
  are `(block)` nodes, not bare wildcards — fixed by anchoring on the
  literal keyword tokens. MATLAB's `if_statement`/`switch_statement` have a
  `condition:` field but no `body:` field (body is an unfielded `(block)`
  child); verified via a scratch `GrammarLoader`-based probe test instead
  of the CLI, because MATLAB's `.m` extension collides with Objective-C's
  and the CLI resolves MATLAB fixtures to the objc grammar (newly flagged,
  not fixed — see `TODO.md`). Meson's `if_command`/`elseif_command` have no
  fields (condition is the first flat child, anchored with a leading `.`),
  and there is no dedicated break/continue statement type — the grammar
  uses `(keyword_break)`/`(keyword_continue)` leaf nodes; `foreach_command`
  has `item:`/`array:` fields but the loop body is still flat unfielded
  children, so `array:` must be consumed unconditionally or it gets swept
  into the body capture. Objective-C's `try_statement`/`catch_clause` have
  no fields (unfielded `(compound_statement)` body); Objective-C fast
  enumeration (`for (T *x in xs)`) parses but does not populate
  `for_statement`'s normal fields for it, so it is left uncaptured rather
  than guessed. OCaml's `if_expression`/`while_expression` have a
  `condition:` field but no `consequence:` field (`then_clause`/
  `else_clause`/`do_clause` are unfielded children), `for_expression` uses
  `name:`/`from:`/`to:` fields, and `try_expression`'s `expression:` field
  is the protected body, not the scrutinee. All verified against real CST
  output via `normalize syntax query`/`normalize syntax ast` (or the
  scratch probe test for MATLAB), with fixtures extended (Idris, Lean,
  Meson) where the existing sample lacked the control-flow constructs
  needed to exercise the fix.
- **Restored CFG extraction for Perl, PHP, PowerShell, Prolog, ReScript,
  Ruby, Scala, Starlark, and Svelte** — fourth batch of the `.cfg.scm`
  remediation; 9 languages remain broken and are tracked in `TODO.md`.
  Notable causes: Perl's `conditional_statement` uses `condition:`/
  `block:` fields (not `consequence:`/`alternative:`) with a recursively
  nested `elsif`/`else` chain, and `last`/`next`/`redo` are
  `(loopex_expression loopex: "last"|"next"|"redo")`, not their own node
  types — `die` is an ordinary function call matched via `#eq?`, same as
  Lua's `error()`. PHP's `match_expression` arms nest
  `match_condition_list` one level deeper than expected, and there is no
  `throw_statement` node type (only `throw_expression`). PowerShell has
  no `body` field anywhere — switch/for/foreach/while/do bodies are all
  unnamed positional `statement_block`s — and `return`/`break`/
  `continue`/`throw` are all `(flow_control_statement <keyword>)`, not
  separate node types. Prolog's grammar is a generic term reader with no
  `if_then`/`call` node types at all; if-then-else and `catch`/`throw`
  are matched via operator text (`->`, `;`) and functor-name `#eq?` on
  generic `operator_notation`/`functional_notation` nodes. ReScript has
  no `return_expression` node type at all — functions return their last
  expression implicitly, genuinely absent, documented rather than
  fabricated — and `if_expression`/`switch_expression` have no named
  fields. Ruby's `case/in` pattern matching (3+) uses a distinct
  `case_match`/`in_clause` node pair (not `case`/`in_pattern`);
  `begin`/`rescue`/`ensure` have no `body` field (this was a real bug —
  the try-body was never captured at all despite the query having
  compiled fine before); `for`'s iterable is field `value` not `pattern`
  (also a real semantic bug — the original captured the loop variable as
  the loop condition). Scala's `match_expression` body is `case_block`
  not `match_block`; Scala has no break/continue keywords or node types
  at all — non-local loop exit is via the opt-in
  `scala.util.control.Breaks` library calls, judged too
  false-positive-prone to match heuristically and left uncaptured,
  documented rather than guessed. Starlark's `if_statement`/
  `elif_clause` then-arm field is `consequence`, not `body`. Svelte's
  template-directive `if_statement`/`each_statement` have no `condition`/
  `consequence`/`body` fields at all — condition is raw unparsed text
  nested in `if_start`/`each_start`, and then/else bodies are flat
  unnamed siblings with no wrapper node — confirmed Svelte's `<script>`
  JS logic is intentionally out of scope for this template-only query
  (not a delegation bug, unlike the Vue landmine still pending). All
  verified against real CST output via `normalize syntax query`/
  `normalize syntax ast`; Perl was probed through `.pm`-renamed fixture
  copies since `.pl` collides with Prolog in the CLI's language registry
  (newly flagged, not fixed — see `TODO.md`). Fixtures extended for
  Prolog (if-then-else, catch/3, throw/1) where the existing sample
  lacked the control-flow constructs needed to exercise the fix.
- **Restored CFG extraction for Swift, TLA+, VB, Verilog, VHDL, Vim, Vue,
  and Zig — fifth and final batch of the `.cfg.scm` remediation.** This
  closes the effort: all 46 originally-broken `.cfg.scm` files (plus the
  13 non-`.cfg.scm` files from the initial pass) are now fixed, and the
  `all_registered_queries_compile` guardrail test passes with 0 failures
  across all 474 registered query files. Notable causes: Swift's
  `if_statement` has no `else_clause` wrapper — else is a bare `else`
  node followed by either a nested `if_statement` or a `(statements)`
  block — and `return`/`break`/`continue` are anonymous tokens inside a
  shared `control_transfer_statement` (throw is the named
  `throw_keyword`). TLA+'s `if_then_else` condition field is `if`, not
  `predicate`. VB's branch/loop bodies are plain `(statement)` siblings
  with no `body:` field, there is no `for_to_clause` wrapper node, the
  Do/Loop node is `do_statement` not `do_loop_statement`, and
  try/catch/finally use `catch_block`/`finally_block` not `*_clause`.
  Verilog's `cond_predicate`/`case_expression`/`statement_or_null`/
  `for_initialization`/`for_step` are bare named nodes, not fields, and
  return/break/continue are anonymous tokens inside a shared
  `jump_statement`. VHDL's `if_statement` has no `condition:` field and
  no `elsif_sequence_of_statements`/`else_sequence_of_statements` nodes
  — instead repeatable `(if ...)`/`(elsif ...)`/`(else ...)` children
  each wrap their own `conditional_expression`/`sequence_of_statements`;
  `loop_statement` wraps a bare `(for_loop)`/`(while_loop)`, not an
  `iteration_scheme`. Vim's branch/loop body is a named `(body)` node,
  not a `body:` field, and `for_loop`'s iterable is field `iter:`, not
  `variable:`. Vue's directive attributes have no `directive_argument`
  node type — the condition/for-head is raw unparsed text at
  `(directive_attribute (quoted_attribute_value (attribute_value)))`,
  and `v-else-if`/`v-else` are disambiguated from `v-if` via `#match?`
  on the directive name (template-directive-only scope, matching the
  Svelte precedent). Zig has no `condition:`/`body:` fields anywhere and
  no `ElseSuffix`/`ReturnStatement`/`BreakStatement`/`ContinueStatement`
  node types — return/break/continue are anonymous tokens inside a
  shared `AssignExpr`, and the `catch` error-handler is the `right:`
  field of a `BinaryExpr` whose operator is a `BitwiseOp` wrapping
  `catch` (no dedicated try/catch node). Zsh's query was fixed to be
  schema-correct against `node-types.json` but its runtime capture
  behavior is unverified — the compiled `arborium-zsh` 2.17.0 grammar
  cannot parse real zsh source beyond trivial single-word input (a
  genuine upstream grammar defect, not a query-authoring issue, tracked
  in `TODO.md`). All verified against real CST output via `normalize
  syntax query`/`normalize syntax ast` (except zsh); fixtures extended
  for TLA+, Verilog, VHDL, Vim, Vue, and Zig where the existing sample
  lacked the control-flow constructs needed to exercise the fix.
- **Persistent extraction cache now invalidates when a built-in `.scm` query file changes.**
  Previously the content-addressed cache backing `normalize view`, `normalize rank`,
  `structure rebuild`, and incremental reindexing was keyed only on
  `(file content hash, a manually-bumped version constant, grammar name)` — it never
  looked at the actual `tags`/`complexity`/`calls`/`imports`/`types` query text. Fixing a
  broken or incomplete `.scm` query and shipping a new `normalize` release did not
  invalidate existing users' caches, so they kept getting the old (wrong) symbols, calls,
  imports, or complexity scores until they manually deleted
  `~/.config/normalize/ca-cache.sqlite`. Confirmed via a reproduction: cache a result,
  edit a query, rebuild, and observe the stale result returned. Cache keys now fold in a
  per-grammar fingerprint of the loaded query content, so a query change invalidates only
  the affected grammar's cached entries automatically, without a version bump. The
  extraction cache version was also bumped (one-time) to clear caches already poisoned by
  today's `.scm` fixes across 17+ languages.

### Fixed (internal)

- **Java query completeness gaps repaired, applying the query-testing methodology
  (`docs/query-testing-methodology.md`) to `java.{tags,calls,imports,types}.scm`.**
  Cross-referenced against arborium-java 2.17.0's node-types.json field-by-field and
  verified against real parse output via `normalize syntax query`/`normalize syntax ast`.
  Found and fixed:
  - `new ArrayList<>()`/`new HashMap<>()` (generic constructor targets) and
    `new java.util.Date()` (path-qualified constructor targets) entirely unmatched in
    `java.tags.scm`'s `@reference.class` — only the plain `type_identifier` form of
    `object_creation_expression.type` was handled, silently dropping one of the most
    common Java idioms.
  - `extends AbstractList<String>` / `extends java.util.AbstractList` (generic and
    path-qualified superclasses) and `implements Comparable<Foo>` /
    `implements java.io.Serializable` (generic and path-qualified interfaces) losing
    their `@reference.class`/`@reference.implementation` tags for the same reason.
  - `record` (Java 16+) and `@interface` (annotation type) declarations entirely
    unhandled in `java.tags.scm` and `java.types.scm` — no `@definition`/`@definition.type`
    at all. Mapped to the closest existing kind (`class`/`interface` respectively,
    matching how the JVM spec compiles them) rather than inventing a new capture kind.
  - `super(...)`/`this(...)` explicit constructor-invocation calls (a distinct
    `explicit_constructor_invocation` node, not `method_invocation`) entirely unmatched
    in both `java.calls.scm` and `java.tags.scm` — every subclass constructor delegating
    to its superclass silently disappeared from call extraction.
  - Bare single-segment imports (`import Foo;`, no package) silently dropped by
    `java.imports.scm`'s scoped-identifier-only patterns.
  - A latent duplicate-match bug in `java.imports.scm`: the plain-import pattern was
    unconstrained and also matched every wildcard and `static` import (since `static`-ness
    and wildcard-ness don't change which child holds the path), producing 2-4x duplicate
    `@import` captures per statement. Fixed with a `.` anchor and removal of the redundant
    now-unnecessary `static`-specific pattern variants.
  Extended `sample.java` with real-world idioms (generics, iterator-chain pipelines,
  nested/anonymous classes, lambdas, method references, enums with constructors, records,
  interface default/static methods) and added a `variants.java` completeness-matrix
  fixture. New `java_*_completeness_*`/`java_*_negative_*` tests in `query_fixtures.rs`
  assert capture kind (not just text) via a new `collect_captures_full`/`collect_tag_pairs`
  helper pair, exact counts, and zero false positives.

- **Ruby query completeness gaps found applying the query-testing methodology
  (`docs/query-testing-methodology.md`) to `ruby.{tags,calls,imports,complexity,types}.scm`.**
  All verified against real parse output via `normalize syntax query`/`normalize
  syntax ast`, cross-referenced against arborium-ruby 2.17.0's node-types.json:
  - `ruby.complexity.scm` never matched statement-modifier forms (`stmt if cond`,
    `unless`, `while`, `until` — distinct node types from the block forms, not a
    different field layout), inline `rescue` modifiers (`x = risky rescue nil`),
    each independent `elsif` branch in an if/elsif chain (previously only the
    outer `if` counted, undercounting multi-branch chains), and Ruby 2.7+
    pattern-matching `case ... in ...` (`case_match`/`in_clause`, entirely
    distinct from `case`/`when`) — all extremely common idioms, now covered.
  - `ruby.tags.scm`/`ruby.calls.scm` never matched bare Kernel-style calls whose
    callee name is a constant rather than an identifier (`Integer(x)`,
    `Array(x)`, `String(x)`).
  - `ruby.calls.scm`'s receiver-qualified call pattern re-captured `@call` on
    top of the always-firing receiver-less pattern, silently double-counting
    every receiver-qualified method call (found via the negative-case test
    added alongside these fixes; fixed by capturing `@call.qualifier` only).
  - `ruby.imports.scm` never matched `load 'file'`, `using Module` (refinement
    activation), or namespaced `include`/`extend`/`prepend` arguments
    (`include ActiveSupport::Concern`-style — the argument is a
    `scope_resolution`, not a bare `constant`; this is the common case in
    Rails-style codebases).
  - `ruby.types.scm` never matched dynamic/computed superclasses
    (`class Foo < Struct.new(:x, :y)`) — now captures the call's receiver
    constant as a best-effort partial reference (there's no static name for
    the resulting anonymous class).
  - `class << self` singleton-class reopening was investigated and left
    uncaptured as a definition: its `value` field is the bare `self` keyword
    with no name text, so there is no honest name to report; methods defined
    inside still parse as plain `method` nodes and are captured normally.
    Documented in `ruby.tags.scm` rather than silently dropped or fabricated.
- **Missing `cmake` fixture (`crates/normalize-languages/tests/fixtures/cmake/CMakeLists.txt`)
  broke compilation of the entire `query_fixtures` test binary.** Root cause:
  `.gitignore`'s blanket `*.txt` rule only carved out an exception for
  `tests/fixtures/**/expected/*.txt`, so `git add` silently dropped the
  `CMakeLists.txt` fixture (a `.txt`-suffixed file outside any `expected/`
  directory) while its `SUMMARY.md` sibling was committed fine — the file
  was never actually added in the commit that introduced its tests, and no
  one noticed because CI's `NORMALIZE_REQUIRE_GRAMMARS` compile-guardrail
  test didn't exist yet on the branch that landed it. Widened the
  `.gitignore` exception to `tests/fixtures/**/*.txt` (any fixture input or
  output, not just `expected/`) and added the missing fixture file.
- **Codex session parser rewritten for current rollout protocol (Phase 2b).** The prior
  `format-codex` parser targeted a stale format. It now correctly parses
  `$CODEX_HOME/sessions/YYYY/MM/DD/rollout-*.jsonl` rollout files: reads line 1
  (`session_meta`) for `session_id`, `parent_thread_id`, and `model_provider`; maps
  `response_item` lines — `message` (user/assistant, `Vec<ContentItem>`), `reasoning`
  (→ `Thinking`), `function_call` (→ `ToolUse`, JSON-string arguments parsed to `Value`),
  `function_call_output` (→ `ToolResult`, string or content-item array). Subagent sessions
  (those with a `parent_thread_id`) propagate `parent_id` to the `Session`.

- **Gemini CLI session parser rewritten for current chat-recording format (Phase 2b).** The
  prior `format-gemini` parser read a stale single-JSON `logs.json` format. It now parses
  JSONL files at `~/.gemini/tmp/<project-hash>/chats/session-*.jsonl` (main) and
  `chats/<parent-id>/<session-id>.jsonl` (subagents). Line 1 is a metadata record
  (`sessionId`, `projectHash`, `startTime`); subsequent lines are `MessageRecord`
  (`type: "user"|"gemini"`), `MetadataUpdateRecord` (`$set`), or `RewindRecord` (`$rewindTo`).
  `gemini` messages map `thoughts` → `Thinking` blocks, `toolCalls` → `ToolUse`+`ToolResult`
  pairs, `tokens` → `TokenUsage`. Discovery walks `chats/` for flat main sessions and nested
  subdirectories for subagents, setting `parent_session_id` from the subdirectory name.

### Added (internal)

- **Cline and Roo-Code session parsers (Phase 2a).** `normalize-chat-sessions` now ships
  `ClineFormat` (`format-cline` feature) and `RooCodeFormat` (`format-roo` feature).
  Both use `SessionLocation::Directory` — one task directory per session — and share a common
  Anthropic `api_conversation_history.json` parser in `formats::anthropic_history`.
  Extra roo-code fields (`ts`, `isSummary`, `reasoning_content`, `isTruncationMarker`) are
  handled gracefully. The `formats-all` convenience feature now includes both.

### Changed (internal)

- **`SessionSource` trait replaces `LogFormat` (Phase 1).** `normalize-chat-sessions` formats now
  implement `SessionSource` (with `sessions_root`, `discover`, `load`) instead of the former
  `LogFormat` (with `sessions_dir`, `list_sessions`, `list_subagent_sessions`, `parse`).
  `SessionRef` replaces `SessionFile` as the discovery result type (with `type SessionFile =
  SessionRef` alias for backward compat). New types: `SessionLocation` (File/Directory/Database),
  `DiscoverError`, `ParseError::Database`. No user-facing behavior change; Claude Code session
  discovery and parsing work identically.

### Added

- **Persisted complexity per symbol and churn per file in the structural index.**
  `symbols` now has a `complexity` column (cyclomatic complexity, computed via the
  language's `.complexity.scm` query; `NULL` for symbol kinds other than
  function/method) queryable via `normalize structure query`. A new `file_churn`
  table (`file`, `commit_count`, `last_changed` ISO 8601, `lines_added`,
  `lines_deleted`) is populated by the same git-history walk that builds
  `co_change_edges` — no extra git-log traversal.
- **`symbol_words` table persists per-symbol vocabulary in the structural index.**
  Every symbol name is split on camelCase/snake_case/PascalCase/SCREAMING_SNAKE
  boundaries (lowercased, fragments of length 1 dropped) and stored as one row per
  word fragment (`file`, `symbol_name`, `word`), indexed on both `word` and `file`.
  Populated during `structure rebuild` and incremental reindex, queryable via
  `normalize structure query` (e.g. `SELECT DISTINCT symbol_name FROM symbol_words
  WHERE word = 'cache'`). The word-splitting logic is shared with `rank density`'s
  `vocabulary_entropy` via `normalize_facts_core::split_identifier_words`.
- **`normalize rank density` gains three entropy metrics.** Alongside the existing
  `compression_ratio` and `token_uniqueness`, per-file and per-module results now report
  `structural_entropy` (Shannon entropy over AST node-kind distribution, normalized to
  `[0, 1]`; 0.0 when the file has no grammar support), `vocabulary_entropy` (Shannon
  entropy over identifier word fragments split on camelCase/snake_case/SCREAMING_SNAKE
  boundaries, normalized to `[0, 1]`), and `cross_file_entropy` (KL divergence of a
  file's vocabulary from the project-wide vocabulary, with additive smoothing). The
  combined `density_score` is now the average of all five metrics.

### Changed

- **`stale-doc` SUMMARY.md exclusion removed.** The `stale-doc` native rule no longer
  explicitly excludes `SUMMARY.md` files (the `stale-summary` rule that previously covered
  them was removed in v0.3.2; no SUMMARY.md files are tracked in the repo). The rule now
  processes all files matching `doc_patterns` without exception.

### Removed

- **Re-removed the SUMMARY.md convention (concurrent-revival cleanup).** A harness sync
  re-added `tooling/claude-hooks/SUMMARY.md` after the wholesale SUMMARY.md removal;
  it (the last tracked SUMMARY.md) plus the residual `stale-doc` exclusion constant are
  gone again. `docs/crates.md` remains the replacement for crate-level context.

- **`generate cli-snapshot` removed.** The subcommand generated CLI snapshot test scaffolding
  by walking `--help` output at runtime. Use `normalize --manual` instead, which provides a
  static, complete command tree without requiring a built binary as input.

- **BREAKING — transitional command aliases removed (CLI taxonomy inversion B12).** The
  old command paths that were kept as hidden aliases during B2–B11 are **gone** — no
  backward-compat (this is a 0.x tool; breaking changes between minors are acceptable). The
  new taxonomy verbs are now the only paths. Migrate as follows:
  - `view graph` → `graph`; `view dependents <t>` → `graph dependents <t>`;
    `view import-path <a> <b>` → `graph import-path <a> <b>`
  - `analyze architecture` → `architecture`
  - `analyze liveness` → `structure liveness`; `analyze effects` → `structure effects`;
    `analyze exceptions` → `structure exceptions`
  - `analyze activity` → `history activity`; `analyze repo-coupling` → `history repo-coupling`;
    `analyze coupling-clusters` → `history coupling-clusters`
  - `analyze health` (and bare `analyze <target>`) → `overview`; `analyze all` → `overview --full`;
    `analyze summary` → `overview summary`; `analyze cross-repo-health` → `overview cross-repo-health`
  - `rank hotspots` → `history hotspots`; `rank coupling` → `history coupling`;
    `rank ownership` → `history ownership`; `rank contributors` → `history contributors`
  - `rank duplicates` → `similarity`; `rank duplicate-types` → `similarity duplicate-types`;
    `rank fragments` → `similarity fragments`
  - `rank layering` → `architecture layering`; `rank depth-map` → `architecture depth-map`
  - `rank budget` → `rank purposes`
  - `edit history` → `edit log`
  - `aliases` → `filter aliases`

  `analyze` now owns only its residual: `analyze docs`, `analyze security`, `analyze skeleton-diff`.

- **Retired the `--schema` pre-clap hack.** `normalize --schema` (a raw-argv intercept that
  printed a Nursery/moss integration envelope before clap parsed the command line) is removed.
  The Nursery consumer is defunct. Use `normalize config schema` for the JSON Schema of
  `NormalizeConfig`.

### Added

- **`normalize sync` is now incremental by default.** Skips copying a file when the
  destination already exists, `dest_mtime >= src_mtime`, and sizes match — no separate
  manifest file required. Pass `--checksum` to use SHA-256 content comparison instead
  (slower, but mtime-independent). Pass `--force` to copy all files unconditionally.
  The report now shows `files_copied` vs `files_unchanged` counts; `--verbose` marks
  skipped files as `[skip]`. The index DB path rewrite runs unconditionally after sync —
  even when every file was skipped — so paths stay correct regardless.

- **`overview` verb: codebase dashboards in one place (CLI taxonomy inversion B11).**
  `normalize overview` renders the health dashboard (formerly `analyze health`), `overview
  --full` runs every analysis pass (formerly `analyze all`), `overview summary` is the
  single-page codebase overview (formerly `analyze summary`), and `overview cross-repo-health`
  ranks repositories by composite tech-debt (formerly `analyze cross-repo-health`). A thin
  main-crate composition verb over the analysis surface — the aggregate reports no longer hide
  among `analyze`'s per-metric subcommands. The old `analyze` paths keep working as hidden
  aliases for one release (`analyze` also still routes a bare target to the health dashboard).

### Changed

- **Internal:** `rank complexity` now delegates complexity counting entirely to
  `normalize_facts::extract::compute_complexity` (no behavior change). The duplicate
  `count_complexity_with_query` method and its pre-loading logic have been removed from
  `ComplexityAnalyzer` — `compute_complexity` already handles the `.complexity.scm` query
  path internally via `GrammarLoader`'s compiled-query cache.

- **Command renames (CLI taxonomy inversion B11); old paths kept as hidden aliases for one release:**
  - `cfg cfg <file>` → `normalize cfg <file>` — the redundant double-name nesting is collapsed
    into a single leaf command (owner unchanged: `normalize-cfg`).
  - `edit history` → `edit log` — resolves the collision with `view history` (single-file git log).
  - `rank budget` → `rank purposes` — frees the `budget` word for the `normalize-budget` verb.

- **Top-level `history` verb: git-history code-health signals (CLI taxonomy inversion B9).**
  `normalize history` groups the repo-wide, cross-file statistical analyses derived from git
  history — `hotspots` (churn × complexity), `coupling` (temporal file coupling), `ownership`
  (blame / bus factor), `contributors`, `activity`, `repo-coupling`, and `coupling-clusters`.
  Owned by `normalize-git-history` (`HistoryService`, behind its `cli` feature) — it loads its
  own `[analyze]`/`[index]`/`[walk]`/`[pretty]` config slices (no dependency on the main
  crate's monolithic config) and loads co-change edges from the structural index (with a
  git-walk fallback) for `coupling-clusters`. This is distinct from `view history` (a single
  file's git log); both coexist. The old paths — `rank hotspots`/`coupling`/`ownership`/
  `contributors` and `analyze activity`/`repo-coupling`/`coupling-clusters` — keep working as
  hidden aliases for one release, then are removed at 1.0. **Deviation from the inversion
  plan's B9 row:** `analyze cross-repo-health` did **not** move — its composer depends on the
  not-yet-extracted main-crate complexity core (moving it into the crate would create a
  dependency cycle), so it stays under `analyze` and follows once that core is extracted
  (B11). `coupling-clusters` moved here instead (rehomed from the B4 deferral).

- **New published crate `normalize-git-history` (CLI taxonomy inversion B8).** The typed
  code-health compute derived from git history — churn hotspots, temporal coupling, blame
  ownership, contributors, activity-over-time, cross-repo coupling, and change-coupling
  clusters — now lives in a standalone, publishable crate with a presentation-free API
  (report structs + `analyze_*`/`cluster_from_edges`). Library consumers can depend on it with
  `default-features = false` for the pure compute surface; the `OutputFormatter` rendering is
  gated behind its `cli` feature. No CLI behavior change: `rank hotspots`/`coupling`/`ownership`/
  `contributors` and `analyze activity`/`repo-coupling`/`coupling-clusters` produce identical
  output. (B9 will mount a dedicated `history` verb.)

### Removed

- **BREAKING: the standalone `normalize-syntax-rules` binary is removed (CLI taxonomy
  inversion B10).** Syntax rules are run through the unified rules engine —
  `normalize rules run --type syntax` and `normalize rules list --type syntax` — which
  cover everything the standalone binary did (both call the same
  `normalize_syntax_rules::{load_all_rules, run_rules}` core; `rules` is a superset that
  also handles native/fact rules, fixes, and filtering). The `normalize-syntax-rules` crate
  is now library-only (consumed by `normalize-rules`); its `cli` feature, `[[bin]]` target,
  and CLI service scaffolding are gone. No second top-level syntax-rules verb was added.
  Unaffected: `normalize syntax ast`/`query`/`node-types` (grammar inspection) is a separate
  service and is unchanged.

### Changed

- **`filter` verb mounted from `normalize-filter` (CLI taxonomy inversion B6).**
  The filter surface now lives under a top-level `filter` verb owned by `normalize-filter`
  (behind its `cli` feature): `normalize filter aliases` (list built-in/config `@aliases`)
  and `normalize filter matches <path> --only/--exclude` (check a path against filters).
  Both load the `[aliases]` config slice from `.normalize/config.toml` and detect project
  languages so language-aware built-ins like `@tests` resolve correctly — no dependency on
  the main crate's `NormalizeConfig`. The old top-level `normalize aliases` still works as a
  **hidden transitional alias** for one release; migrate to `normalize filter aliases`.
  Also fixed a stale docs example: the alias config table is `[aliases]`, not
  `[filter.aliases]`.

- **Canonical `structure` service + dataflow trio absorbed (CLI taxonomy inversion B5).**
  The `structure` verb is now backed by the real `FactsCliService` in `normalize-facts`
  (behind its `cli` feature) instead of a stale, drifted copy in the main crate — which was
  deleted. All existing subcommands still work: `structure rebuild` / `stats` / `files` /
  `packages` / `query` / `test-fixtures`. The CFG dataflow commands moved next to the compute
  that powers them (`cfg_dataflow`): `normalize structure liveness` / `structure effects` /
  `structure exceptions` (were `analyze liveness` / `analyze effects` / `analyze exceptions`).
  The old `analyze` paths still work as **hidden transitional aliases** for one release;
  migrate to the `structure` verb. Net effect: the main crate shed ~2.2k LOC of vendored
  index/service code, and the standalone `normalize-facts` binary now exposes the full
  `structure` surface.

- **New top-level `similarity` verb (CLI taxonomy inversion B4).** The code-similarity
  command family moved out of the `rank` grab-bag into a dedicated `similarity` verb owned
  by `normalize-code-similarity`: `normalize similarity` (duplicate/near-duplicate code —
  functions, blocks, and `--mode clusters`; was `rank duplicates`),
  `normalize similarity duplicate-types` (was `rank duplicate-types`), and
  `normalize similarity fragments` (repeated AST fragments; was `rank fragments`). The old
  `rank duplicates` / `rank duplicate-types` / `rank fragments` paths still work as
  **hidden transitional aliases** for one release; migrate to the `similarity` verb.
  `normalize-code-similarity` gained a `cli` feature gating the report structs,
  `OutputFormatter` impls, the filesystem-walking compute passes, and the new
  `SimilarityService` (library consumers of the pure MinHash/LSH/AST-hashing algorithms
  build with `default-features = false`). These commands walk the filesystem directly — no
  facts index required.

- **New top-level `architecture` verb (CLI taxonomy inversion B3).** The architecture
  command family moved out of the `analyze`/`rank` grab-bags into a dedicated
  `architecture` verb owned by `normalize-architecture`: `normalize architecture`
  (coupling/cross-imports/hub modules, was `analyze architecture`),
  `normalize architecture layering` (import-direction compliance, was `rank layering`),
  and `normalize architecture depth-map` (dependency depth + ripple risk, was
  `rank depth-map`). The old `analyze architecture` / `rank layering` / `rank depth-map`
  paths still work as **hidden transitional aliases** for one release; migrate to the
  `architecture` verb. `normalize-architecture` gained a `cli` feature gating the report
  structs, `OutputFormatter` impls, and `ArchitectureService` (library consumers of the
  pure architecture algorithms build with `default-features = false`).

- **New top-level `graph` verb (CLI taxonomy inversion B2).** The dependency-graph
  commands moved out of `view` into a dedicated `graph` verb owned by `normalize-graph`:
  `normalize graph` (module/symbol/type graph analysis, was `view graph`),
  `normalize graph dependents` (was `view dependents`), and
  `normalize graph import-path` (was `view import-path`). The old `view graph` /
  `view dependents` / `view import-path` paths still work as **hidden transitional
  aliases** for one release; migrate to the `graph` verb. `normalize-graph` gained a
  `cli` feature gating the report structs, `OutputFormatter` impls, and `GraphService`
  (library consumers of the pure graph algorithms build with `default-features = false`).

### Added

- **`normalize-index` — foundational index-enabler crate.** Extracts index acquisition
  (`open`/`open_if_enabled`/`ensure_ready`/`require_import_graph`/`ensure_ready_or_warn`)
  and import-graph construction (`build_import_graph`/`ImportGraph`) out of the main crate
  and `normalize-architecture` into one leaf crate. Acquisition now takes config **slices**
  (`&IndexConfig` + `&WalkConfig`) instead of the monolithic `NormalizeConfig`, so feature
  crates can acquire the index without depending on the main crate. `IndexConfig` moved here
  (composed by `NormalizeConfig` via `#[param(nested, serde)]`). Moving `build_import_graph`
  into this shared leaf breaks the `graph ↔ architecture` dependency cycle;
  `normalize-architecture` re-exports it so its consumers are unchanged. No user-facing CLI
  change. (Unblocks the CLI taxonomy inversion B-series.)

- **`docs/crates.md` — a canonical crate registry.** A single scannable reference listing
  every workspace crate with its purpose, category, and CLI-namespace ownership. It
  replaces the removed per-directory `SUMMARY.md` convention at the crate level; each
  crate's `Cargo.toml` `description` remains the maintainable source of truth.

### Removed

- **The `SUMMARY.md` per-directory convention and its enforcing native rules
  (`missing-summary`, `stale-summary`) were removed.** The convention was
  high-friction and chronically stale, so the pre-commit hook no longer requires a
  `SUMMARY.md` in every directory, and `normalize rules run --type native` /
  `normalize ci` no longer emit `missing-summary` or `stale-summary` findings. All
  in-repo `SUMMARY.md` files were deleted. Any `[rules.rule."stale-summary"]` /
  `[rules.rule."missing-summary"]` entries in a project's `.normalize/config.toml`
  are now inert and can be removed.

### Changed

- **Internal: the `sessions` command surface moved into a new `normalize-sessions`
  crate.** The `#[cli] SessionsService`, all session report structs, and their
  `OutputFormatter` impls now live in `normalize-sessions`; the main `normalize`
  crate mounts it in one line (the "crate owns its subcommand" pattern used by
  `normalize-budget`/`normalize-cfg`). This is a pure restructure — `normalize
  sessions` behaviour, flags, and output are unchanged. The optional sessions web
  UI is still gated behind the `sessions-web` feature (now
  `normalize/sessions-web` → `normalize-sessions/sessions-web`).

- **The default build no longer bundles libsql's remote/replication stack.** normalize uses
  only local libsql databases, so the stock build now pulls `libsql` with `core`-only features.
  This drops `tonic`, `tonic-web`, `libsql_replication`, and the transitive duplicate
  `axum 0.6`/`hyper 0.14`/`h2 0.3`/`tower-http 0.4` (~40 crates) from the default dependency
  graph. Remote/replicated sqld is now opt-in via the new `remote-sqld` feature
  (`cargo build --features remote-sqld`).

### Fixed

- **Verb services no longer reset unrelated global config sections, and now all honor
  global config.** The taxonomy-inversion verb services each hand-rolled their own
  `config.toml` loader. Three of them (`graph`, `architecture`, `similarity`) did a
  whole-**struct** replace: a project `.normalize/config.toml` that omitted a section
  (e.g. `[index]`) silently reset the corresponding global setting back to its default.
  Others (`filter aliases`, `budget`, `ratchet`, and the `structure`/`rules` walk config)
  ignored the global `config.toml` entirely. All now route through the new shared
  `normalize-config-paths` loader, which applies **per-section last-wins** precedence —
  the whole `[section]` from the project overrides the global one when present, and the
  global one is kept when the project omits it — exactly matching the main crate's
  `NormalizeConfig::load`. Internal refactor with a behavior fix; no CLI surface change.

- **Standalone `normalize-facts structure` now honors `NORMALIZE_INDEX_DIR`.** Its
  `FactsCliService` previously hardcoded `<root>/.normalize/index.sqlite`, so with
  `NORMALIZE_INDEX_DIR` set it read/wrote a different index than `normalize view graph`
  and the main `normalize structure`. It now resolves the index path via the shared
  `normalize_facts::get_normalize_dir`, so all index consumers agree on one location.

- **`normalize jq` is functional again.** Every filter previously failed with
  `compile error: undefined Filter`. This was **not** a version-mismatch problem —
  the jaq versions were already correct and coherent (jaq-core 3.1.0, jaq-std 3.0.1,
  jaq-json 2.0.1, the same set the working `--jq` path uses). The real cause: the
  vendored jq CLI was adapted from jaq 3.0.0-beta, and when jaq-core 3.1.0 moved the
  core builtins into `jaq_core::defs()`/`jaq_core::funs()`, the vendored code kept
  chaining only `jaq_std`/`jaq_json` and never registered the core builtins — so
  every filter compiled as an undefined filter. Fixed by registering
  `jaq_core::defs()`/`jaq_core::funs()` in the compiler (matching server-less-core's
  working `--jq` path); the same fix was applied to the `sessions analyze --jq` path.
  As a minor cleanup, the stale `*-beta` version pins were tidied to the release
  triple (jaq-core 3.1.0, jaq-std 3.0.1, jaq-json 2.0.1), but that was cosmetic, not
  the fix.

- **Daemon no longer fires phantom config reloads on file reads.** The daemon's
  file-watch dispatch loop treated inotify `Access(Open)` events (pure reads) on
  `.normalize/config.toml` as config changes. Because the daemon reads config.toml
  constantly while indexing and priming, its own reads triggered spurious config
  reloads (each emitting an `IndexRefreshed { files: 0 }` event and needless
  reprime churn). The dispatch loop now ignores read (`Access`) events entirely;
  real edits still arrive as `Create`/`Modify`/`Remove`.

- **`normalize init` now seeds a `[walk] exclude` section** in the generated
  `.normalize/config.toml` — the baseline (`.git/`, `.normalize/`) plus any
  auto-detected scratch dirs present in the project (e.g. `.claude/worktrees/`,
  Claude Code agent worktrees). This restores behavior that had been stranded in
  a dead-except-tests code path (`commands/init.rs::run_init`) since 2026-03-07
  and so never shipped from the live command. The dead `run_init` is removed and
  its config-seeding logic now lives in the served `init` command. `--dry-run`
  previews the seeded excludes without writing.

### Added

- **Buildable `--no-default-features` core** — `cargo build -p normalize --no-default-features`
  (no `cli`/`serve`/`daemon`) now compiles: the bare library is the reusable surface with the
  entire CLI service layer gated out. Previously this failed to compile because two grammar
  auto-install code paths in `commands/` referenced the cli-gated `service` layer unconditionally;
  they are now behind `cli`, where they belong. Library embedders can depend on the core without
  pulling the CLI, serve-transport, or daemon stacks. Guarded in CI so it can't regress.

- **`daemon` feature flag** — the background daemon **server** (multi-root file watcher +
  incremental index refresh, Unix-only) is now gated behind a `daemon` feature (`default = true`,
  so the stock binary is unchanged). The feature pulls the `notify` filesystem watcher, now
  `optional` — a build without `daemon` drops it from the dependency tree entirely. The daemon
  **client** stays always-compiled (on Unix): edit/context service flows still push change
  notifications, and with the server gated out they transparently fall back to the no-daemon
  path (identical to the daemon simply not running). `normalize daemon run` built without the
  feature prints a clear "requires the 'daemon' feature" message and exits non-zero. This
  completes the capability-surface feature pass (serve transports + daemon).

- **Serve transport feature flags** — the `normalize serve` transports are now individually
  gated capability surfaces: `lsp` (LSP/`tower-lsp`), `http` (HTTP REST + OpenAPI/`axum` +
  `utoipa`), and `mcp` (MCP/`rmcp`), with a `serve` umbrella that enables all three. All are
  `default = true` (via `serve` in the default feature set), so the stock binary ships LSP +
  HTTP and — new in this release — the **MCP server** (previously opt-in behind `mcp`). Slim
  builds can drop any transport (e.g. `--no-default-features --features cli,lsp`); the serve
  dependencies (`axum` 0.8, `utoipa`, `tower-lsp`, `rmcp`) are now `optional` and only compile
  when their transport is enabled. Invoking a transport that was compiled out prints a clear
  "requires the '<feature>' feature" message to stderr and exits non-zero.

- **`normalize-git` crate** — new standalone crate (`crates/normalize-git`) consolidating all
  pure-Rust gix read operations previously duplicated across `normalize-budget`,
  `normalize-ratchet`, `normalize-semantic`, and the main `normalize` crate. Public API:
  `open_repo`, `read_blob_text`, `read_blob_bytes`, `walk_tree_at_ref`, `diff_base_to_head`,
  `FileChangeKind`/`FileChange`, `git_head`, `git_head_branch`, `git_commit_timestamps`,
  `git_log_timestamps`, `resolve_ref`, `resolve_merge_base`, `git_show`,
  `git_diff_name_status`, `git_ls_files`, `git_remote_origin_url`,
  `git_has_uncommitted_content_changes`, `git_summary_has_uncommitted_changes`,
  `git_last_commit_for_path`, `git_commit_count_for_path`, `git_file_churn_stats`,
  `git_author_commit_counts`, `git_activity_commits`, `git_per_commit_files`,
  `format_unix_date`, `run_in_worktree`. All dependent crates migrated in the same batch (B1
  of the CLI taxonomy migration).

### Changed

- **`normalize-analyze` crate renamed to `normalize-rank`.** The crate never held analysis
  logic — it is the shared rank/render layer (`Entity` trait, `RankEntry`, `RankStats`,
  `rank_pipeline`, `format_ranked_table`, `truncate_path`). The old name oversold and
  miscategorized it. Consumers must update the dependency name (`normalize-analyze` →
  `normalize-rank`) and Rust paths (`normalize_analyze::` → `normalize_rank::`). Crate count
  unchanged (still 44 published crates).

### Fixed

- **Circular-dependency detection (`normalize view graph`) now works.** SCC computation
  (`normalize-graph::tarjan_sccs`/`find_sccs`) silently returned no clusters even for real
  cycles due to a frame-ordering bug in the iterative Tarjan: the root-check sentinel was
  pushed onto the LIFO work stack after the child frames, so it ran before children
  propagated their lowlinks and every SCC collapsed to a singleton. The sentinel is now
  pushed first (popped last), so cycles are detected correctly. Added a full SCC test suite;
  `find_bridges` was audited for the same defect and confirmed correct.

- **Import-graph commands no longer silently succeed with an empty result when the import
  graph is empty.** `view graph`, `view dependents`, `view import-path`, `rank imports`,
  `rank depth-map`, `rank layering`, and `analyze architecture` now exit non-zero with an
  actionable message (`Run \`normalize structure rebuild\` …`) when the index contains no
  import data, instead of returning a zeroed/empty report with exit 0 (a hard-constraint
  violation). The guard is centralized in `index::require_import_graph` and keys on the raw
  `imports` row count, so a populated index with a genuinely-empty *query* (e.g.
  `view import-path A B` with no path between them) still exits 0 as before.
- **Errors are now structured under `--json`/`--jsonl`/`--jq`.** Service-layer failures emit
  `{"error": "<message>"}` on stdout (exit non-zero) for programmatic consumers, instead of
  plain text on stderr. (server-less generic CLI error path.)
- **`rules show <id>` now resolves native rules.** IDs that appear in `rules list` but live in
  the native-rules registry (e.g. `stale-summary`, `missing-summary`, `ratchet/*`, `budget/*`)
  previously reported `Rule not found`; `rules show` now searches syntax, fact, **and** native
  rules — the same set `rules list` enumerates.
- **`structure packages` no longer emits an empty result.** When no package ecosystems are
  detected it now prints an explicit message (text) instead of a bare/blank line; `--json`
  continues to emit `{"ecosystems": []}`.
- **`--pretty` now works on 8 commands where it was silently inert.** `sessions stats`,
  `sessions subagents`, `analyze architecture`, `analyze cross_repo_health`, `rank files`,
  `rank size`, `rank ceremony`, and `rank contributors` advertised `--pretty` in `--help` but
  fell back to plain text — the flag never reached the renderer. They now produce the rich
  colored output (`--compact` and TTY auto-detection likewise resolve correctly, against the
  command's target root).
- **Guide bodies corrected**: 27 stale `normalize analyze <X>` examples updated to their
  current locations (`rank`, `syntax`, `view`, `trend`). The commands moved in earlier
  releases but guide text lagged. A new regression test (`guide_links.rs`) now catches
  this class of staleness automatically by resolving every `normalize <…>` example
  against the live CLI command tree.

### Added

- **`--dry-run` on mutating commands that lacked it** (CLAUDE.md hard-constraint
  remediation, audit T1-2). Each previews what would change and writes nothing:
  - `edit redo` (mirrors the existing `edit undo --dry-run`; fixes the undo/redo asymmetry).
  - `rules run --fix --dry-run` — lists every issue that would be fixed, per file, without
    applying any edits.
  - `rules add`, `rules update`, `rules remove` — preview which rule files would be
    written/deleted (downloads are still performed to compute the preview, but nothing is saved).
  - `rules setup` — walks the enable/disable decisions without writing `config.toml`.
  - `ratchet add`, `ratchet update`, `ratchet remove` — preview baseline config changes.
  - `budget add`, `budget update`, `budget remove` — preview budget config changes.
  - `kg write` — preview unit writes and deletes (including the destructive `null`-transform
    delete) without touching the knowledge graph.
  - `sessions mark`, `sessions unmark` — preview reviewed-list changes.
  - `structure rebuild` — reports the rebuild scope (full vs incremental, content types,
    root, filters, target index path) without opening or writing `.normalize/index.sqlite`.
  - The dry-run state is reflected in the typed report (`dry_run` field) for programmatic
    consumers, not just the text output.

### Changed

- **Adopted server-less 0.6 (CLI capability-wiring invariant).** Global `--pretty`/`--compact`
  flags are now delivered through a single `CliGlobals` sink per service instead of per-method
  parameters, removing a class of silently-inert flags. `normalize-ratchet`, `normalize-budget`,
  and `package` no longer carry a private `--pretty` advertisement (they have no distinct pretty
  output); `--pretty` remains available as a root-level global. Subcommand `--help` now lists
  `--manual` and shows `[possible values: …]` for enum flags (server-less 0.6).

- **`normalize rank` text output is converging on one house style** (documented in
  `docs/cli-design.md`, "Rank output house style"). First wave of the migration:
  - `rank complexity` now renders a single auto-width table with a `Risk` column
    (Low/Moderate/High/Critical) instead of `### Critical` / `### High Risk`
    subsections, and folds its summary stats into the `#` title
    (`# Complexity — 30 functions, avg 2.4, max 9, 0 critical, 0 high`) rather than a
    key-value preamble block. The risk-band thresholds moved to `--help`.
  - `rank ownership` and `rank coupling` dropped their trailing footnotes; the
    bus-factor and confidence-formula explanations moved into each command's `--help`.
    Column headers are now spelled out (`Bus Factor` not `BF`, `Authors` not `Auth`,
    `Shared Commits` not `Shared`, `Confidence` not `Conf%`), and the Top Author
    column is no longer mid-string truncated.
- **`normalize rank` house-style migration — wave 2:**
  - `rank length` now renders an auto-width table with `Lines`, `Risk`, and `Function`
    columns (dropping `### Too Long`/`### Long`/`### Medium` subsections and the
    `N lines` unit suffix inside values). The `Risk` column uses shared `RiskTier`
    vocabulary (Low/Moderate/High/Critical). Summary stats are inline in the `#` title
    (`# Function Length — 56 functions, avg 13.5, max 172, 2 too long, 1 long`).
  - `rank test-gaps` now renders an auto-width table with a `Risk` column and spelled-out
    headers (`Risk Score`, `Risk`, `Function`, `Location`, `Complexity`, `Callers`, `Lines`).
    The hand-rolled fixed-width columns and 24/36-char path truncation are gone. Title
    follows the `# Name — stat, stat` spec.
  - `rank test-ratio` title fixed to the standard `# Test/Impl Ratio — stat, stat` shape
    (was `# Test/Impl Ratio: path — …`). Diff mode now uses `# Test/Impl Ratio Diff vs
    <ref>` prefix. A `format_pretty()` implementation was added.
  - `rank imports` column headers corrected to title-case: `Fan-In` (was `Fan-in`),
    `Imported Names` (was `Imported names`).
  - `rank files`'s `## By Language` section is now rendered via `format_ranked_table`
    (`Language`, `Lines` columns) instead of a hand-rolled `N lines  Lang` format.
    `format_pretty()` was added.
- **`normalize rank` house-style migration — wave 2, batch C:** five hand-rolled-table
  offenders converted to `RankEntry` + `format_ranked_table`:
  - `rank module-health`: preamble key-value block (`Root:`, `Modules scored:`) folded
    into the `#` title. Table migrated from hand-rolled fixed-width columns to
    `format_ranked_table`; `RankEntry` implemented on `ModuleHealthEntry`. Column headers
    title-cased and spelled out (`Score`, `Test`, `Uniqueness`, `Density`, `Ceremony`,
    `Logic`, `Lines`, `Module`). Two-space row indentation dropped. `format_pretty()`
    now uses `pretty_ranked_table` with score-based tier coloring.
  - `rank call-complexity`: three hand-rolled sections (`Top Amplified`, `Highest
    Reachable CC`, `By Module`) converted to `format_ranked_table` calls. Abbreviated
    headers expanded (`amplif` → `Amplification`, `reach#` → `Reachable Count`,
    `avg_amp` → `Avg Amplification`, `max_reach` → `Max Reachable CC`). The `x` suffix
    moved from value cells to the `Amplification` / `Avg Amplification` column values
    (kept as unit suffix on the value string, matching convention). Summary stats folded
    into the `#` title. `format_pretty()` added via `pretty_ranked_table` with
    amplification-based tier coloring on the Top Amplified section. Formula explanations
    moved to `--help`.
  - `rank ceremony`: key-value preamble block (`Interface impl methods`, `Inherent/class
    methods`, `Free functions`) folded into the `#` title as inline stats. `## By
    Language` section migrated from a hand-rolled three-column format to
    `format_ranked_table` with `Ratio`, `Interface Impl`, `Total`, `Language` columns.
    `format_pretty()` added via `pretty_ranked_table`.
  - `rank hotspots`: title now `#`-prefixed. Table converted from hand-rolled fixed-width
    columns with 48-char path truncation to `format_ranked_table` (auto-width, no
    truncation). Footer formula footnotes moved to `--help`. `format_pretty()` added.
  - `rank contributors`: all three sections (`Author Summary`, `Repo Summary`, `Author
    Overlap`) given `#` titles and converted from hand-rolled fixed-width tables to
    `format_ranked_table`. `BF` abbreviation expanded to `Bus Factor`. `format_pretty()`
    added via `pretty_ranked_table`. Bus Factor explanation moved to `--help`.
- **`normalize rank` house-style migration — wave 2, batch B:** raw `\x1b[...]` escape
  sequences replaced with `nu_ansi_term` throughout four commands:
  - `rank surface` `format_pretty()` replaced with `pretty_ranked_table`.
  - `rank depth-map` `format_pretty()` replaced with `pretty_ranked_table`.
  - `rank layering` `format_pretty()` replaced with `pretty_ranked_table`; abbreviated
    column headers expanded to spelled-out title-case (`Down` → `Downward`,
    `Up` → `Upward`, `Self` → `Same Layer`).
  - `rank density` preamble key-value block (`Root:`, `Files analyzed:`,
    `Compression ratio:`, `Token uniqueness:`) folded into the `#` title as inline
    stats. Precision inconsistency fixed: both overall stats and table columns now use
    `.3` decimal places consistently (was `.2` in the preamble, `.3` in the table).
    `format_pretty()` replaced with `pretty_ranked_table`. Metric explanations moved
    to `--help`.
- **`normalize rank` house-style migration — wave 2, batch D (final):** remaining 6
  subcommands brought to spec:
  - `rank budget`: numbers are now bare integers throughout (no thousands commas, no `K`
    suffix on module line counts). Title changed to `# Line Budget — N lines, root`.
    `format_pretty()` replaced: category table rendered via `pretty_ranked_table` with
    per-category colors, followed by a bar-chart distribution section.
  - `rank duplicate-types`: `#` title added with inline stats (`files scanned`, `types`,
    `pairs`, `min overlap`); the key-value preamble block is gone. `To suppress:` command
    hint removed from the body (guidance belongs in `--help`).
  - `rank size`: title changed to `# Code Size — N lines, root` (no trailing `\n`/extra
    blank line). `format_pretty()` added (bold title + tree body via `nu_ansi_term`).
    Tree body kept as-is (hierarchical, not a table).
  - `rank duplicates`: `#` title added with inline stats (`groups/pairs`, `files scanned`,
    `items analyzed`, `threshold` when applicable). `format_pretty()` title updated to
    match.
  - `rank uniqueness`: key-value preamble (`Root:`, `Files analyzed:`, `Functions
    analyzed:`, etc.) folded into the `#` title. `format_pretty()` now uses
    `pretty_ranked_table` for the modules section with uniqueness-ratio coloring.
  - `rank fragments`: raw `\x1b[...]` escape codes replaced with `nu_ansi_term`
    throughout `format_pretty()`. Column headers spelled out in title-case (`Total Lines`
    not `TotalLn`, `Avg Lines` not `AvgLn`). Title changed to `# Fragment Analysis —
    stat, stat, …` format. Fixed hardcoded column widths in `format_text()`.
- **`normalize rank` house-style migration — wave 3 (post-audit fixes):** eight remaining
  deviations identified by the 2026-06-16 independent audit are now resolved:
  - `rank hotspots` title now includes inline stats (`# Git Hotspots — N files, top score
    S, max churn C`); the parenthetical descriptor `(high churn)` is dropped (context
    belongs in `--help`). The recency variant retains a brief qualifier in the command
    name: `# Git Hotspots (recency-weighted) — …`.
  - `rank coupling` title now includes inline stats (`# Temporal Coupling — N pairs, max
    confidence P%`); the parenthetical `(files that change together)` is gone.
  - `rank ownership` title now includes inline stats (`# File Ownership — N files, avg bus
    factor F, N single-author`); the parenthetical `(git blame)` is gone.
  - `rank contributors` gains an outer command-level title with aggregate stats
    (`# Contributors — N authors, N repos, N commits`) ahead of the sub-section tables;
    the three sub-section headers are demoted from `#` to `##`.
  - `rank call-complexity` column headers: `Local CC` → `Local Complexity`, `Reachable CC`
    → `Reachable Complexity`, `Max Reachable CC` → `Max Reachable Complexity` (CC was
    unexplained in output; spelling out avoids the ambiguity).
  - `rank uniqueness` column header: `Fns` → `Functions`.
  - `rank ceremony` per-file column header: `Impl` → `Implementations`.
  - `rank density` column header: `Compress` → `Compression`.
  - `rank test-ratio` title word and column header: `Impl` → `Implementation`; full title
    is now `# Test/Implementation Ratio — …`.
  - `rank duplicates` suppression lines no longer embed CLI flag guidance (`use
    --include-trait-impls to show`); the guidance moved to the `--help` doc comment. The
    factual `Suppressed: N …` counts remain in the output body.

- **`budget measure` and `budget add` flag `--base-ref` renamed to `--diff-ref`.**
  The old name was inherited from an earlier draft; `--diff-ref` correctly describes
  the flag — it specifies the git ref to diff against when measuring line/function
  growth. Behaviour is unchanged; only the flag name changed.

### Fixed

- **`trend complexity/length/density/test-ratio` commands now work when historical
  commits contain a stale `[embeddings]` config section.** The config loader
  previously called `process::exit(1)` on any config containing the removed
  `[embeddings]` section. Spawned git worktrees created by `trend` commands check
  out historical `.normalize/config.toml` files that may still have this section;
  the hard abort caused all four metric-trend commands to fail entirely.
  The check is now a recoverable warning — the section is silently ignored by serde
  since it no longer appears in `NormalizeConfig` — and the command continues.

- **Usage strings no longer show `normalize.elf` in the installed release binary.**
  `main.rs` now rewrites `argv[0]` to its `file_stem()` before passing to clap, so
  usage lines always print `normalize` regardless of the on-disk binary name (which is
  `normalize.elf` in the musl-loader release layout).
- **CommonJS `require()` imports and re-exports now extracted via `.scm` queries
  for JavaScript, TypeScript, and TSX.** Previously JS/TS/TSX bypassed the
  language-agnostic `.scm` path via a hand-rolled AST walker; the walker handled
  imports, exports, and re-exports but only for those three languages. All patterns
  are now in `javascript.imports.scm`, `typescript.imports.scm`, and
  `tsx.imports.scm`: ES6 `import` statements, CommonJS `require()` (simple binding,
  shorthand destructured, aliased destructured, bare side-effect), and `export …
  from` re-exports (named, wildcard `*`, namespace `* as ns`). TSX now also
  extracts re-exports (it previously lacked those patterns). No behavior change for
  ES6 imports; `require()` and re-export extraction now also benefit from the same
  `.scm`-driven improvements applied to other languages.
- **`syntax query` top-level alternation `[...]` now returns correct matches.**
  Queries whose entire pattern is a top-level tree-sitter alternation (e.g.
  `[(identifier) @i (line_comment) @c]`) previously returned 0 matches silently
  because `is_sexp_pattern()` only checked for a leading `(`, causing the query
  to be mis-dispatched to ast-grep which silently no-ops on S-expression input.
  `is_sexp_pattern()` now also recognises a leading `[` as an S-expression pattern.
  Nested alternations (e.g. `(call_expression [(identifier) @a (string) @b])`) were
  unaffected and continue to work.
- **Daemon native-rules refresh no longer builds an unbounded backlog.** The
  daemon watched each repo's `.git/index` and pushed the root into an unbounded
  channel on every change; under heavy git churn the producer (~5/s) outran the
  consumer (~0.9/s), building a backlog (~57k deep in one observed case) that
  pegged ~2 cores for hours after activity stopped. Because each native refresh
  re-reads the root's current on-disk state, repeated refreshes of the same root
  are redundant. The channel is replaced by a per-root coalescing set ("latest
  wins") so the backlog can never exceed the number of watched roots regardless
  of churn — coalescing is exact (identical final index), not lossy.
- **Daemon spin detector now catches `.git/index`-driven runaways.** The
  existing detector only fired when a refresh's changed-set overlapped the root's
  own `.normalize/` state dir, so a `.git/index`-driven backlog (paths outside
  `.normalize/`) never tripped it. A second signal flags a root when native-rules
  refresh density is high *and* the coalescing queue is not draining, and the
  dispatch loop now applies per-root spin backoff to both the full-refresh and
  native-refresh paths.
- **Daemon diagnostics writes no longer fail with SQLite errors.** Fixed
  `table daemon_diagnostics has no column named issues_blob` (the diagnostics
  tables are now self-healed at index open if a stale column shape is detected)
  and `cannot start a transaction within a transaction` (every `BEGIN…COMMIT`
  block in the structural index now rolls back on error and clears any leaked
  transaction before starting a new one, instead of leaving the reused connection
  wedged after a mid-transaction failure).
- **`normalize daemon stop` now removes the socket and lock files.** Graceful
  shutdown previously left `~/.config/normalize/daemon.lock` and the socket on
  disk; both are now removed before exit. (The OS already released the advisory
  flock on process exit, and startup tolerates a stale lock file from a crashed
  daemon — this is a cleanliness fix.)

### Changed

- **`normalize docs` bodies are now source-native with a `doc_format` tag.**
  The doc body is stored verbatim in `doc_body` alongside a `doc_format`
  (`markdown` / `rst` / `html` / `plaintext`); rendering to display Markdown
  moved to the output layer instead of being precomputed at fetch time, so
  `--json` consumers receive the raw body and choose their own rendering. Rust
  `///` docs are `markdown`, docs.rs docblocks are `html` (converted on
  display), and Go/Python docstrings are `plaintext`. The knowledge-graph cache
  key prefix changed from `docs-cargo-` to `docs-rust-…` (language-derived),
  invalidating previously-cached doc units — they regenerate on next fetch.

- **`normalize kg` collapsed to 3 primitives: `read`, `write`, `walk`.** The 11-verb surface (create/get/set/append/delete/link/unlink/edges/query/neighbors/show) is replaced by three indivisible operations. `write` accepts a jq transform (null = delete, object = put/patch); `read` accepts an id or `-q` jq predicate; `walk` does BFS traversal via a jq expression that extracts link target IDs. Embedded jq via the `jaq` crate — no external jq dependency. `--depth N` and `--include-start` on `walk`.

- **Move graph-substrate design and thesis docs into the kg knowledge graph** (units: `graph-substrate-design`, `graph-substrate-thesis`). Originals removed from `docs/design/` and `docs/introspection/`. Linked by a `derived-from` edge; anchor metadata preserves prior paths. See `normalize kg read graph-substrate-design` and `normalize kg read graph-substrate-thesis`.

- **`normalize kg` edge storage moved from shared log to per-unit frontmatter.** Outgoing edges are now stored in each source unit's `links` YAML frontmatter field (`[{kind, to, metadata?}]`) instead of a shared append-only `edges.jsonl` log. Per-unit ownership makes branches that add edges to different units merge cleanly. On first use, any existing `edges.jsonl` is auto-migrated and renamed to `edges.jsonl.migrated-v0`.

### Added

- **Refactoring engine (extract-function / add-parameter / inline-variable /
  introduce-variable) now supports more languages.** In addition to Rust, Python,
  JavaScript, TypeScript, and TSX, the following languages gained both a
  `<lang>.refactor.scm` structural-classification query and a `RefactorCodeGen`
  source-synthesis implementation: Go, Java, Ruby, Lua, Kotlin, Swift, Dart, C#,
  PHP, Scala, Groovy, Visual Basic, Zig, D. (Swift add-parameter and Dart
  add-parameter call-site rewriting are limited by their grammars, and VB
  reassignment detection is limited by grammar ambiguity; see TODO.md.)

- **`normalize docs` now supports Go and Python**, in addition to Rust. Symbol
  documentation is resolved from local source first (Go module cache /
  `$GOMODCACHE`, Python venv `site-packages`) and, for uninstalled packages,
  from the upstream package source archive — the Go module proxy
  (`{module}/@v/{version}.zip`) and the PyPI sdist — rather than scraping a docs
  site. Symbol syntax is ecosystem-specific: Rust `crate::path::Sym`, Go
  `import/path#Sym` or `pkg.Sym` (e.g. `fmt.Println`), Python `pkg.Sym`.

- **`--ecosystem`/`-e` flag on `normalize docs`** to select or disambiguate the
  ecosystem. When omitted, the ecosystem is auto-detected from the working
  directory; the command errors clearly when none or more than one docs-capable
  ecosystem is present.

- **Daemon logs to a file and self-detects spin loops.** Auto-started daemons previously ran
  with stdout/stderr connected to `/dev/null`, so all `tracing` output — including the runaway
  re-index "spin" that burned CPU for hours — was silently discarded. The daemon now routes its
  logs to `~/.config/normalize/daemon.log` (same dir as the socket/lock; honors
  `NORMALIZE_DAEMON_CONFIG_DIR`) when auto-started; foreground `daemon run` still logs to the
  terminal. In addition, the daemon now watches for the spin signal directly: when a refresh's
  changed-file set overlaps the root's own index/state directory at high density (≥5 refreshes in
  10s), it flags the root, backs off refreshes for that root for 30s (per-root, never global),
  emits a WARN, and records a structured spin warning surfaced by `normalize daemon status`.
  Indexing is never silently dropped — backoff plus a loud, visible warning only.

- **`normalize kg` knowledge graph** — new `normalize-knowledge-graph` crate with v0 primitives: unit CRUD (`create`/`get`/`set`/`append`/`delete`), edge management (`link`/`unlink`/`edges`), and query/traversal (`query`/`neighbors`/`show`). Filesystem-backed in `.normalize/kg/` with YAML frontmatter units and per-unit `links` arrays. Dotted-path metadata matching (e.g. `--match anchors.symbol=Frobnicator`). BFS neighbor traversal at configurable depth.

### Fixed

- **Daemon no longer spins on projects with a `config.toml` that omits `[walk]`.** When
  a project has a `.normalize/config.toml` with no `[walk]` section, the walker previously
  resolved to an empty `WalkConfig` (bypassing the bootstrap defaults), descended into
  `.normalize/`, mutated `index.sqlite`, and looped forever at ~22% CPU. Fixed by adding
  `WalkConfig::with_daemon_baseline()` — called in all three daemon walk-config load paths
  (`normalize/src/index.rs`, `normalize-facts/src/service.rs`,
  `normalize-rules/src/runner.rs`) — which unconditionally ensures `.git/` and
  `.normalize/` are in the exclusion list regardless of config file presence.

- **`normalize kg write/walk` jq expressions now use `.metadata.links` consistently.**
  Previously, jq transforms saw `links` as a top-level field (separate from `metadata`)
  so `.metadata.links += [...]` would silently discard changes and `.metadata.links[].to`
  would fail with a null-iteration error on units with no links. The jq-facing JSON
  representation now always embeds `links` inside `metadata` as an array (empty when no
  links exist), matching the on-disk YAML frontmatter format.

- **`normalize kg` build: tree-sitter removed from flake devShell `buildInputs`.**
  `tree-sitter` was in `buildInputs`, causing NixOS to add its include path to
  `NIX_CFLAGS_COMPILE` which then leaked into `rust-lld`'s input list as a bare path,
  producing "cannot open .../include: Is a directory" linker errors. Moved to PATH
  via `shellHook` (same treatment as `musl.dev` in the prior fix).

- **`normalize sessions ... --all-projects` now honors `CLAUDE_SESSIONS_DIR`.** The
  `list_all_project_dirs` helper previously hardcoded `~/.claude/projects`, so
  `--all-projects` ignored the env var that the rest of the session machinery
  respects. `LogFormat` now exposes a `projects_root()` method (defaulting to
  `None`); `ClaudeCodeFormat` overrides it to return `$CLAUDE_SESSIONS_DIR` when set.

### Fixed

- **Debug binary bloated by ~114MB of DWARF.** `.cargo/config.toml` declared
  `[profile.dev] debug = 1` which silently overrode `Cargo.toml`'s `debug = 0`, injecting
  ~120MB of debug info into the dev binary (259MB → 145MB). Consolidated all profile
  settings into `Cargo.toml` as the single source of truth, removed the conflicting
  profile blocks from `.cargo/config.toml`, and merged in the useful `[profile.dev.package."*"]
  opt-level = 2` setting. Also removed a duplicate `[profile.release] strip` declaration
  (equivalent values in both files).

### Changed

- **Dev profile: dep optimization lowered from `opt-level = 2` to `opt-level = 1`.**
  Measured: clean build drops from ~79s to ~61s (23% faster), binary shrinks from 145MB
  to 141MB, runtime overhead is ~20ms on heavy workloads (imperceptible for CLI use).
  `opt-level = 0` was also tested but 4x-ed runtime (1.2s vs 0.3s on `rank complexity .`),
  unacceptable for a dogfooded tool.

## [0.3.2] - 2026-05-10

### Fixed

- **musl release binary now runs on NixOS and non-FHS distros.** The bundled
  `runtime/libgcc_s.so.1` was previously Ubuntu's glibc-linked copy, which
  depends on `ld-linux-x86-64.so.2` — absent on NixOS. The release workflow
  now sources `libgcc_s.so.1` from Alpine Linux (a musl-based distro), so the
  library depends on `libc.so` (musl) instead. The zig/cargo-zigbuild approach
  introduced to work around this is reverted; the build uses `musl-gcc` again.

### Changed

- **`normalize context --help` now shows comprehensive inline reference.** The help output
  includes frontmatter format, `--match` dot-path syntax, `--stdin`/`--prefix` JSON injection,
  `--file` structured file loading, and examples. Previously the description was a one-liner.

### Fixed

- **`normalize context --help` no longer shows a duplicate `context` subcommand.**
  The default action method was named `context` (same as the parent service), causing
  `normalize context context` to appear in help output. The method is now hidden from
  the subcommand list (`#[cli(hidden)]`); `normalize context` continues to work as
  the default action with all flags hoisted to the parent command.

- **`cargo xtask build-grammars --cc "zig cc -target x86_64-linux-musl"` now works.**
  The `--cc` argument is split on whitespace so compound compilers like `zig cc -target
  x86_64-linux-musl` are correctly parsed into program + arguments. Previously `Command::new`
  was called with the entire string as the binary name, causing "No such file or directory"
  for every grammar. zig's lld linker also requires `--allow-shlib-undefined` instead of
  `--unresolved-symbols=ignore-in-shared-libs`; the xtask now detects zig cc and emits the
  correct flag.

- **Grammar ABI mismatch after `normalize update`.** `ensure_grammars_first_use` now
  reads the `.installed-version` stamp and compares it against the running binary's
  version. If they differ (e.g. after a self-update), the stamp is deleted and grammars
  are re-downloaded for the current binary before any command runs. Previously, an
  existing stamp caused the check to short-circuit unconditionally, leaving stale 0.2.x
  `.so` files loaded by a 0.3.x binary.
- **`normalize update` now invalidates the grammar stamp** immediately after replacing
  the binary, so the next invocation triggers a grammar re-download even if the process
  exits before `ensure_grammars_first_use` runs.
- **Friendly error for removed `[embeddings]` config key.** Loading `.normalize/config.toml`
  now pre-checks for `[embeddings]` (removed in 0.3.0) and exits with a clear migration
  message instead of a generic parse error.

### Added

- **`normalize edit extract-function <file> --lines <start>-<end> --name <name> [--apply]` command.** Extracts a line range from a function into a new function using CFG liveness analysis. Infers parameters (variables live into the region from outside) and return values (variables defined inside the region and live after it) via backward-dataflow fixed-point over the facts index. Checks `cfg_effects` for async, generator, defer, and acquire/release semantics; emits warnings for defer crossing boundary, unbalanced resource lifetime, and escaping exception edges. Generates language-appropriate source for Rust, Python, Go, TypeScript/JavaScript, and Java. Default is dry-run; `--apply` writes the changes. Requires `normalize structure rebuild`.

- **CFG Phase 4: type-refined exception flow.** `Edge` now carries `exception_type: Option<String>` for `EdgeKind::Exception` edges (None = conservative/unknown; `Some("T")` = typed). The CFG builder captures `@cfg.exit.throw.type` and `@cfg.try.catch.type` from `.cfg.scm` queries to emit typed exception edges. Exception edges in `build_try` are emitted per catch type; `ExitThrow` edges carry the thrown type.
- **Exception type captures in 5 languages.** Java: thrown type from `object_creation_expression.type`; catch type from `catch_formal_parameter/catch_type/type_identifier` (handles multi-catch `IOException | SQLException`). Python: thrown type from `raise_statement/call.function`; catch type from `except_clause/identifier` (single) and `except_clause/as_pattern/tuple/identifier` (multi). JavaScript/TypeScript/TSX: thrown type from `throw_statement/new_expression.constructor`; catch clauses are untyped (catches all). C++: thrown type from `throw_statement/call_expression.function` (`identifier` or `qualified_identifier`); catch type from `catch_clause/parameter_list/parameter_declaration.type`. C#: thrown type from `throw_statement/object_creation_expression.type`; catch type from `catch_clause/catch_declaration.type`.
- **`exception_type` column in `cfg_edges` SQLite table.** Nullable TEXT column added to `cfg_edges`. Schema version bumped to 15. Both `refresh_call_graph` and `reindex_files` paths updated.
- **`CfgEdgeFact.exception_type` field.** `cfg_edge` Datalog preamble relation extended to 7 fields: `cfg_edge(file, func, func_line, from, to, kind, exception_type)`. `liveness.dl` updated to use the 7-field form (`_, _` for the two new wildcards). `relations.add_cfg_edge` gains the `exception_type` parameter. Both `facts.rs` and `runner.rs` now load `all_cfg_edges()` from the index into `Relations`.
- **`exception_flow.dl` builtin Datalog rule.** Derives `exception_reaches(file, func, func_line, throw_block, catch_block, type)`, `unhandled_exception(file, func, func_line, throw_block, type)`, and `can_throw(file, func, func_line)`. Disabled by default; enable with `normalize rules enable exception_flow`.
- **Mermaid renderer shows exception type on edges.** Exception edges now render as `b3 -->|"exception: IOException"| b5` when a type is known, and `b3 -->|"exception"| exit` when conservative.
- **`normalize analyze exceptions <file> [--function <name>]` command.** Reports throw sites with their exception type and the catch clauses they route to. Flags unhandled throws (escaping to function exit). Shows catch clauses with types and handled-throw counts (including "dead catch?" annotation for clauses that handle 0 throws). Requires `normalize structure rebuild`.
- **`Cfg::throw_edges()` helper.** Returns an iterator over all `EdgeKind::Exception` edges in the CFG.

- **CFG Phase 3: effects tracking.** `BasicBlock` now carries `effects: Vec<Effect>`. New `EffectKind` enum: `Await`, `Defer`, `Yield`, `Acquire`, `Release`, `Send`, `Receive`. New `BlockKind` variants: `Deferred`, `Acquire`, `Release`. New `EdgeKind` variants: `Suspend`, `Resume`. The builder collects `@cfg.effect.*` captures from `.cfg.scm` queries and assigns them to the enclosing block.
- **Effect queries for Rust, Python, TypeScript, JavaScript, Go.** `@cfg.effect.await` on `await_expression` (Rust, TS, JS) and `(await)` (Python). `@cfg.effect.yield` on `yield_expression` (TS, JS) and `(yield)` (Python). `@cfg.effect.acquire` on `with_statement` (Python). Go effect queries: `@cfg.effect.defer` on `defer_statement`, `@cfg.effect.send` on `go_statement` and `send_statement`, `@cfg.effect.receive` on unary `<-` expressions.
- **`cfg_effects` SQLite table.** New table in the structural index: `cfg_effects (file, function_qname, function_start_line, block_id, kind, byte_offset, line, label)`. Populated by `normalize structure rebuild`. Schema version bumped to 14.
- **`CfgEffectFact` Datalog relation.** New `cfg_effect(file, func, func_line, block, kind, line, label)` relation in `normalize-facts-rules-api`, exposed in the Datalog preamble and loaded in the `rules run` and `facts` pipelines.
- **`effects.dl` builtin rule.** Derives `async_function`, `defer_function`, `generator_function`, `resource_acquire`, `resource_leak` from `cfg_effect`. Disabled by default; enable with `normalize rules enable effects`.
- **`normalize analyze effects <file> [--function <name>]` command.** Reports suspension points, deferred calls, yields, resource acquisitions, and channel operations for functions in a file. Requires `normalize structure rebuild`.

- **`normalize analyze liveness <file> --function <name>` command.** Computes live-in and live-out variable sets per basic block using standard backward-dataflow liveness analysis. Requires the structural index (`normalize structure rebuild`). Returns a `LivenessReport` with per-block `BlockLiveness` entries showing which variables are live at block entry and exit.
- **CFG Phase 2: def/use captures.** `BasicBlock` now carries `defs: Vec<DefSite>` and `uses: Vec<UseSite>`. The builder recognises `@cfg.def`/`@cfg.def.name` and `@cfg.use`/`@cfg.use.name` captures from `.cfg.scm` queries and assigns them to the enclosing block. Rust, Python, and Go `.cfg.scm` files updated with variable definition captures.
- **CFG SQLite persistence.** Four new tables in the structural index: `cfg_blocks`, `cfg_edges`, `cfg_defs`, `cfg_uses`. Populated by `normalize structure rebuild` for all files whose language has a `.cfg.scm` query. Schema version bumped to 13.
- **Datalog CFG relations.** Four new relations in `normalize-facts-rules-api`: `cfg_block(file, func, func_line, block, kind)`, `cfg_edge(file, func, func_line, from, to, kind)`, `cfg_def(file, func, func_line, block, name)`, `cfg_use(file, func, func_line, block, name)`. Available in `.dl` rule files via the preamble.
- **`liveness.dl` builtin rule.** Registers standard backward-dataflow liveness (`live_in`/`live_out` derived relations) as a disabled-by-default built-in Datalog rule. Enable with `normalize rules enable liveness`.

- **`normalize cfg` command.** New `normalize-cfg` crate with a control flow graph builder and Mermaid renderer. `normalize cfg <file> [-f <function>]` builds a CFG from any file with a supported `.cfg.scm` query and renders it as a Mermaid `flowchart TD`. Data model: `Cfg`, `BasicBlock` (with `BlockKind`: Entry, Exit, Statement, Branch, LoopHead, LoopBody, LoopExit, Catch, Unreachable), `Edge` (with `EdgeKind`: Fallthrough, ConditionalTrue, ConditionalFalse, BackEdge, Break, Continue, Return, Exception). Rust, Python, and Go have bundled queries.
- **`GrammarLoader::get_cfg(name)`** in `normalize-languages`. Parallel to `get_complexity`, loads `.cfg.scm` query files from the grammar search path with fallback to bundled queries.
- **Rust CFG query (`rust.cfg.scm`).** Captures `if_expression` (branch + condition/then/else), `match_expression` (match + arms), `while_expression`/`for_expression` (loop + condition/body), `loop_expression` (unconditional loop + body), `return_expression`, `break_expression`, `continue_expression`, and `panic!`/`todo!`/`unreachable!` macros (throw). Snapshot tests for 6 fixtures: linear, branch, loop, nested, early_return, match.
- **Python CFG query (`python.cfg.scm`).** Captures `if_statement` (branch + condition/then/else), `match_statement`/`case_clause` (Python 3.10+), `for_statement`/`while_statement` (loop + condition/body), `try_statement`/`except_clause`/`finally_clause`, `return_statement`, `break_statement`, `continue_statement`, `raise_statement`. Snapshot tests for 4 fixtures: linear, branch, loop, early_return.
- **Go CFG query (`go.cfg.scm`).** Captures `if_statement` (branch + then/else), `expression_switch_statement`/`expression_case_clause` (match), `for_statement` (loop + body; covers range, condition, and unconditional forms), `return_statement`, `break_statement`, `continue_statement`. Snapshot tests for 4 fixtures (skipped gracefully when Go grammar not installed).
- **TypeScript and TSX CFG queries (`typescript.cfg.scm`, `tsx.cfg.scm`).** Captures `if_statement`/`else_clause` (branch), `switch_statement`/`switch_case`/`switch_default` (match), `for_statement`/`for_in_statement`/`while_statement`/`do_statement` (loop), `try_statement`/`catch_clause`/`finally_clause`, `return_statement`, `break_statement`, `continue_statement`, `throw_statement`. Verified against arborium-typescript and arborium-tsx node-types.json. Snapshot tests for 6 fixtures: linear, branch, loop, early_return, try_catch, switch.
- **JavaScript CFG query (`javascript.cfg.scm`).** Identical control flow grammar as TypeScript (shared arborium base). Same captures; verified against arborium-javascript node-types.json. Snapshot tests for 4 fixtures: linear, branch, loop, early_return.
- **Java CFG query (`java.cfg.scm`).** Captures `if_statement` (branch), `switch_expression`/`switch_block_statement_group`/`switch_rule` (match — covers both statement and expression form), `for_statement`/`enhanced_for_statement`/`while_statement`/`do_statement` (loop), `try_statement`/`try_with_resources_statement`/`catch_clause`/`finally_clause`, `return_statement`, `break_statement`, `continue_statement`, `throw_statement`. Labeled break/continue are captured as exits; label resolution deferred. Verified against arborium-java node-types.json. Snapshot tests for 5 fixtures (skipped gracefully when Java grammar not installed).
- **CFG coverage matrix test.** New `coverage_matrix.rs` test in `normalize-cfg/tests/` classifies all registered languages as `HAS_CFG` (rust, python, go, typescript, tsx, javascript, java), `NOT_APPLICABLE` (data/markup/config formats: json, yaml, toml, xml, html, css, scss, graphql, sql, and others), or `DEFERRED` (languages with control flow but no query yet). The `cfg_has_cfg_languages_return_some` test asserts all HAS_CFG grammar names return `Some` from `GrammarLoader::get_cfg`.

- **CFG Phase 1: batch queries for 69 additional languages.** Added `.cfg.scm` query files for all DEFERRED languages: C-family (C, C++, ObjC, C#, Kotlin, Swift, Dart), JVM/functional (Scala, Groovy, VB, Haskell, OCaml, F#, Elixir, Erlang, Clojure, Gleam, ReScript, Idris, Agda, Lean, CommonLisp, Scheme, Elisp), scripting (Ruby, Lua, PHP, Perl, Bash, Fish, Awk, Zsh, PowerShell, Batch, Vim), systems/scientific (Zig, Ada, D, Prolog, R, Julia, MATLAB, GLSL, HLSL, Verilog, VHDL), and domain/config (Nix, HCL, Starlark, Elm, Jinja2, Svelte, Vue, CMake, Meson, TLA+, jq). Moved `dockerfile` and `query` (tree-sitter query language) to NOT_APPLICABLE. Remaining DEFERRED: asm, x86asm (assembly — need grammar inspection), uiua (array language). Snapshot tests added for Lua and Jinja2 (grammars installed); all other tests skip gracefully when grammar not installed. Coverage matrix `cfg_has_cfg_languages_return_some` now verifies 76 languages.

- **`ModuleResolver` for 7 additional languages.** Elm (`elm.json` source-directories, module name → file path), Nix (relative `./path.nix` resolution; `<nixpkgs>` → NotFound), R (`source("./file.R")` relative load; `library(pkg)` → NotFound), Julia (`include("file.jl")` relative include + workspace `Project.toml` package lookup), MATLAB (filename stem = function name; searches workspace root + `src/` + `lib/`), Prolog (relative `use_module` + bare name search in workspace root; `library(...)` → NotFound), D (`dub.json` sourcePaths, `mypackage.utils` → `mypackage/utils.d`). Resolver matrix test updated.

- **`ModuleResolver` for 20 additional languages.** JVM languages: Java, Kotlin, Groovy, Scala (Maven/Gradle `src/main/<lang>` conventions). .NET languages: C#, VB, F# (namespace→file path mapping). Swift (SPM `Sources/<target>` directory targets). Dart (pubspec.yaml `package:` import resolution). Zig (`@import` relative path resolution). Elixir (Mix `lib/` CamelCase↔snake_case). Erlang (1:1 module=file). Haskell (Cabal `hs-source-dirs`). OCaml (capitalized stem convention). Lua (`require` dot-path). PHP (composer.json PSR-4 autoload). Perl (`lib/` `::` path). Clojure (`src/` dot-namespace). Common Lisp (workspace stem). Scheme (R7RS `.sld`/`.scm`). Gleam (`gleam.toml` src/). ReScript (bsconfig.json sources).

- **Phase 0 scaffold: cross-file name resolution infrastructure.** New Datalog predicates in `normalize-facts-rules-api`: `resolved_import`, `module`, `export`, `reexport`, `symbol_use`, `resolved_reference`, `resolved_call`, `module_search_path`. New `ModuleResolver` trait in `normalize-languages::traits` for per-language import resolution, with supporting types `ImportSpec`, `ModuleId`, `Resolution`, `ResolverConfig`. New crate `normalize-module-resolve` re-exporting the trait and types. New `resolution.dl` Datalog rules deriving `resolved_reference` and `resolved_call` (disabled by default, requires `normalize structure rebuild`).
- **Rust `ModuleResolver` (`RustModuleResolver`).** Resolves `use`/`mod` import specifiers to file paths within Cargo workspaces. Handles `workspace_config` (parses `Cargo.toml` for workspace members and crate names), `module_of_file` (derives canonical module path from file's position under `src/`), and `resolve` (maps `crate::module::name` to the `.rs` file, handles `super::`/`self::` relative paths, returns `NotFound` for stdlib and external crates). Tested with a 3-file fixture in `normalize-refactor/tests/`.
- **TypeScript/TSX `ModuleResolver` (`TsModuleResolver`).** Resolves relative imports (`./`, `../`), tsconfig.json `compilerOptions.paths` aliases and `baseUrl`, and `.js`→`.ts` extension elision. Returns `NotApplicable` for non-TS/TSX files, `NotFound` for node_modules.
- **JavaScript `ModuleResolver` (`JsModuleResolver`).** Resolves relative imports (`.js`, `.mjs`, `/index.js`), jsconfig.json `compilerOptions.paths` and `baseUrl`. Returns `NotFound` for bare specifiers (node_modules).
- **Python `ModuleResolver` (`PythonModuleResolver`).** Resolves relative imports (`from . import`, `from ..pkg import`), detects `src/` layout, searches workspace root for absolute imports. Returns `NotFound` for stdlib/third-party.
- **Go `ModuleResolver` (`GoModuleResolver`).** Parses `go.mod` to extract the module path; resolves import paths to directory targets within the module. Returns `NotFound` for stdlib and third-party packages.
- **Ruby `ModuleResolver` (`RubyModuleResolver`).** Resolves `require_relative` to `.rb` files relative to the caller. Returns `NotFound` for bare `require` (gems not modeled).
- **`ModuleResolver` pass in `structure rebuild` pipeline.** After the existing `resolve_all_imports` pass, `resolve_imports_via_module_resolver()` runs as a second pass using per-language resolvers to populate `resolved_file` for any imports still unresolved. Applies to full rebuild, incremental update, and single-file `update_file`. All three rebuild paths now include this pass.
- **`find_references` confidence tagging.** `CallerRef` and `ImportRef` now carry a `confidence` field (`"resolved"` | `"heuristic"`). Results are tagged `"resolved"` when the definition file's language has a `ModuleResolver`, and `"heuristic"` otherwise. Downstream consumers (rename, safe-delete) can filter on this field.

## [0.3.1] — 2026-05-08

### Removed

- **Semantic embedding search dropped from the shipping binary.** `normalize structure search`, `normalize context --semantic`, the `[embeddings]` config section, daemon incremental re-embedding, markdown/commit/context-block embedding during `structure rebuild`, the `embeddings` cargo feature flag, and the `semantic_compat` shim are all removed from the `normalize` binary. The `normalize-semantic` crate remains published on crates.io for standalone use; symbol search is being redesigned around discrete tags for a future release. Release builds simplify to a single `cargo build` step (musl no longer needs a no-default-features carve-out).

### Added

- **First-run grammar install.** The first time a user runs any
  `normalize` subcommand other than `grammars`/`--help`/`--version`,
  `normalize` checks whether tree-sitter grammars are installed in the
  user's config directory (`~/.config/normalize/grammars/`). If not, and
  the session is non-interactive (piped or driven by an agent), grammars
  are downloaded and installed automatically with a stderr notice. In an
  interactive session the check is deferred to `normalize init`, which
  prompts implicitly by installing on first invocation. Subsequent
  invocations short-circuit on a `.installed-version` stamp file, so the
  check has zero cost after first use. Users who already have a populated
  grammar directory (e.g. from `cargo xtask build-grammars` or
  `NORMALIZE_GRAMMAR_PATH`) are detected and stamped without a download.
- **`normalize structure test-fixtures`** — language extraction fixture runner. Discovers `<lang>/<case>/input.<ext>` + `expected.json` pairs under `crates/normalize-languages/tests/fixtures/`, extracts symbols/imports/calls via `SymbolParser`, and diffs against expected JSON. Flags: `--lang <lang>` (filter to one language), `--fixture-dir <dir>` (custom fixture root), `--update` (write actual output as expected — bootstrap mode). Schema: `{exhaustive, symbols: [{name, kind, line}], imports: [{module, name, line}], calls: [{callee, line}]}`. All fields optional; subset matching by default; `"exhaustive": true` for exhaustive checking.
- **`normalize rules test-fixtures`** — fixture-based test format for native/syntax rules. Discovers test cases with input source + expected diagnostics under `.normalize/rule-tests/` (configurable via `--fixture-dir`) and runs them through the engine with subset or exhaustive matching.
- **`normalize view chunk <file> --chunk N` and `--around <pattern>`** — large-file navigation for agents. `--chunk N` divides a file into fixed-size chunks (default 100 lines, configurable via `--chunk-size`) and shows chunk N (1-indexed). `--around <pattern>` finds the first regex/substring match and shows ±50 lines of context (configurable via `--context-lines`). Multiple matches: `--match-index I` to navigate. Returns `ChunkedViewReport` with `file`, `chunk`, `total_chunks`, `line_start`, `line_end`, `content`, and (for `--around`) `match_line`, `total_matches`, `match_index`. Works with `--json`/`--jq`/`--jsonl`.
- **`normalize view import-path <from> <to>`** — find the shortest import chain between two files via BFS over the resolved import graph (requires `normalize structure rebuild`). `--all` returns all simple paths up to `--limit` (default 5); `--reverse` finds paths from `<to>` to `<from>`. Emits `file → file → file` chains or "No import path found between A and B" when unreachable.
- **`normalize edit add-parameter`** — add a parameter to a function signature and update all call sites. `normalize edit add-parameter <file> <function> --param <name> --default <value> [--type <type>] [--position <N>] [--dry-run]`. Uses tree-sitter to locate the function and argument lists; finds callers via the facts index (falls back gracefully when unavailable). Supports Rust, TypeScript/JavaScript, Python.
- **`normalize edit inline-function <file> <line>:<col>`** — inline a single-use function at its call site within the same file. Locates the function definition (or resolves the name from a call-site position), substitutes arguments for parameters using whole-word replacement, strips the `return` keyword when the call is in expression position, replaces the call with the inlined body, and removes the now-dead definition. Supports JS/TS function declarations and arrow `const` bindings, Python `def`, and Rust `fn`. Conservative: aborts if the function has multiple `return` statements or if the argument count doesn't match. `--force` to inline a function with multiple call sites (only the first is inlined).
- **`normalize edit introduce-variable <file> <range> <name>`** — extract an expression at the given `line:col-line:col` range into a named binding inserted before the containing statement. Supports Rust (`let`), JS/TS (`const`), Python (bare assignment).
- **`normalize edit inline-variable`** — inverse of `introduce-variable`: replace all uses of a variable with its initializer and delete the binding.
- **Post-edit index invalidation for refactoring commands.** After any refactoring edit (`rename`, `introduce-variable`, `inline-variable`, `add-parameter`, `move`, `inline-function`) writes files to disk, the command immediately notifies the daemon via the new `FilesChanged` request. The daemon broadcasts `FileChanged` events for each path and triggers an incremental index refresh — no need to wait for inotify or run `normalize structure rebuild` manually. Non-fatal: silently skipped when the daemon is not running.
- **`normalize sync`** — copy a project (and its AI agent session metadata) to a destination for portability. Excludes `target/`, `node_modules/`, `.git/objects/`, `.normalize/findings-cache.sqlite` by default. After copying, rewrites absolute paths in the index DB so the copy works from its new location. Supports `--dry-run`, `--verbose`, `--all` (sync all known projects), `--active N` (only projects with activity in the last N days), `--repo <glob>`, `--exclude <glob>`. Subsequent runs are incremental via a manifest of previously synced files.
- **`normalize sessions parallelization [session-id]`** — finds turns with sequential same-type tool calls that could be parallelized (e.g. `Read(foo.rs) → Read(bar.rs)`). `--threshold N` controls minimum group size (default: 2). Works per-session or aggregated across filtered sessions.
- **`normalize sessions heatmap [session-id]`** — per-file read/write counts across a session. Classifies files as `hot` (>5 writes), `read_only` (reads with 0 writes — potential test gap), or `normal`. Sorted by write count, `--top N` to limit rows.
- **`normalize sessions cost [session-id]`** — per-turn token cost breakdown using model-specific Anthropic pricing. Shows input/output/cache-read/cache-write tokens and estimated USD per turn. Summary includes total cost, cost without cache, cache savings (USD), and cache efficiency %.
- **Composable `sessions messages` filters and review state.** `sessions messages` now accepts `--has-tool`, `--errors-only`, `--exclude-interrupted`, `--turn-range`, `--min-chars`, `--max-chars`. New `sessions mark`/`sessions unmark` subcommands write/remove session IDs from `.normalize/sessions-reviewed`; `sessions list` accepts `--reviewed`/`--unreviewed` to filter accordingly.
- **`high-fan-out` and `high-fan-in` native rules** — coupling smell detection. `high-fan-out` flags files that import from more than `threshold` (default: 20) distinct resolved modules; `high-fan-in` flags files imported by more than `threshold` distinct files. Both are default disabled, require `normalize structure rebuild`, and are configurable via `[rules.rule."high-fan-out"] threshold = N` / `[rules.rule."high-fan-in"] threshold = N`. Tagged `architecture` and `coupling`.
- **`boundary-violations` native rule** — configurable directory-level import boundary enforcement. Declare pairs like `"services/ cannot import cli/"` under `[rules.rule."boundary-violations"] boundaries = [...]`; the rule queries the structural index's `imports` table and reports each resolved import that crosses a boundary. Default disabled; requires `normalize structure rebuild`. Uses glob matching with `services/` treated as `services/**`.
- **`dead-parameter` native rule** — flags function parameters that are never referenced in the function body. Uses `normalize-scope`'s `ScopeEngine` with `@local.definition.parameter` captures in `locals.scm`. Underscore-prefixed names (`_x`) are excluded. Supported: Rust, Python, JavaScript, TypeScript, TSX, Go, Java, C, C++, C#. Default disabled.
- **Re-export tracing in import resolution.** `pub use path::Item` in Rust and `export { X } from './y'` in TypeScript/JavaScript are now extracted as re-exports (`is_reexport = 1` in the `imports` table). After `resolve_all_imports()`, a new `trace_reexports()` pass follows re-export chains (up to 10 hops, with cycle detection) so imports in file A that land on an intermediate re-exporter B are updated to point to B's source file C. This improves call graph accuracy and `find_callers`/`find_callees` results across module boundaries. Schema bumped v11→v12.
- **`#match?`/`#eq?` predicate evaluation for tree-sitter queries.** `normalize_languages::satisfies_predicates` now evaluates the standard predicates (`#match?`, `#not-match?`, `#eq?`, `#not-eq?`) so `.scm` query authors can filter captures by text content or equality. Unknown predicates continue to pass (forward-compatible).
- **`normalize-surface-syntax` pattern matching / destructuring as first-class IR nodes** — `Pat` enum (`Ident`, `Object(Vec<PatField>)`, `Array(Vec<Option<Pat>>, Option<String>)`, `Rest`) and `PatField { key, pat, default }` added to the IR; `Stmt::Destructure { pat, value, mutable }` replaces the old lowering of `const { a, b } = obj` to multiple `Stmt::Let` bindings. TypeScript reader produces `Stmt::Destructure` with full structural fidelity (shorthand, renamed, nested, defaults, object rest, array holes, array rest); TypeScript writer emits `const { a, b: c } = obj` and `const [x, y, ...rest] = arr`. Python reader maps `a, b = f()`, `[x, y] = arr`, `(a, *rest) = items`. Lua writer lowers to `local a, b = table.unpack(expr)`.
- **`normalize-surface-syntax` type annotations and template literals.** `Param` struct replaces `String` for function parameters and carries `type_annotation: Option<String>`; `Function` gains `return_type`; `Stmt::Let` gains `type_annotation`. TypeScript and Python readers populate these fields; writers emit them. `Expr::TemplateLiteral(Vec<TemplatePart>)` added for backtick strings; TypeScript writer emits backtick syntax, Python writer emits f-strings, Lua writer lowers to `..` concatenation.
- **`normalize-surface-syntax` import/export and class definitions in IR.** Imports and exports are now first-class IR nodes (previously elided). Class definitions carry methods, fields, and inheritance.
- **`normalize-surface-syntax` Lua reader improvements** — `obj:method(args)` desugars to `obj.method(obj, args)` with implicit self. Table constructor parsing fixes: `["string"] = value` computed string keys properly extract the string value; multi-variable generic for (`for k, v in pairs(t)`) preserves all loop variables; numeric for reads the optional step field. Fixed elseif chaining bug. Object key emission uses idiomatic bare identifier syntax for valid Lua identifiers. String escaping handles null bytes.
- **`normalize-surface-syntax` JavaScript reader and TypeScript reader gap fixes.** A dedicated JavaScript reader joins the existing TypeScript reader; remaining gaps in the TypeScript reader (comments preservation, additional grammar nodes) are filled.
- **`normalize-typegen` IR improvements** — `Field` gains `nullable: bool`, `default: Option<DefaultValue>`, and `constraints: Option<FieldConstraints>` (min/max, min/max_length, pattern, format). `Schema::validate()` checks for well-formedness: valid identifiers, no duplicate type/field names, unresolved `Ref` targets, and circular reference detection via DFS.
- **`normalize-typegen` JSON Schema, GraphQL SDL, and Protobuf output backends** (`backend-jsonschema`, `backend-graphql`, `backend-proto` features). JSON Schema draft 2020-12 with `$defs`/`$ref`, `anyOf`/`oneOf`, `required`, `additionalProperties: false`. GraphQL SDL: structs → `type`/`input`, string enums → UPPER_CASE variants, tagged unions → `union`. Protobuf proto3: structs → `message`, string enums with mandatory `_UNSPECIFIED = 0`, tagged unions → `oneof`, arrays → `repeated`, optional fields → `optional` keyword.
- **`normalize-typegen` Protobuf and GraphQL SDL input parsers** — round-trip support for both formats; combined with the writers above, schemas can flow between any pair of supported representations.
- **`normalize-typegen` `--split` and `--dry-run` CLI; IR source locations.** Schemas can be emitted as one file per type via `--split`. IR carries source locations for error reporting.
- **Daemon-cached diagnostics for all engines.** The daemon caches syntax, fact, and native rule diagnostics and serves them instantly on `normalize rules run`. Cache is primed eagerly on file changes (incremental for syntax/fact, full re-run for native) and lazily on first request. Falls back to local evaluation transparently when the daemon is unavailable.
- **Daemon push of diagnostic deltas via binary subscribe.** New `Event::DiagnosticsUpdated { root, updates }` variant carries per-file deltas (only files whose issues changed since the last refresh; empty `issues` Vec = file became clean). Subscribe connections opened with the `0x01` magic byte stream events as length-prefixed rkyv binary frames; the JSON-line subscribe path is unchanged for backward compatibility. New `DaemonClient::watch_events_binary` decodes the binary frames. Eliminates the LSP poll-after-`IndexRefreshed` pattern. Wire-schema change: `Event` path fields are now `String` (previously `PathBuf`) so the enum is rkyv-serializable.
- **Per-file diagnostic storage in the daemon + JSON mirror.** Schema bump v9→v10 adds a `daemon_diagnostics_per_file` table (path PRIMARY KEY, rkyv `Vec<Issue>` blob) populated on every prime/refresh. Per-file pulls (e.g. `normalize rules run path/to/file.rs`) hit this table directly via a new `filter_files` field on `RunRules` instead of fetching and filtering the whole "all" blob. The daemon also writes `.normalize/diagnostics.json` atomically on every prime/refresh as a canonical-state artifact for ephemeral consumers.
- **Daemon live-reloads `.normalize/config.toml` and `.normalize/rules/**` on change.** Previously the daemon's notify watcher saw config edits but routed them nowhere, so cached `RunRules` results stayed under the old config until either a source file changed or the daemon was restarted. The dispatch loop now classifies config and rule-definition edits as a fourth route; the handler clears every cached diagnostic blob and triggers a reprime against the freshly-loaded `NormalizeConfig`. `[daemon]` startup keys (`enabled`, `auto_start`) still require a restart by design.
- **Cross-daemon-restart cache validity (`config_hash` gate).** The SQLite-backed daemon diagnostic blobs (`daemon_diagnostics`, `daemon_diagnostics_per_file`) carry the hash of the inputs that produced them (binary version + `.normalize/config.toml` + `.normalize/rules/**`). On load, a hash mismatch is treated as a cache miss; the daemon reprimes under the current config. Schema bump v10→v11.
- **Tier 1 daemon config reload — filter-only changes apply at serve, no reprime.** When `.normalize/config.toml` edits affect only severity, allow-lists, or `enabled = false`, the daemon updates its cached config snapshot, sets a `serve_filter_pending` flag, and lets the next `RunRules` re-filter the cached findings in place. No blob clear, no rule re-evaluation.
- **Tier 2 daemon config reload — per-rule surgical re-eval.** When config edits affect only specific rules (a rule is newly enabled, or its `extra` threshold/field changed), the daemon re-runs only those rules through the syntax, fact, and native engines using the existing `filter_ids` path, splices updated findings into the per-engine blobs, rebuilds the "all" blob and per-file rows, and broadcasts a `DiagnosticsUpdated` event. `ConfigDiff::rules_to_rerun` names the affected rule IDs; `surgical_rerun_rules` implements the splice. `[walk] exclude` changes still trigger a full reprime.
- **`ConfigDiff` for surgical daemon cache invalidation.** `normalize-rules-config` exports `ConfigDiff::compute(old, new)` which classifies a config change as filter-only, per-rule re-run, or full reprime. Consumed by the daemon tiers above.
- **Daemon `.scm` file hash tracking.** Custom rule edits (`.normalize/rules/**/*.scm`) participate in the Tier 2 surgical re-eval path via content-hash tracking, not just mtime.
- **LSP native rule diagnostics.** The LSP server publishes diagnostics from native rules (`missing-summary`, `stale-summary`, `check-refs`, etc.) alongside syntax and fact rule diagnostics. Native rules run debounced and workspace-wide. They re-trigger on `.git/index` changes so `git add` events immediately refresh stale-summary results.
- **No `git` binary required.** All git operations now use `gix` (pure-Rust gitoxide): `git blame` (ownership, provenance, `view history`), `git status --porcelain`, path-filtered commit counts, `git rev-list --count`, budget metrics diff, ratchet ref-based check/measure. A `git` binary in `$PATH` is no longer a runtime dependency.
- **Configurable walker exclusions** — new `[walk]` section in `.normalize/config.toml` controls directory walking. `ignore_files` configures which gitignore-format files are respected (default: `[".gitignore"]`; `[]` to disable). `exclude` accepts gitignore-style globs (default: `[".git", ".claude/worktrees/"]`). Threaded through native rules, syntax rules, the unified rules runner, the daemon, and the LSP server.
- **Co-change edge index** — `normalize structure rebuild` populates a `co_change_edges` table in the SQLite index with file pairs that frequently change together (co-change count ≥ 2, commits touching >50 files skipped as noise, per-file fanout capped at top 20 partners). Incremental: only new commits since the last rebuild are processed. `normalize analyze coupling-clusters` queries this table instead of re-walking git history; falls back transparently to the git walk when the table is empty. Rebuild output now includes a `co_change_edges` count.
- **`stale-doc` native rule** — flags documentation files that are likely stale because strongly co-changed code files have been updated more recently. Queries the `co_change_edges` index for each doc file (`**/*.md`, `**/*.rst`, `docs/**/*`), finds code files it historically changes with, and flags the doc if any partner was committed more recently. Configurable via `[rules.rule."stale-doc"]` with `min_co_changes` (default 3), `min_lag_days` (default 0), and `doc_patterns`. Default disabled; requires `normalize structure rebuild`.
- **`missing-test` fact rule** — flags public functions that are never called from a test function (a function with a test attribute such as `#[test]`, `@test`, `@Test`, or `@pytest.mark`). Default disabled. Entry-point and module-boundary files excluded via the default allow list.
- **`stale-mock` fact rule** — flags mock/stub functions (identified by attributes such as `@Mock`, `@patch`, `@stub`, `mock`, `stub`, `fake`) that call a callee which no longer exists as a symbol in the index. Catches mocks that were not updated after a rename or deletion. Default disabled.
- **`normalize edit move`** — moves a symbol's definition to another file and rewrites import statements in every file that imported it from the old location. Per-language module-path derivation is best-effort: Python, Go, and JavaScript/TypeScript imports are rewritten when a new path can be derived; Rust and unsupported cases emit warnings and skip the import site rather than fabricating wrong paths. `--reexport` (Python only) leaves a re-export stub at the source location. Supports `--dry-run` and shadow-history `--message`. Leading decorations (doc comments, attributes, decorators, annotations, pragmas) preceding the symbol are included in the move, classified by tree-sitter `node.kind()` rather than text patterns.
- **`normalize config validate` deep validation.** Runs four phases (TOML syntax, JSON Schema compliance, serde deserialization, rules config parsing) on both project and global config files. Reports errors with file path, line/column when available, and validation phase. Exits non-zero on errors for CI/hook use.
- **`normalize grep <path>`** — optional positional `path` argument scopes the search tree (consistent with `view`, `edit`, `rank`). The existing `--root` flag is preserved for backward compatibility; `path` takes precedence when both are given.
- **`normalize rules run --files`** — accept an explicit list of file paths, bypassing the file tree walker entirely. Critical for hook-grade latency where the caller already knows which files changed. Composes with `--only`/`--exclude` for further filtering.
- **`normalize rules run --only`/`--exclude`** — glob pattern filtering. `--only "*.rs"` restricts to Rust files; `--exclude "tests/"` skips test directories. Applied pre-walk for syntax rules and advisory native rules; post-walk for fact rules.
- **`normalize structure rebuild --only`/`--exclude`** — glob pattern filtering for which files get indexed. Files not matching the filter are removed from the index after the walk.
- **`normalize analyze architecture --limit`** — caps the number of `cross_imports` entries in the output (default 20, `--limit 0` disables). Reduces default JSON response from ~196KB to ~10KB.
- **Command aliases** — `search`/`find` → `grep`, `lint` → `rules run`, `check` → `ci`, `index` → `structure rebuild`, `refactor` → `edit`. Users from other tools find familiar names work transparently.
- **Tiered help output** — `normalize --help` groups commands into four sections (Core, Analysis, Utilities, Infrastructure) instead of a flat alphabetical list. Core commands (view, grep, edit, rules, structure, init) appear first.
- **Daemon-cache timing diagnostic** — `normalize rules run` prints `[timings] daemon-cache: ...` to stderr when diagnostics are served from the daemon's pre-warmed cache, making it visible that the fast path was taken.
- **`NORMALIZE_DAEMON_CONFIG_DIR` test override** — when set, this env var redirects the daemon's `daemon.sock`, `daemon.lock`, and `daemon-spawn.lock` to the named directory. Lets integration tests spawn isolated daemons without contending with the user's running instance. Production behavior is unchanged when unset.
- **`normalize trend`** — top-level subcommand for time-series health metrics. Replaces `normalize analyze complexity-trend`, `analyze length-trend`, `analyze density-trend`, `analyze test-ratio-trend`, and `analyze trend`. New names: `normalize trend complexity`, `normalize trend length`, `normalize trend density`, `normalize trend test-ratio`, `normalize trend multi`.
- **`normalize package tree --depth N`** — caps the dependency tree at depth `N` (0 = roots only). Limits both text and JSON output. Default: unlimited.

### Changed

- **All tree-sitter grammars now load uniformly via `dlopen()`.** Previously
  `normalize-surface-syntax` and `normalize-typegen` statically linked four
  `arborium-*` grammar crates (TypeScript, JavaScript, Lua, Python — and
  GraphQL in typegen), while every other grammar loaded dynamically through
  the shared `GrammarLoader`. The static linking is gone: those readers now
  request grammars from the process-wide `grammar_loader()` singleton like
  the rest of the codebase. Net effect on the binary: the four (five for
  typegen) compiled-in parsers are removed; the runtime requirement that
  the relevant `.so` files live in a search path was already true for all
  other languages and is unchanged. Cargo features `read-typescript`,
  `read-javascript`, `read-lua`, `read-python`, `input-typescript`, and
  `input-graphql` continue to work — they now gate the reader source code,
  not a grammar dependency.
- **musl release build is now fully self-contained — no system runtime dependencies.** Previously the `x86_64-unknown-linux-musl` artifact was a static-pie binary (couldn't `dlopen()` grammar `.so` files), then briefly a dynamic binary that required the system to provide `ld-musl-x86_64.so.1` and `libc.musl-x86_64.so.1`. The release tarball now bundles its own musl loader and libc alongside a tiny POSIX-sh wrapper script that invokes the bundled loader explicitly (`exec "$DIR/runtime/ld-musl-x86_64.so.1" --library-path "$DIR/runtime" "$DIR/runtime/normalize.elf" "$@"`). The artifact runs on any Linux x86_64 system — Alpine, distroless, NixOS without `pkgs.musl`, glibc-only distros — with no installed musl required. `install.sh` extracts the tarball under `~/.local/share/normalize/` and symlinks the wrapper into `~/.local/bin/`. The musl artifact is now also the safe default on systems without glibc (and the only choice on NixOS).
- **rusqlite → libsql migration across the workspace.** `normalize-facts` (CA cache), `normalize-native-rules` (findings cache), `normalize-syntax-rules` (findings cache), and the `normalize sync` path-rewrite all moved off `rusqlite` onto `libsql`. Resolves a sqlite link conflict that previously forced workspace-wide symbol coordination. No user-visible behavior change; cache files at `~/.config/normalize/ca-cache.sqlite` and `.normalize/findings-cache.sqlite` are still SQLite and remain compatible.
- **`*-allow` files removed in favor of `config.toml` entries.** The 7 legacy `.normalize/*-allow` files (`large-files-allow`, `hotspots-allow`, `duplicate-blocks-allow`, `duplicate-functions-allow`, `duplicate-types-allow`, `similar-blocks-allow`, `similar-functions-allow`) are no longer loaded. Their entries now live directly in `config.toml`: `large-files-allow` → `[rules.rule."long-file"] allow = [...]`; `hotspots-allow` → `[analyze] hotspots_exclude`; duplicate/similar command allowlists → `[analyze.<subcommand>] allow = [...]`. **Migration:** if you have custom entries in any `*-allow` file, move them to the appropriate `config.toml` section.
- **Per-rule config moved to `[rules.rule."<id>"]`.** Previously `[rules]` hosted both engine-wide bare keys (e.g. `global-allow`, `sarif-tools`) and per-rule sub-tables (e.g. `[rules."rust/dbg-macro"]`) — a TOML namespace collision waiting to happen. Per-rule overrides are now nested under a dedicated `rule` sub-table; the bare-key namespace under `[rules]` is reserved for engine-wide configuration. The legacy layout is still parsed for one release with a stderr deprecation warning. **Migration:** rename every `[rules."<id>"]` to `[rules.rule."<id>"]`. Engine-wide keys stay where they are.
- **`[walk] exclude` now accepts gitignore-style glob patterns.** Previously each entry was matched only against directory entry basenames. Patterns are now compiled via a gitignore matcher anchored at the project root, so any pattern that works in `.gitignore` works here. Existing configs (e.g. `[".git", "worktrees"]`) keep working unchanged because gitignore patterns without slashes still match at any depth.
- **`normalize init --setup` detects scratch directories.** When `.claude/worktrees/` is present, the bootstrap step adds it to `[walk] exclude` by default. The `Default::default()` for `NormalizeConfig` is now genuinely empty; the opinionated bootstrap config lives separately and is only applied during `init`.
- **`normalize rules run --only`/`--exclude` pre-walk scoping.** Glob patterns are applied *before* file parsing and walking, not just after. Single-file `--only` runs are now proportional to the matched file count, not the full tree.
- **`normalize rules run` routes through daemon when running.** If `normalize daemon start` is active, `normalize rules run` (and any invocation that hits fact rules) sends the request to the daemon via Unix socket and receives pre-warmed Datalog evaluation results instead of cold-evaluating from scratch (~45 seconds on large codebases). Falls back transparently when no daemon is running.
- **`normalize structure rebuild`** defaults to incremental mode (mtime-based). Only files changed since the last build are re-indexed. Pass `--full` to force a complete rebuild. When no files have changed, the command prints "Index up to date". The `--json` output includes an `incremental: true` field when incremental mode was used.
- **`normalize view --dir-context`** accepts an integer `N` instead of a boolean flag. `N` selects context files using Python `list[:N]` semantics on the target→root ordered list: `1` = target dir only, `2` = target + parent, `-1` = all ancestors, `0` = none.
- **`normalize view --dir-context` JSON output** includes a `dir_context` field in `ViewReport` containing the merged context content. Previously the context was only prepended to text output; agents using `--json` received no context.
- **`normalize rules tags`** always populates the `rules` array in JSON output. The `--show-rules` flag has been removed.
- **`normalize syntax ast`** default depth changed from unlimited (`-1`) to `5`. Pass `--depth -1` to restore the old unlimited behavior.
- **`normalize analyze docs --json`** `by_language` field serializes as named objects `{"documented": N, "total": N}` instead of positional arrays.
- **`normalize grammars list --json`** returns objects with `name` and `path` fields instead of bare strings. Text output is unchanged.
- **`normalize analyze architecture` compact output** no longer truncates hub and symbol paths with opaque worktree-hash prefixes. Paths are shown as clean workspace-relative paths.
- **`normalize context` compact output** includes `<!-- source -->` file path comments and `---` separators between blocks when multiple context files are merged. Single-block output is unchanged.
- **`normalize ci` / `normalize rules run` compact output** `(N files)` header now reads `(N files checked)` to clarify it is the number of files scanned, not files with issues.
- **`normalize grep`** consecutive matches within the same symbol are grouped under a single `(SymbolName L48-61):` header rather than repeating the symbol tag on every line.
- **`normalize view <file>:N-M`** header no longer duplicates the line range (was `file.rs:10-20:10-20`, now `file.rs:10-20`).
- **`normalize analyze length` → `normalize rank length`**; **`normalize analyze test-gaps` → `normalize rank test-gaps`** — ranking commands moved under `rank`.
- **`normalize analyze node-types` removed** — duplicate of `normalize syntax node-types`. Use the latter.
- **`large-file` rule renamed to `long-file`** — consistency with `long-function`. Update `[rules.rule."large-file"]` to `[rules.rule."long-file"]` in your config.
- **`long-file`, `high-complexity`, `long-function` available as native rules.** Threshold-based health findings from `analyze health` are now usable in `normalize rules run --type native`. Default disabled (advisory); enable via `[rules.rule."long-file"] enabled = true` or `--rule long-file`. Defaults: 500 lines, complexity 20, 100 lines. Thresholds configurable via `threshold` key.
- **`FileRule` trait for native file-based rules** — `long-function`, `high-complexity`, and `long-file` implement a `FileRule` trait providing automatic SQLite caching and parallel execution. New file-based rules get caching for free by implementing `check_file()` and `to_diagnostics()`.
- **`validate-calls-scm` moved out of SARIF tools** — the internal `.calls.scm` capture-name validation is no longer a `[[rules.sarif-tools]]` entry. It is now a direct step in `scripts/pre-commit` using a single `grep` invocation (~5 ms vs ~762 ms).
- **Mtime-based cache for SARIF tools** — `[[rules.sarif-tools]]` entries support an optional `watch` field (list of glob patterns). When set, `normalize rules run` caches the tool's output in the SQLite findings cache keyed by the max mtime of all matching files, skipping the tool on warm runs where nothing changed.

### Performance

- **Persistent symbol cache for single-file commands.** `Extractor` checks the CA cache (`~/.config/normalize/ca-cache.sqlite`) before running tree-sitter on a file. On cache hit (same blake3 content hash, grammar, and `include_private` setting), the stored `Vec<Symbol>` is returned immediately — no parse, no query execution. Cross-file resolver paths are excluded since their results depend on other files.
- **Persistent tree-sitter query cache for facts extraction.** Tree-sitter query results are cached in SQLite keyed by content hash and grammar version; `normalize structure rebuild` reuses extraction output for unchanged files instead of re-running queries.
- **`normalize context` v2 daemon caching.** Context queries hit the daemon cache for near-zero latency on warm runs.
- **rkyv binary IPC for daemon rules cache.** `normalize rules run` communicates with the daemon using a zero-copy binary protocol instead of three JSON round-trips: magic byte (`0x01`), 5-byte binary frame header (`[type_byte][4-byte LE len]`), rkyv-serialized payload. The daemon pre-builds an "all" blob on every refresh so the common unfiltered case is a direct blob read. Schema bump v8→v9. Round-trip: ~6–8 ms vs ~82 ms previously.
- **Parallel fact rule evaluation.** `run_rules_batch` evaluates all enabled Datalog rules in parallel using rayon. On a typical 8-core machine with 7 enabled rules, `normalize rules run --type fact` drops from ~5.5 s to ~2.5 s wall time. JIT is not used in the parallel path (the ascent-interpreter JIT internals are not thread-safe under concurrent engine initialization). (correction, 2026-09-14: this entry previously also claimed "the sequential JIT path is still used for the incremental/daemon-cached path via `run_rule_with_cache`" — that was false. `enable_jit()` had exactly one call site in the crate, inside `run_rules_source`, which itself has no callers outside `src/tests.rs`. `prime_rule_engine` — the function `run_rule_with_cache`'s daemon/LSP incremental path is actually built on — never called `enable_jit()`, so that path ran fully interpreted, not JIT. `run_rules_batch` deliberately omits JIT for the thread-safety reason stated above. `prime_rule_engine` now calls `enable_jit()`; see TODO.md for open caveats on that fix.)
- **Syntax and native rules findings cache: WAL mode + single transaction.** The per-file SQLite findings cache used by syntax rules and native rules opens with `PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;` and wraps cache-write operations in a single `BEGIN`/`COMMIT` transaction per run. Cold run: ~1.6 s (vs ~19 s before); warm run: ~0.84 s total.
- **SQLite findings cache for native and syntax rules.** Warm runs of `long-file`, `high-complexity`, and `long-function` skip unchanged files entirely using a SQLite-backed per-file cache stored at `.normalize/findings-cache.sqlite`. The syntax rules engine migrates from the JSON `syntax-cache.json` to the same SQLite store. Cache keys include `(path, mtime_nanos, config_hash, engine)`; changing the threshold or rule set invalidates only the affected entries.
- **Batched uncommitted-changes check for stale/missing-summary.** `stale-summary` and `missing-summary` open the git repository once and collect all changed paths into a `HashSet` before the directory loop, replacing hundreds of per-directory gix calls. Warm pre-commit runs drop from ~2.2 s per rule to ~170 ms.
- **Incremental git walk for stale/missing-summary cache.** The `stale-summary` and `missing-summary` rules walk only the commits since the last cached HEAD instead of re-walking all of git history on every pre-commit run. Warm runs after a single commit now take milliseconds.
- **Parallel effective-files walk for advisory native rules.** When `--only`/`--exclude` filters are active, the file walk used to build the effective file list runs concurrently with the first group of native rules instead of sequentially after them.
- **Daemon file watcher respects `[walk] exclude`.** Previously the file watcher ignored `[walk] exclude` and registered tens of thousands of inotify watches under directories like `.claude/worktrees/`. The watcher now consults the same gitignore-style matcher as the walker, eliminating ~50k spurious inotify watches on typical projects.
- **Native rule timing diagnostics.** `RUST_LOG=debug normalize rules run --type native` logs per-rule and total elapsed time to stderr via `tracing::debug!`.

### Fixed

- **musl release tarball now ships musl-linked grammars.** The release workflow previously built grammars once on the glibc host runner and bundled the same `.so` files into both the gnu and musl tarballs. The musl-linked `normalize` binary uses the musl loader, which cannot `dlopen()` glibc-linked shared objects, so any grammar load on musl would fail at runtime. The workflow now invokes `cargo xtask build-grammars --target x86_64-unknown-linux-musl --cc musl-gcc` for the musl matrix entry and packs the resulting `target/x86_64-unknown-linux-musl/grammars/*.so` into the musl grammar artifact. A `readelf -d` check in CI fails the build if any grammar still depends on `libc.so.6`. `cargo xtask build-grammars` gained `--target <triple>` and `--cc <compiler>` flags; both default to host behavior so existing invocations are unchanged.
- **libsql `block_on` shim no longer deadlocks/panics when called from a tokio worker.** The cache layers in `normalize-facts`, `normalize-native-rules`, and `normalize-syntax-rules` cache an owned current-thread runtime when constructed from sync code (the common case). Previously the helper used that cached runtime unconditionally, which caused `Cannot start a runtime from within a runtime` panics whenever a `#[tokio::test]` (or any other tokio task) hit a cache that had been initialized earlier from a sync test in the same process. The helper now inspects the call site's tokio context first — only falling back to the cached runtime when not already inside one — so the public API stays synchronous while remaining safe to call from any context.
- **`normalize update` no longer recomputes SHA-256 in O(n²).** The hand-rolled hash implementation in the self-update path was quadratic and could take minutes on macOS releases (~45 MB binary). Replaced with the `sha2` crate; verification is now milliseconds.
- **`DaemonClient` socket path captured at construction, not at every method call.** `DaemonClient::new()` previously re-read `NORMALIZE_DAEMON_CONFIG_DIR` on every method invocation. Under any concurrent use this raced. `DaemonClient::new()` now resolves the env var once and stores the resolved `PathBuf`. New `DaemonClient::with_socket_path(PathBuf)` constructor lets callers (tests, LSP servers talking to multiple workspaces, library embedders) target a specific socket without touching env vars.
- **Daemon refresh events suppressed during first 60 s after `add_root`.** `FileIndex::incremental_refresh()` short-circuited via a `needs_refresh()` staleness gate (a cold-CLI optimization). The daemon's `refresh_root` called the gated variant, killing LSP push diagnostics during the first minute of a daemon session. Adds `FileIndex::incremental_refresh_force()` which skips the gate; the daemon now uses it.
- **Daemon `refresh_root` deadlock on second incremental refresh.** `refresh_root` held the per-root `FileIndex` mutex across the entire match arm, including the save helpers which all re-acquire the same mutex. The lock is now released after the last direct `idx` use and the save helpers re-acquire it as designed.
- **Grammar load failure is a loud warning, not silent empty results.** When `normalize structure rebuild` encounters a file whose grammar `.so` is unavailable, it emits a `tracing::warn!` (once per grammar per run) and skips the file entirely rather than indexing it as having zero symbols. End-to-end fix: `SymbolParser::parse_file` returns `Option<Vec<FlatSymbol>>` (None = grammar unavailable); both the full and incremental paths skip files that return None and never write them to the CA cache or SQLite.
- **JIT compilation re-enabled for Datalog rules.** `ascent-interpreter` upgraded to 0.2.0-alpha.1, which fixes the packed-tuple arity mismatch bug that caused aborts on non-trivial relations. JIT is active by default on x86_64; aarch64 continues to use interpreted evaluation.
- **Daemon memory leak.** `WatchedRoot` no longer holds diagnostics or the reverse-dep graph in memory. After each refresh, issues are persisted to the `daemon_diagnostics` table in the SQLite index, then dropped from heap. The reverse-dep graph is derived transiently from the `imports` table on each refresh and discarded after use. Steady-state daemon RSS reduced from ~2.3 GB (after 10 days) to near-zero.
- **`syntax-rules` walker uses gitignore-style exclude.** Previously the syntax-rules walker matched `[walk] exclude` against filename basenames only, ignoring the gitignore semantics that the rest of the system uses. Now consistent across the codebase.
- **Auto-build index for commands that need it.** Commands that depend on the structural index (`test-gaps`, `blame`, `coupling-clusters`) auto-build the index when it's empty instead of silently returning degraded results. `ensure_ready_or_warn` prints a hint to stderr when the index can't be built.

### Internal

- **`RuleOverride` typed per-rule config.** Rule-specific fields (`filenames`, `paths`, `threshold`) moved out of the flat `RuleOverride` struct into typed per-rule config structs. Common fields (`severity`, `enabled`, `allow`, `tags`) stay shared; rule-specific TOML keys land in `extra` via `#[serde(flatten)]` and are deserialized by each rule via `RuleOverride::rule_config::<T>()`.
- **Refactoring engine** (`refactor/`) — three-layer architecture for composable code transformations: semantic actions (query/mutation primitives), recipes, and a shared executor with dry-run/shadow support. Foundation for `move`, `add-parameter`, `inline-function`, `introduce-variable`, `inline-variable`.
- **`normalize-refactor` crate** — refactoring engine extracted from the main crate. Clean dependency boundary on `normalize-edit`, `normalize-facts`, `normalize-languages`, `normalize-shadow`.
- **`normalize-syntax-rules` `fix` feature gate** — `apply_fixes` and `expand_fix_template` gated behind `default = ["fix"]`. Read-only rules consumers can disable with `default-features = false`.

## [0.3.0] — 2026-05-06

Skipped — see 0.3.1. The 0.3.0 publish was partial (some crates published, others not) due to a CI configuration issue; the `crates.io` graph for 0.3.0 is incomplete and should not be used.

## [0.2.0] — 2026-03-25

### Added

- **`normalize ci`** — single entry point for CI pipelines. Runs syntax, native, and fact rules in one command. Supports `--sarif` output, `--strict` mode (warnings as errors), and `--no-syntax`/`--no-native`/`--no-fact` flags to disable individual engines. Emits a warning diagnostic (rather than failing) when the index has not been built yet.
- **`normalize ratchet`** — metric regression tracking. `ratchet check` compares current metrics (line count, function count, complexity, call-graph complexity) against a stored baseline and fails if any regress; `ratchet update` advances the baseline; `ratchet add`/`remove` manage tracked metrics.
- **`normalize budget`** — diff-based code growth limits. `budget check` enforces per-file or per-directory line/function ceilings relative to a base ref; `budget add`/`update` manage budget entries.
- **Install scripts** with SHA256 checksum verification. `install.sh` (Linux/macOS) and `install.ps1` (Windows) auto-detect platform, fetch the latest release, verify the checksum, install to `~/.local/bin` (Unix) or `%LOCALAPPDATA%\Programs\normalize` (Windows), and hint if the install directory is not on `PATH`. Version pinning via `NORMALIZE_VERSION` env var.
- **JIT compilation** for Datalog rule evaluation on x86_64 Linux and Windows (via `ascent-interpreter` 0.1.5). aarch64 uses interpreted evaluation.
- **Incremental Datalog evaluation**: the daemon now warms the rule engine cache after each index refresh, so subsequent `normalize rules run` calls retract and re-derive only affected strata rather than running a full cold evaluation.

### Improved

- 15 rounds of API polish: cleaner `--help` text, consistent report naming, complete error propagation (no silent swallowing), and improved error messages across all commands.

## [0.1.0] — 2026-02-01

Initial release on [crates.io](https://crates.io/crates/normalize). 38 published crates covering language support (84 languages, ~335 tree-sitter query files), symbol/import/call extraction, Datalog fact rules, syntax linting (94 built-in rules across 13 languages), manifest parsing, output formatting, and the `normalize` CLI binary.
