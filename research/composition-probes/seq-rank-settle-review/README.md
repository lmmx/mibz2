# Review of the sequential rank settlement (#4012)

Reviewed: `c8bd00716593b4423280679c370d9312f7e97811`. Producer at the pin: `c92ce3b1` (#3940). Repaired producer: `0918f871`,
whose `src/` is unchanged at `3e28f5db`. The verdict is in the review on #4012 and in
[the delta](../../../frontier/deltas/2026-12-24-review-4012-seq-rank-settle.md).

`L1` to `L9` are the first 60 MB of decoded Wikidata x1, recompressed with `bzip2 -1` to `-9`. Every other input matched
#4012's `results/inputs.sha256`.

## Where blocks stop

Counts on undamaged files: producer attempts, completed fronts, completed constructions, settled blocks.

| input | `c92ce3b1` | `0918f871` |
|---|---|---|
| `L1` | 601 / 14 / 12 / 12 | 601 / 546 / 546 / 514 |
| `L2` | 301 / 131 / 23 / 23 | 301 / 285 / 285 / 285 |
| `L3` | 201 / 192 / 180 / 180 | 201 / 192 / 192 / 192 |
| `L9` | 67 / 67 / 67 / 67 | 67 / 67 / 67 / 67 |
| Wikidata x1 | 383 / 232 / 232 / 232 | 383 / 232 / 232 / 232 |

At `-2` the front mostly finishes, but it leaves too little of the block's buffer for the constructor. The stock route
then decodes the block again. Extra room in the buffer removes both kinds of refusal.

## Instructions (callgrind, whole process, first 12 MB)

| input | stock | `c92ce3b1` |
|---|--:|--:|
| `-1` | 276,477,741 | 283,432,121 |
| `-2` | 220,264,711 | 263,898,121 |

## Damaged files

`transcripts.rs` goes in `examples/` of a stock tree and of the overlay, and its lines are compared. It records length, hash and
the terminal events, through `read` or, with `REV_BUF=1`, through `fill_buf`. (`--cfg review_hits` expects counters added by hand.)
The overlay ran under AddressSanitizer with debug assertions.

- `c92ce3b1`: 2,517 cases through `read` and 1,054 through `fill_buf`. No report, no difference.
- `0918f871`: 1,044 cases through `fill_buf`. No report, no difference.
- One input puts blocks after 46 MB of a single byte, so the retained block is far longer than the next one needs.

Two mutants of the consumer, 683 cases each way:

| mutant | differing through `read` | through `fill_buf` |
|---|--:|--:|
| refusal does not clear the block | 11 | 405 |
| CRC mismatch does not clear the block | **0** | 39 |

## Timings

[timings.txt](timings.txt), from `pair.py` (tidied after the runs: arms are now arguments).
