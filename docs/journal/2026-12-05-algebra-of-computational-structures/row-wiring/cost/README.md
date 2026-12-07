# Source counts of the two forward wires

**Cited.** The source pin is `1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b`.
At that commit `src/open.rs:622–653` implements the unqueued record rescan,
`src/open.rs:905–936` implements the queued band scan, and `src/open.rs:70–92`
defines the packed 8-byte band. All counts below are source-level events.

**Checked.** The checker extracts the pin's `src/` into a temporary directory.
It increments counters at the two actual unqueued band-index expressions and runs
both induced constructors, with and without the retained-rank queues, on the
same records. On all 233 admitted blocks it compared the full forward edge
vectors, dictionary lengths, spelling pools, inline tables, marks, band counts
and bit widths. For every edge it separately constructs the dense stable FL
permutation, checks every expansion byte, checks that all intermediate rows are
unretained, and checks the final retained rank. It decodes all 431 recovered
streams through the ordinary Open and fallback routes, comparing the bytes
after RLE1 against the independent libbz2 reference.

| Checked source event | First 117 | Remaining 116 | All distinct | Wikidata x4 |
|---|---:|---:|---:|---:|
| Capped u16 records rescanned | 8,229,051 | 8,091,883 | 16,320,934 | 65,283,736 |
| Bands visited by queued wire | 398,488 | 429,370 | 827,858 | 3,311,432 |
| Current band references in unqueued wire | 7,282,713 | 7,155,925 | 14,438,638 | 57,754,552 |
| Preceding band end references in unqueued wire | 7,281,432 | 7,154,798 | 14,436,230 | 57,744,920 |
| Returned words in either wire | 13,042,101 | 13,525,480 | 26,567,581 | 106,270,324 |

**Checked cost.** The rescanned record extent is 130,567,472 B per x4 decode. A
sequential visit to every queued band covers 26,491,456 B of packed bands. The
unqueued wire addresses its current band once per intersection and the preceding
band's end when its cursor is positive. The physical load size, duplicate
accesses eliminated by the compiler, cache service and DRAM traffic cannot be
read from those expression counts. The checker has no timer and records no
performance counters.

**Checked reproduction.** With the recovered block directory made as in the
adjacent investigation, run the following from the repository root. The corpus
window pin is `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a:windows/wikidata-20261019/`.
The generating run used rustc 1.99.1 and the complete ledger's SHA-256 was
`6b3ad8ec0699b42d6ec4aa6593071f783aa6499926386bd47effe3f4e8a4371f`.

```sh
cost=docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/cost
python3 "$cost/audit.py" "$blocks" > observed.tsv
cmp observed.tsv "$cost/by-block.tsv"
```
