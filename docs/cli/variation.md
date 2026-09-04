# normalize variation

For every position in the syntax tree, count which forms appear there and list the minority ones. The corpus is its own reference: a form is only "minority" relative to what the same corpus does elsewhere in the same position.

```
normalize variation [path] [--top N] [--sites N] [--by total|average]
```

## Arguments

| Argument | Description |
|----------|-------------|
| `[path]` (positional) | File or directory to count. Default: current directory. |
| `--top N` | How many groups to show. Default 20; `0` shows all. |
| `--sites N` | How many sites to list per minority form. Default 5; `0` lists all. |
| `--by total\|average` | Group order. `total` (default): minority bits summed over the group, so large positions with many forms come first. `average`: bits per minority site, so positions whose minorities are rarest come first regardless of size. |

`--top`, `--sites`, and `--by` only change the display. Nothing in the counting has a threshold.

## Output

One block per group. A group is a position: `(grammar, parent kind, field name)`. Within it, every node kind or literal token observed there, most common first, with its count, its share of the group, and its cost in bits (`-log2 share`). Minority forms list their sites.

```
3 files, 412 groups (showing 20)

typescript binary_expression.operator  (754 sites, 2 forms, 169.6 minority bits)
      714   0.947    0.08  ??
       40   0.053    4.24  ||
             src/config.ts:41:22
             src/config.ts:88:19
             ...
```

Groups are ordered by the total bits their minority forms cost, so the ones most worth reading come first. Both named nodes and anonymous tokens (operators, keywords, punctuation) are counted; punctuation groups have one form and sort last.

`--json`, `--jq`, and `--jsonl` work as on every command.

## What it does and doesn't do

It reports variation at a position. It never says two forms mean the same thing, and it never rewrites anything. Whether a minority form is a mistake, a deliberate exception, or a different thing altogether is the reader's call.

See `docs/design/strict-validation-and-context-surfacing.md`.

## Example

```
normalize variation crates/ --top 5
```
