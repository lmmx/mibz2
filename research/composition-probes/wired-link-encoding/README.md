# wired-link-encoding: fewer bytes per retained row in the chase, from band structure

*Investigation `decoder-composition--wired-link-encoding` (mechanism `band-structured-link-encoding`),
24 December 2026. Exploratory record only: no `src/` change, nothing queued, no workstation run.*

**Verdict: STOP on the paper and constructor screen.** Every link that carries its own code needs
26–30 bits on every Open Wikidata block, so it stays at 4 bytes. The code is almost entirely
redundant given the source row: there are 1.23 distinct codes per 16 consecutive rows and 58.6
rows per run of equal code. Exact 3-byte and 18-bit encodings that rebuild the code from that
structure exist, and they never need an escape. But rebuilding the code costs the chase more per
hop than the smaller table can save. The largest gain any of them could show, before wiring is
charged, is about 0.5% of a fresh `decode_parallel` call, against a frozen 3% floor.

## Question

The owner asked for this direction in the session brief: shipped links are 4 B per retained row
(255–906 KiB a block, typically 445 KiB, against the i9-10900K's 256 KiB L2). Is there a
producer-side encoding of the same retained rows that puts fewer bytes in the dependent chase,
adds no dependent load and needs no costly conversion, and so lowers combined wiring + chase
time? The retained set is unchanged and a finished table is not relabelled. Wider lanes, gather,
boxed slabs, post-wiring contraction and offline atlas compression are closed already
(`frontier/dead-ends.tsv`).

## Decision rule (fixed before the timed runs; a one-repetition smoke run came first)

Proceed to a constructor or an i9 run only if some exact encoding's projected net saving is at
least **3% of a fresh `decode_parallel` wall**, where

  net = (projected free footprint gain on the i9) − (measured per-hop rebuild cost, scaled to the
  i9) − (wiring increment to produce the format).

Free footprint gains are the projector's: `links=3/4` gives −5.2% walk and `links=1/2` gives
−12.9% at one worker and −25.7% at ten (block 85; `docs/journal/2026-12-18-neon-projected-ideas.md`
A2; the 1/2 figure is marked provisional there). The chase at 10t_direct costs 1.605 ns per row,
about 17.7 ms of wall at 11.05 ms per ns per row (`research/cost-map/results/i9-prices.json`;
`docs/journal/2026-12-22-psi-closure-decay.md` §7.1).

## What a link holds, and what the band structure gives for free

The shipped chase (`out_tail_tour::run_out_u16_const_bits::<17 | 18, 12>`, Rank 7b, enabled by
`worker-kernel-stack` in the default build; `run_out_u16_v2_fast` is its 8-lane fallback) holds
one register per lane, the current link `x = next | code << bits`. Each hop emits `x >> bits` and
loads `links[x & mask]`. Wiring (`wire_fwd_edges_plain_avx2`) fills each band
`edges[dst..dst+span]` with `queue | code << bits` in two `vpmaskmovd` stores. Bands are visited
bucket by bucket, so writes are not in `dst` order, and the masks keep each store inside its band.

Census on the shipped default build at `origin/master` 89bf5174 (`census.patch`, a scratch hook
after `construct_capped`), over the pinned corpus `wikidata.bz2` (SHA-256 `82f65ace…`, rebuilt
from the `bench-data` windows). Output SHA-256 `3f075e30…` matched `bzip2 -dc` on every run.
There were 233 Open blocks, all forward-wired (`results/census.tsv`).

| quantity | value |
|---|---|
| retained rows m | 65,112 / 101,980 / 231,600 (min / median / max); 26,567,581 in all |
| `next` bits | 17 on 186 blocks, 18 on 46, 16 on 1 |
| code bits (dictionary) | 11 on 202, 12 on 27, 10 on 4 |
| bits a self-contained link needs | 26–30 (28 on 182 blocks); **0 of 233** fit 24 even with only a literal flag + byte (`bits + 9`) |
| literal rows | 81.58%; literal codes never descend in row order (0 descents), so a literal's code is the F-bucket of its source row |
| runs of equal code in row order | 1,945.7 a block, **58.6 rows a run** |
| distinct codes per aligned source window | 16 rows: 1.23 mean, 16 max; 64 rows: 1.89 mean, **41 max** (runs: 2.07 mean, 41 max) |
| distinct *predecessor* codes per target window | 16 rows: 6.59 mean; 64 rows: 13.95 mean |
| blocks whose table fits 256 KiB | 4 B: 1; 3 B: 21; 2 B: 187 |

So the code costs nearly nothing given the **source** row: a 6-bit field holding the run ordinal
mod 64, plus a 64-row base table, identifies it exactly on every block, because no 64-row window
holds more than 41 runs. Given the **target** row the code is spread out (6.6 codes per 16
rows), and building any target-keyed list means a scatter on every row. The trouble is that the
chase holds the link, not the row it came from. Rebuilding the code from the source row means
keeping the row index per lane (state = row instead of state = link) and adding table lookups to
every hop. A 2-byte link is out of reach whatever is done with the code, because `next` alone
needs 17–18 bits on 232 of 233 blocks (as `narrow-links` found).

## Constructor screen (exact, all 233 blocks)

`screen.rs` (standalone `rustc --edition 2021 -C opt-level=3`; the `_pc` runs add
`-C target-feature=+popcnt,+bmi2`) reads the real tables dumped by the census hook. It runs an
eight-lane chase, mirroring the inner step of `run_out_u16_v2_fast`, over five encodings of the same rows
from the same eight starts:

- **A**: the shipped 4 B link.
- **F3**: 3 B stride with the code not rebuilt. This is a free oracle: addressing cost only.
- **C3**: 3 B = `next | (run mod 64) << bits`; code = `runcode[b + ((field − b) & 63)]`, with
  `b = b64[u >> 6]`. Two off-chain L1 tables, 3.6 + 3.9 KiB on a median block.
- **F2**: `next` packed at 18 bits (2.25 B), code not rebuilt.
- **C2**: 18-bit packed `next`; code = `runcode[rank(u)]` over a run-start bitvector.

C3 and C2 reproduced A's code stream exactly on all 233 blocks (asserted every run). Timing: one
pinned VM core, minimum of 7 interleaved repetitions per block, two runs per build. Per-block
medians (`results/screen-*.tsv`):

| arm | ratio to A | added ns/hop |
|---|---|---|
| F3 (3 B, free) | 1.16–1.27× | +0.13 to +0.19 |
| C3 (3 B, exact) | 1.54–1.69× | +0.37 to +0.61 |
| F2 (18-bit, free) | 1.13–1.34× | +0.14 to +0.22 |
| C2 (18-bit, exact, popcnt) | 2.28–2.30× | +0.82 to +0.85 (+1.8 to +3.4 without popcnt) |

On this VM every table sits in its 2 MiB L2, so the screen isolates what each format adds per
hop. It cannot show the footprint gain, which only the i9's 256 KiB L2 can. Even the free
3-byte arm is slower here. The `lea` for `3·u` sits on the dependent chain, and about 3 in 64
unaligned loads cross a cache line.

The 8-lane harness understates the rebuild's cost in the shipped kernel. Rank 7b reaches 12
lanes only by freeing the general registers spent on a dynamic shift and mask, and
`wide-lane-chase` found 12 to be the spill-free limit (24 stack operations at 12 lanes without
that). A per-lane source row adds 12 live registers, so the exact arms would spill there or fall
back to 8 lanes.

## Projection against the rule

- **C3** (25% fewer bytes). Free gain −5.2% of 1.25–1.6 ns per row is 0.065–0.083 ns per hop at
  one worker. A generous ten-worker reading, half of the provisional 1/2 figure, is about
  −13%, or 0.21 ns. The rebuild adds +0.37–0.61 ns per hop on the VM. Scaled by clock alone
  (2.1 → 5 GHz) that is +0.16–0.26 ns on the i9, which already cancels the gain. Wiring has to
  pack 4 → 3 bytes, with a read-modify-write blend at every band end because `vpmaskmovd` works
  on whole dwords, and it has to number runs in `dst` order, which the bucket-order band loop does
  not visit. Even at a single extra nanosecond per band (3.5–8 ns is a removed band's marginal
  price, #3878), 3,553 bands add about 0.03 ns per row. Best net: about +0.05 ns per hop at ten
  workers, about 0.5 ms, roughly **0.5% of wall**. Below 3%.
- **C2** (44% fewer bytes; the mean table would be 250 KiB). Free gain at most about −20% at ten
  workers (0.32 ns). The rebuild adds +0.82 ns per hop on the VM, about +0.35 ns scaled. Producing
  18-bit fields from bands written out of `dst` order needs bit-level read-modify-write at both
  ends of every band. Net is negative. Below 3%.
- **Line-local formats** (rows plus a code header in one 64-byte line). A run boundary every 58.6
  rows makes the header cheap in bits. But a row's position inside a line is not a power of two
  in bytes, so the pointer has to become `(line, slot)` or a bit address, which adds 1–5 bits or
  4–8 dependent ALU operations on the chain. Iterating the bit budget brings the format back to
  about 3 B per row (C3's case) with more arithmetic on the chain.
- **Codes rebuilt downstream** (the chase emits the row index, spelling finds the code). The
  index needs 17–18 bits, so the u16 tape becomes u32: +2 B per row of tape written during the
  chase, against 1–1.75 B per row saved in links. That makes the resident set larger.

No exact encoding reaches the 3% floor, so no constructor and no i9 run follows. The rule spends
nothing on a measurement that could not change the verdict: even the free oracle's generous 10-worker
ceiling at 3/4 (−13%, 0.21 ns per hop) is about 2.3% of wall before any rebuild or wiring cost.

## What this leaves (reopen conditions)

- The redundancy is real and exact: 58.6 rows per code run, a 6-bit field that never needs an
  escape, and literal code = F-bucket of the source row. A chase that already keeps the source
  row per lane at no cost, or a consumer that reads codes in row order rather than tour order,
  could take the code out of the link for almost nothing.
- A measured i9 free oracle (A against F3 at 1 and 10 concurrent copies, this harness unchanged)
  showing a 3-byte stride gaining at least 15% of chase time would reopen C3. The 1/2 projector
  figure is the only evidence pointing that way, and it is provisional.
- Hardware with byte-granular masked stores (AVX-512BW) removes the read-modify-write cost at
  band ends from the wiring side, but not the rebuild cost in the chase.

## Reproduce

```sh
git worktree add /tmp/wt 89bf5174b7d688baa31b74cc22eb6cfae4620adb
git -C /tmp/wt apply "$PWD/research/composition-probes/wired-link-encoding/census.patch"
(cd /tmp/wt && CARGO_TARGET_DIR=/tmp/wt/t cargo build --release --example bzcat)
WLE_CENSUS=1 WLE_DUMP=/tmp/links.bin /tmp/wt/t/release/examples/bzcat 4 < wikidata.bz2 2> census.raw | sha256sum
rustc --edition 2021 -C opt-level=3 research/composition-probes/wired-link-encoding/screen.rs -o /tmp/screen
taskset -c 1 /tmp/screen /tmp/links.bin 7 > screen.tsv
```

`wikidata.bz2` is built with `bench/wikidata.py build` from the `bench-data` branch's
`windows/wikidata-20261019/` (the `windows` example's `lbzip2` cross-check was given a
`bzip2 -dc` shim here because `lbzip2` is not installed; the corpus SHA-256 check passed).
