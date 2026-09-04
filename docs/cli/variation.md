# normalize variation

Count which forms appear in each group of a corpus, under several groupings, and list the minority ones. The corpus is its own reference: a form is only "minority" relative to what the same corpus does elsewhere in the same group.

```
normalize variation [path] [--top N] [--sites N] [--by total|average] [--group position|tokens|names]
```

## Groupings

A grouping is one way of reading the corpus into `(key, value)` observations. None is privileged; each sees some things and erases others, so all of them run by default and each section of the report is labelled with its grouping.

| Grouping | Key | Value | Sees | Blind to |
|----------|-----|-------|------|----------|
| `position` | grammar, parent kind, field name | node kind, or a token in a labelled field | `??` vs `\|\|` under `binary_expression.operator`; a block vs a bare statement as an `if` body; comment presence under a block | anything the grammar factors as two unrelated kinds |
| `tokens` | grammar, the previous two leaf tokens | the next leaf token | `function` vs `const` after `export`; `{` vs a statement after `if (...)` | anything not visible in a short window |
| `names` | grammar, parent kind, field name | identifier text | a name no other site in that slot uses | everything that is not a name |

Adding a grouping is implementing `normalize_mdl_ast::Grouping`.

## Arguments

| Argument | Description |
|----------|-------------|
| `[path]` (positional) | File or directory to count. Default: current directory. |
| `--top N` | How many groups to show per grouping. Default 20; `0` shows all. |
| `--sites N` | How many sites to list per minority form. Default 5; `0` lists all. |
| `--by total\|average` | Group order. `total` (default): minority bits summed over the group, so large groups with many forms come first. `average`: bits per minority site, so groups whose minorities are rarest come first regardless of size. |
| `--group NAME` | Run one grouping only. Default: all. |

All four flags only change the display. Nothing in the counting has a threshold.

## Output

One section per grouping, one block per group. Within a block, every value observed, most common first, with its count, its share of the group, and its cost in bits (`-log2 share`). Minority values list their sites.

```
76 files

== position: key: parent kind and field; value: node kind or labelled token (197 groups, showing 20)

typescript binary_expression operator  (754 sites, 2 forms, 169.6 minority bits)
      714   0.947    0.08  ??
       40   0.053    4.24  ||
             src/config.ts:41:22
             ...
```

`--json`, `--jq`, and `--jsonl` work as on every command; the JSON carries `sections[].groups[].key` as a list.

## What it does and doesn't do

It reports variation within a group, under each grouping. It never says two forms mean the same thing, and it never rewrites anything. Whether a minority form is a mistake, a deliberate exception, or a different thing altogether is the reader's call. Where two groupings disagree about a site, that is a finding too.

See `docs/design/strict-validation-and-context-surfacing.md`.

## Example

```
normalize variation crates/ --group tokens --by average --top 5
```
