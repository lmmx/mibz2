# x4-dig lens 2: construct-from-entropy — results

Owner run 20261217T204856Z-ac351a. Research only: staged copies of `v0.5.33` (3271d52f), no
`src/` change, no i9 or workstation run. Corpus Wikidata x4 (4 x `corpora/wikidata.bz2`,
x1 SHA-256 82f65ace…29915, 838,800,784 B). Timed call: `attempt_budget` (the direct
contiguous route `decode_parallel` takes on the i9) with production fallback charged, through
`examples/dig.rs` (`driver.rs`); every timed binary first passes `dig verify` (byte-exact
against `mibz2::decode` at W=4, plus truncation, bit-flip and CRC-flip error parity).
Core-ms = user+sys of the process around the call (getrusage). VM: 4 vCPU Xeon 2.30 GHz,
rustc 1.99.1, THP madvise. Builds: default and JCC-32B
(`-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp`).
Runner `run.py` (fresh process per cell, order rotated and reversed per round, 2 calls per
process, the second scored), scorer `score.py` (paired per-round ratios).

**VM noise is large tonight:** paired per-round ratios between identical work span ±10–15%
(e.g. Q W=4 core-ms 1972–2329 within one run). Medians of 7 rounds resolve ~3–5%, enough to
kill ceilings against a 10% bar, not to rank 1–2% effects.

## Round 1

Idea list and best-case reasoning: [IDEAS.md](IDEAS.md). Stage price list (arm `T`, timers
only, JCC, W=1, x4): huff 230, front 183, first pass 178, induction 333, wiring 89, capture
163 (edited length 21 + chase 140), emit 681 (spelling + tile CRC + destination first touch),
total ~1880 core-ms. 10% ≈ 190 core-ms.

### O1 — the first pass (and the front) made free: in-situ marginal cost

Arm `D1` runs `construct_first_slot8` twice per block (idempotent: index-addressed writes,
`OutQMeta::new` resets the spill), arm `DF` runs `front_compact` twice. Output exact (both
verified). `core(arm) − core(Q)` is the most that making that stage free could remove,
including its cache effects on neighbours. Raw `raw/o1-w4.jsonl`, `raw/o1-w1.jsonl`, n=7.

| build | W | Q core-ms med | D1 − Q | D1/Q paired med [min,max] | DF − Q | DF/Q paired med [min,max] |
|---|---:|---:|---:|---|---:|---|
| default | 4 | 2228 | +105 | 1.023 [0.984, 1.181] | +91 | 1.062 [0.932, 1.116] |
| JCC-32B | 4 | 2139 | +174 | 1.105 [0.987, 1.182] | +170 | 1.069 [0.951, 1.171] |
| default | 1 | 1845 | +91 | 1.059 [0.917, 1.279] | +241 | 1.163 [0.949, 1.287] |
| JCC-32B | 1 | 1820 | +210 | 1.081 [0.976, 1.155] | +177 | 1.086 [1.026, 1.435] |

Ceiling of "the first pass falls out of the front for free": **2–6% (default), 8–10% (JCC)**
of total in-API core-ms. The fold mechanism (idea 1) cannot reach the whole stage: its
OutQ stores, strip writes and per-run counting remain; what disappears is the record
write/read and one loop's control. The recorded fold measurements (dead-ends rows 2, 58, 72)
cut front+first by 13–28% when they ran; on tonight's ~360 ms front+first (JCC W=1) that is
47–101 ms, **2.6–5.5%**. **Killed at the ceiling: below 10% under default codegen, and the
realisable part is below it under JCC too.** (Huffman-time admission, which would rescue the
fold's recorded guard failure, does not change this Wikidata ceiling.)

### O2 — strip chains supplied free (the #3629 structure without its pass)

`#3629`'s own instrumented staging (`stage_diag.py`, branch
`research/open-strip-chain-precollapse` @ 01b389f0) applies unchanged to v0.5.33 (src is
identical to its pin 457d32c0). Built JCC-32B, W=1, 3 reps × 2 processes per arm, raw
`raw/o2-m1-diag-jcc-w1.txt` (wall-clock stage timers, single worker):

