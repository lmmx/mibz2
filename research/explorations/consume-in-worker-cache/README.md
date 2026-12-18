# consume-in-worker-cache: consumers that run where the block was decoded

*Claim `consume-in-worker-cache` (owner direction, 18 December 2026; #3661 idea c1). Exploratory
record (rule R1): no `src/` change on master, no production gate touched.*

**Question.** Call a consumer on the worker that decoded each block, while its bytes are in that
worker's cache, so that no whole-output destination ever exists. Does it beat
`decode_parallel` followed by the same consumer, for a cheap consumer (a hash), a stateful one
(a newline index) and a realistic one (a JSON tokeniser)?

**VM answer.** Yes, for all three, by far more than the 8.5% floor at 4 workers on Wikidata ×4 in
both builds: cb/baseline **0.67** (hash), **0.73** (newline index), **0.72 / 0.79** (tokeniser,
default / JCC-32B). Nothing regresses beyond the floor in any of the 36 cells. Most of the gain
is the destination's absence, not cache residence. On this VM the destination is
dominated by first-touch page faults. All three consumers go to the i9 under the frozen rule in
[`i9/README.md`](i9/README.md).

## What was built

- [`hook.patch`](hook.patch): a research-only hook in `src/parallel.rs`'s `worker` loop
  (`parallel::block_hook`). It calls `f(block index, decoded bytes)` on the worker after the block
  is decoded and CRC-checked, before it is published to the ordered reader. It is applied to a
  worktree of base `2e84279f5e9a` and never to master. Unset, nothing changes.
- [`harness/`](harness): the arms, the three consumers and their sequential references.
  - `dp`: `decode_parallel` only.
  - `dp+seq` / `dp+par`: `decode_parallel`, then the consumer over 1 MiB pieces on 1 or W threads.
  - `lent`: shipped `StreamDecoder` blocks consumed on the calling thread; no destination.
  - `cb0`: the hook with no consumer.
  - `cb`: the consumer in the hook. Parts are folded in stream order on the calling thread as it
    drains the blocks.

  The baseline for the rule is the faster of `dp+seq` and `dp+par`.
- [`PREDICTION.md`](PREDICTION.md), frozen and pushed (75bf6e06) before any timed run;
  [`run.sh`](run.sh), [`summarise.py`](summarise.py), [`gen-text.sh`](gen-text.sh).

### The consumers and their seams

Workers finish blocks out of order, so every consumer is split into a per-piece kernel and an
in-order fold that carries state across seams.

- **hash**: CRC-32C (Castagnoli) of the whole output, SSE4.2 three-lane.
  - Per piece: a zero-seeded register.
  - Seam: `crc(A‖B) = shift(crc A, |B|) ⊕ crc B`, a GF(2) operator applied by repeated squaring.
- **newline index**: the absolute offset of every `\n`, as `Vec<u64>`, found with AVX2.
  - Per piece: local `u32` offsets.
  - Seam: add the piece's base, known once all earlier lengths are.
- **JSON tokeniser**: simdjson stage-1 classification of every unescaped opening quote and every
  `{ } [ ] : ,` outside a string. The deliverable is counts by kind, the sum and sum of squares
  of token positions, and the nesting depth's final, maximum and minimum values.
  - Entry string state: a piece's entry state is unknown when it is tokenised, but every
    candidate's class under "entered inside" is the complement of its class under "entered
    outside". The kernel therefore accumulates both at once.
  - Entry escape: an escape carried in flips the escape status of exactly one byte, the first
    byte after the piece's leading backslash run. When that byte is a quote, the fold adds or
    removes the quote and takes the other accumulator for everything after it.
  - Unit tests check every one- and two-cut of adversarial strings, and random 20 kB inputs at
    nine piece sizes, against a sequential scalar reference.

## Exactness (R3)

- **Decoded bytes**: equal to libbzip2's output (`bzip2 -dc`) for both routes (`decode_parallel`
  and the `StreamDecoder` blocks) on Wikidata ×4 (838,800,784 B) and text ×4 (268,435,456 B), at
  W = 1, 2 and 4.
- **Consumers**: each deliverable is identical to the sequential reference over libbzip2's bytes
  on every arm (`dp+seq`, `dp+par`, `lent`, `cb`) at W = 1, 2 and 4: 39 of 39 checks per corpus
  ([`results/exact-*.txt`](results/)), rerun after the CRC-32C fix below.
- **Block CRCs**: checked on every block, because both routes are the shipped decoder.
- **Malformed input** ([`results/malformed.txt`](results/malformed.txt)): `cb` and `lent` give
  exactly `decode_parallel`'s error, including the stored and computed CRCs, at W = 1 and 4. The
  cases are a truncated stream, a bit flip, a corrupted block CRC, a corrupted stream CRC and
  trailing garbage.

## VM results (R4)

The VM is a 4-vCPU Xeon at 2.1 GHz with 2 MiB L2 per core and a 260 MiB L3. Transparent huge
pages are `madvise`. Each cell is 15 rounds with the arm order rotated, after a warm-up.

Medians, cb / baseline:

| corpus, W | hash def / jcc | newline def / jcc | tokeniser def / jcc |
|---|---|---|---|
| Wikidata ×4, 1 | 0.910 / 0.922 | 0.926 / 0.916 | 0.941 / 0.951 |
| Wikidata ×4, 2 | 0.865 / 0.843 | 0.853 / 0.866 | 0.929 / 0.915 |
| **Wikidata ×4, 4** | **0.668 / 0.675** | **0.734 / 0.731** | **0.723 / 0.787** |
| text ×4, 1 | 0.979 / 0.944 | 0.944 / 0.950 | 0.966 / 1.006 |
| text ×4, 2 | 0.933 / 0.935 | 0.906 / 0.908 | 0.944 / 0.944 |
| text ×4, 4 | 0.876 / 0.845 | 0.839 / 0.840 | 0.884 / 0.889 |

