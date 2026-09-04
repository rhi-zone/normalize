# normalize variation

Count which values appear in each group of some data and list the minority ones. The data is its own reference: a value is only "minority" relative to what the same data does elsewhere in the same group.

```
normalize variation [path] [--source NAME] [--facts FILE] [--top N] [--sites N] [--forms N] [--by total|average]
```

## Input

The counting takes observations of the form `(key, value, site)` and does not care where they came from. Two ways to feed it:

- **`--facts FILE`**: one JSON object per line, `{"key": ["...", "..."], "value": "...", "site": "..."}`, produced by anything. The report has one section, `facts`.
- **`[path]`** (default: the current directory): the sources bundled with this command produce observations from it. All of them run by default; `--source NAME` runs one. None is privileged; each sees some things and erases others. A source is a function from a path to observations.

| Source | Key | Value | Sees |
|--------|-----|-------|------|
| `position` | grammar, parent kind, field name | node kind, or a token in a labelled field | `??` vs `\|\|` under `binary_expression.operator`; a block vs a bare statement as an `if` body; comment presence under a block |
| `tokens` | grammar, the previous two leaf tokens | the next leaf token | `function` vs `const` after `export`; `{` vs a statement after `if (...)` |
| `names` | grammar, parent kind, field name | identifier text | a name no other site in that slot uses |
| `shapes` | grammar | a named subtree's shape (kinds only, no leaf text), for subtrees of four or more named nodes | the same structure repeated anywhere, however it is named |
| `layout` | `fs`, depth, the parent directory's layout | the directory's own layout (`dir`, `file(.ext)` counts) | a directory whose contents are unlike its siblings-in-position |

## Arguments

| Argument | Description |
|----------|-------------|
| `[path]` | File or directory. Default: current directory. Ignored with `--facts`. |
| `--facts FILE` | Read observations from a JSONL file instead of producing them. |
| `--source NAME` | Run one bundled source only. Default: all. |
| `--top N` | Groups to show per section. Default 20; `0` shows all. |
| `--sites N` | Sites to list per minority value. Default 5; `0` lists all. |
| `--forms N` | Values to list per group. Default 20; `0` lists all. |
| `--by total\|average` | Group order. `total` (default): minority bits summed over the group, so large groups with many forms come first. `average`: bits per minority site, so groups whose minorities are rarest come first regardless of size. |

The display flags only change what is shown. Nothing in the counting has a threshold.

## Output

One section per source, one block per group. Within a block, every value observed, most common first, with its count, its share of the group, and its cost in bits (`-log2 share`). Minority values list their sites.

```
== position: key: grammar, parent kind, field; value: node kind or labelled token (61220 observations, 197 groups, showing 20)

typescript binary_expression operator  (754 sites, 2 forms, 169.6 minority bits)
      714   0.947    0.08  ??
       40   0.053    4.24  ||
             src/config.ts:41:22
             ...
```

`--json`, `--jq`, and `--jsonl` work as on every command.

## What it does and doesn't do

It reports variation within a group, under each source. It never says two values mean the same thing, and it never rewrites anything. Whether a minority value is a mistake, a deliberate exception, or a different thing altogether is the reader's call. Where two sources disagree about a site, that is a finding too.

See `docs/design/strict-validation-and-context-surfacing.md`.

## Examples

```
normalize variation crates/ --source tokens --by average --top 5
normalize variation --facts observations.jsonl --top 0
```