| stage ms | Q (6 reps, median) | M1 (5 reps excl. one slow outlier) | M1 − Q |
|---|---:|---:|---:|
| discovery + chain write | 0 | 65.5 | +65.5 |
| node build | 65.4 | 70.0 | +4.6 |
| elimination | 187.5 | 148.0 | −39.5 |
| seal | 77.0 | 67.3 | −9.7 |
| wiring | 89.0 | 71.5 | −17.5 |
| chase | 140.0 | 133.0 | −7 |
| nodes / steps | 7.21M / 10.68M | 4.54M / 8.49M | −37% / −20% |

With discovery charged at zero the downstream saving is **~62–69 ms of ~1840 = 3.4–3.7%**
(JCC); paid, M1 is break-even (+65.5 discovery vs −69). Mechanisms 2, 3, 4, 9, 11 all feed
this same downstream (node build, elimination, seal, wiring); their best case is bounded by
this oracle plus #3627's E0 R1 saving (−26..−33 ms on its scale) and #3449/P0 (−29 ms):
together **≤ ~6%** even if every pre-reduction were free and additive. **Killed at the
ceiling.** A zero-pass discovery is not free either: when strip y is emitted its image
`to_y` is still bucket-relative (C[] is unknown until the pass ends), and a match needs an
image-keyed lookup (two hash probes per strip); the two-pointer match inside #3629's 65 ms
is only part of it (the rest is the chain node build), so in-pass matching would buy back
perhaps 20–40 ms, i.e. ~1–2% net.

### O3 — per-row literal work (ideas 6 and 13): stage bounds