The paired per-round ratios and their 95% bootstrap intervals are in
[`results/summary.tsv`](results/summary.tsv). At W = 4 on Wikidata every interval lies below
0.82. Raw rows are in [`results/timing.tsv`](results/timing.tsv).

**Frozen verdict.** All three consumers pass: below 0.915 at W = 4 on Wikidata ×4 in both builds,
with no cell above 1.085. The prediction is beaten at W = 4. It froze 0.88, 0.89 and 0.93, and
expected the tokeniser to be null.

### Where the gain comes from

Wikidata ×4, W = 4, default build; medians in ms:

| arm | hash | newline | tokeniser |
|---|---|---|---|
| dp (decode only) | 657 | 588 | 635 |
| cb0 (no destination, no consumer) | 468 | 431 | 464 |
| dp+par (baseline) | 746 | 616 | 874 |
| lent (calling-thread consumer, no destination) | 506 | 443 | 1006 |
| cb | 498 | 453 | 632 |

1. **The destination is most of it.**
   - cb0/dp is 0.71–0.73 at W = 4 on Wikidata ×4: the fresh 839 MB output costs over a quarter
     of `decode_parallel`'s wall.
   - It is mostly first-touch faults. The `dp` arms take about 211k minor faults and 420–490 ms
     of system CPU per decode; `cb` takes about 5.7k faults and 40–50 ms.
   - On text ×4 (256 MiB, about the L3's size) the destination costs less (cb0/dp 0.88–0.89), and
     so does the gain.
2. **Cache residence matters little for cheap consumers.**
   - For the hash and the newline index, `lent` reaches the same ratios as `cb` (0.68 and 0.72).
   - Consuming each block on the calling thread, after the reader hands it over, is nearly as
     good once no destination exists. The consumer is fast enough to keep up, and the block is
     still in L2 or L3.
3. **Placement matters for expensive consumers.**
   - At W = 4 the tokeniser serialised on the calling thread (`lent`) is 1.15× the baseline, while
     `cb` spreads it over the workers (0.72).
   - At W = 1 the reverse holds: `lent` (0.66) uses the idle calling thread as a second core.
   - A consumer route should go where a core is idle. It is not tied to the worker's cache.
4. **Instructions are unchanged** (R5, Cachegrind, W = 1, Wikidata ×1,
   [`results/ir-per-byte.tsv`](results/ir-per-byte.tsv)).
   - Decode is 20.01 Ir/B with a destination and 19.78 without: the copy is 0.24 Ir/B.
   - The consumers add 0.85 Ir/B (hash), 0.24 (newline index) and 12.4 (tokeniser).
   - `cb` runs 0.18–0.24 Ir/B fewer instructions than `dp+seq`. The gain is memory and faults,
     not instructions.
   - These are whole-process figures under Valgrind, which includes the scanner, and they are
     not comparable with the 13 Ir/B worker-only figure of Neon round 2.

## Caveats

- **The VM cannot show the i9's 7–10 worker L3 regime.** The 4-vCPU VM is also oversubscribed in
  the `dp` arms: `decode_parallel` runs a calling-thread copy and a first-touch helper beside four
  workers. The i9 decides.
- **The VM's large destination cost is partly a fault-provisioning property** (4 KiB pages under
  THP `madvise`). The i9's direct contiguous route provisions memory differently (#3478 studied
  huge pages), so its destination may cost less there.
- **The callback sees a block before the ordered reader knows earlier blocks are good.** In a
  failed stream, `cb` may consume blocks after the failing one. The fold stops at the error, but a
  production API must document or buffer that. It is an API property, not a measured cost.
- **One sizing round before the timed runs exposed a slow CRC-32C combine**
  ([`results/sizing-run-pre-fix.txt`](results/sizing-run-pre-fix.txt)): it rebuilt a GF(2)
  operator per 3 KiB stripe, at about 5 ns/B. It was fixed with prebuilt tables before any timed
  run. The prediction's ~0.1 ns/B assumption stands, and the sizing rows are not evidence.
- **text ×4 is regenerated from the repository at 8bb59f60** (`gen-text.sh`; text.bz2 SHA-256
  `b8e4b956…`). Its SHA-256 was not recorded by the earlier probe, so it is pinned here.

## Next

`just bench-consume-in-worker-cache-i9` ([`i9/run.sh`](i9/run.sh), rule and predictions in
[`i9/README.md`](i9/README.md)). The i9 adds 7 and 10 threads and the same arms, plus the
memory-controller bytes per output byte where `perf` may count them. Each consumer is either kept
there or gets a dead-ends row. A production route, a public per-block consumer API, would be a
separate claim and needs an owner API decision. It sits beside the open
`parallel-decoder-pool-and-sysfs-cache` and `stabilise-read-block` questions in `needs_louis`.

How to reproduce: from the repository root, with `corpora/wikidata.bz2` (`bench/corpus.sh`),
`cat` it four times into `corpora/wikidata-x4.bz2`, run `sh <this dir>/gen-text.sh corpora/text`,
then `bzip2 -dc` each into a `.ref` file. Then run `<this dir>/run.sh`, and the `harness check`,
`err` and `one` (Cachegrind) commands as in `results/`.
