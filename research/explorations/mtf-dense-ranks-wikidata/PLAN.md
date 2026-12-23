# MTF dense ranks on Wikidata and text: frozen plan

Claim `mtf-dense-ranks-wikidata` (owner direction, 18 December 2026, speedup swarm item 6).
Frozen 2026-12-18 before any census or timing, at master `f2e6f4da4d3b0847926e49fbe23c4c6d224d1849`
(src identical to v0.5.33 for `src/mtf.rs`, `src/runs.rs`). VM: 4 vCPU x86-64 AVX2 cloud host.

## Inputs

- `corpora/wikidata.bz2` (x1, SHA-256 `82f65ace…c29915`, 431 blocks, 209,700,196 B out) and
  `wikidata-x4.bz2` (four concatenated copies), built by `bench/wikidata.py` from `bench-data`.
- `corpora/text/text.bz2` (`b8e4b956…64d3a7`) and `text-x4.bz2` (`a50717c1…fef7b`), from
  `research/explorations/consume-in-worker-cache/gen-text.sh`.
- x4 is four copies of x1 block-for-block, so a per-block census of x1 is exact for x4; it is
  reported for x1 and multiplied.

## Stage 1: census (no timing)

Per block, from the scanner's compact symbols, at the pin above (`census.rs` appended to the
crate root, as #3505's `census.sh` did):

- route: `runs::takes_runs_compact` (records route, `runs::front_*`) or the column route
  (`mtf::mtf_compact`), plus #3505's `recency::prefer` selector value;
- symbols, literals (symbol >= 2, below EOB), run symbols, output rows `n`;
- literal rank histogram, where rank = symbol - 1: ranks 1..16, 17..31, 32..255 (symbol >= 33:
  the second level, `second()`'s seven-row scan), 255+ (`pos256`).

Derived: literals per output byte, and the share of literals and of all moves reaching the
second level, aggregated per corpus and per route.

## Stage 1 decision (frozen)

Upper bound on what any MTF list representation can save, before building one: dense-rank
buckets change only the cost of a literal's list move, which is one part of the MTF/RLE2 front
pass. Bound A (cheapest, decisive if small): the whole front pass. Time the production front on
each corpus's own blocks, single thread, exactly as the decoder dispatches it
(`runs::front_compact` for records-route blocks, `mtf::mtf_compact` for column-route blocks),
7 rounds after one warm, median per round summed over blocks. Denominator: whole single-thread
decode CPU of the same corpus (`mibz2::decode`, default release build, same rounds). Bound B
(only if A is at or above the floor): A minus the time of the same front with every literal's
byte precomputed and its list move removed (an oracle, never a candidate).

- **STOP** if bound A (else bound B) is below 8.5% of the whole
  single-thread decode CPU on Wikidata x1: no list representation can clear the 8.5% floor, so
  no candidate is built or timed; append a scoped `frontier/dead-ends.tsv` row and record that
  `bench-recency-buckets-i9` should not consume i9 time for primary full-decode throughput.
- Otherwise build the dense-rank variant in the active Wikidata path (stage 2 below, frozen
  separately before its timing in this file).

The oracle is an upper bound only; it is never a candidate. A move cost under the floor is
decisive because a real representation can only recover part of it.

## Stage 2 (only if stage 1 passes)

Default and `-C llvm-args=-x86-branches-within-32B-boundaries` builds; exact against libbzip2
(SHA-256 of output) on Wikidata x4 and text x4, malformed parity via the existing fuzz/mutants
suites; wall, CPU and instructions per output byte; 15 paired rounds at 1 and 4 threads.
WIN only if Wikidata x4 paired wall ratio upper CI bound < 0.915 in both builds and text x4's
lower bound is not above 1.0 (no regression). Anything else STOPs with a dead-ends row.

Budget: 3 h of agent work, VM only; no i9 spend unless stage 2 WINs.