The whole wiring stage is 89 ms (4.7%) and the whole capture stage 163 ms (8.7%), each
measured by timers in situ (arm `T`, and agreeing with O2's Q column). Bulk-wiring the 72%
E0→E0 links (idea 6) is bounded by 0.72 × 4.7% ≈ 3.4%; bypassing the tour for literal
chains (idea 13) is bounded by the capture stage, < 9%, and no front fact supplies text
order, which is what the tour computes. **Both killed by their own stage bound** without a
further oracle.

### Round 1 conclusion

Every construct-from-entropy mechanism is bounded below 10%: the largest, the fold of the
first pass into the front, has an in-situ ceiling of 2–6% default / 8–10% JCC and a
realisable part of ~3–5%; supplied induction structure (chains, E0, paired gaps) is ≤ ~6%
even free and additive. The construction facts are cheap to *use* but not where the cost
sits: per-retained-row work across huff → front → first pass → wiring → tour → spelling
dominates (82% of the tour's codes are one-byte literals), and no front fact removes a
retained row.

## Round 2 (from round 1's surprises)

Surprises carried forward: (a) the front's in-situ cost equals the first pass's (both ~8–9%
JCC), so the read side huff → front → first pass is ~31% of core-ms; (b) "no front fact
removes a retained row". Round 2 asks what each construction unit costs, which facts are
computed twice, and whether the lens's top mechanism (the fold) pays at all on the current
composition.

### Unit price list (arm `T2`, JCC, W=1, x4; counters + thread-CPU timers)

| unit | count (x4) | stage | core-ms | price |
|---|---:|---|---:|---:|
| Huffman symbols | 99.9M | huff | ~225 | 2.3 ns/symbol |
| Huffman symbols | 99.9M | front (MTF + RLE2) | ~170 | 1.7 ns/symbol |
| run records | 65.3M | first pass | ~168 | 2.6 ns/record |
| retained rows | 106.3M | wiring / capture | ~85 / ~155 | 0.8 / 1.5 ns/row |
| thick strips | 3.02M | induction | ~315 | **~105 ns/strip** (7.2M nodes, 10.7M steps: ~30 ns/step) |
| output bytes | 838.8M | emit | ~640 | 0.76 ns/B |

A thick strip costs ~40 records' worth of first pass. Facts that reduce strips (chains:
−36% strips, −20% steps) have leverage per unit, but there are only 3M of them: the 22%
induction+wiring share is the whole of that leverage (round 1, O2).

### Facts computed twice (arm `T2`): 0.7%

`try_program` re-derives two facts the front already has: `records_injective` (a full pass
over the records; the front computes `Runs::injective` from `seq_to_unseq` and the try path
ignores it) costs **7.3 ms**, and admission (`cap` + `lazy_counts_admit`/`within_cap`) **5.3
ms**. Together 0.7% of core-ms. **Killed at the ceiling** (a one-line production cleanup, not
a lever).

### Paid prototype: the fold on the direct route (arms `F`, `FT`, `F2`)

The `mtf-fold` research code (front folded into the first pass; records never written) is
wired onto the direct contiguous route, feeding the unchanged `finish_with` (fold layout
1008/1024) and the deferred-tour `capture`; any refusal falls back to the shipped path from
the untouched symbols. `F` adds the changed mechanism against the recorded fold STOP:
admission decided from the Huffman symbols before anything folds (records = literal symbols
+ 127-cap splits of the decoded zero-run widths; n = sum of widths, no MTF). All arms
byte-exact with error parity (`dig verify`, both builds); `FT` confirms **932/932 programs
folded**.

Diagnostic split, JCC W=1 (`FT` vs `T2`, one process each, same session):

| part | shipped (`T2`) | fold (`FT`) |
|---|---:|---:|
| symbol-level admission pass (new) | — | **404 ms** |
| front + first pass (+ injective + admission) | 163 + 162 + 7 + 5 = 337 ms | fold 357 ms |
| induction / wiring / edited length / chase | 303 / 83 / 19 / 130 | 307 / 84 / 19 / 131 |

**What killed it, with numbers.** (1) The admission facts "from the symbols" cost **4.0 ns
a symbol** as a separate pass (99.9M symbols, branchy RUNA/RUNB digit accumulation): more
than the whole MTF front (1.7 ns/symbol). The same trap as #3627/#3629: a fact is free only
if an existing loop produces it. (2) With admission moved back after the fold (`F2`), the
fold itself is **no cheaper than the separate shipped passes (357 vs ~337 ms)**: the record
round trip (65M u16 records, ~140 KB a block, L2-resident) was never the cost, and the
fold's batched `QueuesOf<1008,1024>` sink is slower than the shipped AVX2 `slot8` first pass
(32-byte iota store per thin run, batch-hoisted mark/epoch checks), which landed after the
fold was measured. The historic −13..−28% of A5+A6a does not survive the newer first pass.

Diagnostic raw: `raw/ft-vs-t2-jcc-w1.txt` (slot order: huff, front|fold-path total, first,
induction, wiring, capture, edited length, chase, emit, prefix, injective|admission pass,
admission|fold front+first, symbols|folded-count, records, retained, strips).

Paid, uninstrumented, paired (`raw/f2-w4.jsonl`, `raw/f2-w1.jsonl`, n=7, F2 vs Q):

| build | W | Q core-ms med | F2 core-ms med | F2/Q core paired med [min,max] | wins | F2/Q API |
|---|---:|---:|---:|---|---:|---:|
| default | 4 | 1870.6 | 1874.3 | 0.992 [0.843, 1.080] | 4/7 | 0.985 |
| JCC-32B | 4 | 1920.3 | 1900.3 | 1.024 [0.903, 1.040] | 2/7 | 1.032 |
| default | 1 | 1761.4 | 1762.7 | 1.000 [0.909, 1.054] | 4/7 | 0.999 |
| JCC-32B | 1 | 1771.8 | 1773.3 | 1.015 [0.970, 1.033] | 2/7 | 1.002 |

**Verdict: NO GAIN.** The fold is neutral on the complete decoder in both builds (the timer
split agrees: +20 ms, +1%, within noise). `F` (fold + symbol-level admission) is ~+400 ms
worse and was not run paired. One changed mechanism was tried within the round (admission
moved back after the fold, `F2`); the remaining cost that kills the fold is not removable by
any front fact, because nothing is left to remove: the shipped two-pass form already costs
what the fused form costs.
