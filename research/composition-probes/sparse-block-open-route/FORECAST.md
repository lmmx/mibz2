# Forecast: #4233's reader with sparse blocks sent to the open kernel

Written 1 January 2027, 13:12 UTC, before the combined source was built on master or timed against 0.5.42 beyond the exploratory readings in `../stream-fallback-width/RESULTS.md`, which were known. #4233's i9 result was known too. #4233's own forecast and LOSS are unchanged.

**Candidate.** 0.5.42 with the chunk-indexed streaming reader exactly as #4233 measured it (`3eaa17ed1`), and one change to which kernel takes a block: a block with fewer than one run record in 64 rows, at most 64 retained rows, at most 64 strips and an elimination within one step for 256 rows goes to the open kernel instead of `Segmented`. No limit on how many blocks decode at once.

**Why both.** The route alone speeds up neither Wikidata nor `text`, so the performance policy gives it no primary gain. The reader alone lost on the generated pattern file.

## i9-10900K, candidate over 0.5.42, ordinary `BzReader::parallel` through `Read`

| file | 10 threads | 2 threads | peak RSS, 10 threads |
|---|---|---|---|
| Wikidata | 0.83 to 0.88 | 0.97 to 1.03 | +8 to +16 MiB |
| Wikidata x4 | 0.86 to 0.89 | 0.99 to 1.01 | +6 to +14 MiB |
| text | 0.83 to 0.86 | 0.99 to 1.01 | +3 to +9 MiB |
| **pattern-gen, 44 blocks** | **0.15 to 0.40** | 0.20 to 0.50 | **at most 1.00x** |
| pattern, six blocks | 0.25 to 0.65 | 0.25 to 0.60 | at most 0.90x |
| records, random | 0.85 to 0.89 | 0.99 to 1.01 | at most 1.12x |
| runs, onebyte | 0.65 to 0.80 | 0.85 to 1.02 | at most 1.05x |

Wikidata, `text`, `records` and `random` have no block the new route takes, so their forecast is #4233's measurement and no more. 8 GB/s on Wikidata is not expected: this changes none of its work.

## What would falsify it

- `pattern-gen` at 10 threads above 0.60: memory traffic from `Segmented` was not the main cost there.
- Any file without sparse blocks moving by more than 3% from #4233's measurement at 10 threads: the change reaches blocks it should not, or code placement moved.
- Output or error different from 0.5.42's on any input: stop.
