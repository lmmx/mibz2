# Repaired packed-word physical transfer readback

The one registered physical i9 attempt returned **TRANSFERS**. All 20 cells are
valid, all 720 process-level full-output parity checks match the frozen references,
and recomputing the unchanged scorer from the archived raw rows reproduces every
cell and the verdict exactly (cell order normalized by corpus/thread).

This is a warm-input, elapsed decode diagnostic of repaired
`P1_full_k8_s32_w8` against its matched `C2_co12_s16_s8`. It establishes physical
transfer for this pair, not production acceptance or a gain over the shipped decoder.
The [registration](registration.md), decoder, adapter and input manifest are unchanged.

## Immutable evidence and verification

- Recipe pin: `2a1451f9eab67e0df289fdc63340fd1726164ca7` (#2424).
- Repaired decoder/generator source: `c70915b1bb9dd27d294d0d3f9f11f757908f8f00`.
- [Receipt directory](https://github.com/lmmx/mibz2/tree/1221ea9254/receipts/bench-packed-word-transfer/20261203T094405Z-2a1451f9eab6).
- [Evidence bundle](https://github.com/lmmx/mibz2/blob/3a2243ce6e48871b40024bd58ca86ccb9abb654b/packed-word-physical-screen-runs/run-20261203T094410Z.tar.gz), 66,801,569 bytes.
- SHA-256: `49e64f4d66f001063ca194aea82802e41ae04e5cfd585963d46446ad3628d187`.
  The extracted bundle hash matches the receipt and archived `.sha256` sidecar.
- Driver binary SHA-256: `762db5bc7501256f6032e560eae5ee19efb8d4d7594c8a2ce1d167da5369087a`.
- Rust 1.99.1 (`58cf8f9c3`, 2026-10-13), LLVM 23.1.1, non-smoke,
  12 rounds, seed 2396. `commit.txt` and `meta.head` match the ready pin;
  `meta.source` matches the registered repaired source. The receipt's generic
  `head` field is empty; these two archived fields supply the explicit identity.
- Intel Core i9-10900K, 10 cores/20 logical CPUs, full 0–19 affinity,
  unlimited cgroup quota, no throttling, turbo enabled, intel_pstate powersave
  with balance_performance EPP. These are the recorded facts, not a pinned-core run.
- Start 2026-12-03 09:44:05 UTC, end 09:59:06 UTC, exit 0. The 901-second
  receipt interval includes preparation and archiving and stays below the 20-minute cap.

The frozen driver's source-equality and environment checks completed. Readback
also checks the whole `meta.corpora` mapping against `inputs.json`, each row's
length/hash against that mapping, and the exact registered 20 × 12 × 3 key matrix.
There are no missing or duplicate rows. All arm IQR/median checks pass (maximum
10.63%, limit 20%); all A/A controls pass the registered interval/drift rule.
No unchanged repeat was requested or performed.

## Complete results

The [full precision table](physical-results.tsv) retains every primary and guard,
absolute median milliseconds, candidate/base geometric mean paired ratio and its
95% interval, A/A ratio/interval, maximum arm spread, median RSS in KiB and paired
RSS ratio. Percent gain below is `100 × (1 - paired ratio)`; it is not the ratio of
the displayed medians. RSS includes compressed input and parity/timed decodes.

| Corpus | Threads | Base ms | Candidate ms | Gain % | Ratio 95% CI | Class | RSS change % |
|---|---:|---:|---:|---:|---|---|---:|
| wikidata | 1 | 1349.6475 | 1242.4284 | 7.779 | 0.9109–0.9337 | WIN | +0.0001 |
| wikidata | 4 | 628.3129 | 597.3750 | 4.794 | 0.9465–0.9577 | WIN | -0.0026 |
| wikidata | 8 | 471.2311 | 461.8543 | 2.560 | 0.9694–0.9794 | WIN | -0.0003 |
| wikidata | 12 | 447.6620 | 438.8891 | 2.054 | 0.9713–0.9877 | WIN | +0.0067 |
| text | 1 | 63.6677 | 63.7910 | 0.808 | 0.9812–1.0027 | NEUTRAL | -0.0329 |
| text | 4 | 31.0724 | 31.1771 | -0.042 | 0.9860–1.0150 | NEUTRAL | -1.2574 |
| text | 8 | 29.8351 | 29.7625 | -1.011 | 0.9781–1.0432 | NEUTRAL | -0.6629 |
| text | 12 | 32.1532 | 31.8481 | 0.926 | 0.9651–1.0170 | NEUTRAL | +0.0178 |
| records | 1 | 95.0284 | 93.7784 | 1.332 | 0.9757–0.9978 | WIN | +0.0000 |
| records | 8 | 35.3408 | 34.4019 | 2.231 | 0.9639–0.9917 | WIN | -2.6791 |
| random | 1 | 80.5456 | 80.5040 | -0.089 | 0.9955–1.0063 | NEUTRAL | +0.0023 |
| random | 8 | 33.2910 | 33.0433 | 0.635 | 0.9744–1.0133 | NEUTRAL | +0.1395 |
| runs | 1 | 5.1652 | 5.1589 | -0.579 | 0.9876–1.0244 | NEUTRAL | +0.0000 |
| runs | 8 | 5.3342 | 5.3488 | 0.001 | 0.9930–1.0070 | NEUTRAL | +0.0419 |
| pattern | 1 | 7.4963 | 7.5029 | 0.076 | 0.9857–1.0130 | NEUTRAL | -0.1038 |
| pattern | 8 | 9.2922 | 9.2042 | 0.982 | 0.9789–1.0016 | NEUTRAL | +0.0232 |
| onebyte | 1 | 8.5452 | 8.4726 | 0.881 | 0.9872–0.9952 | WIN | -0.0070 |
| onebyte | 8 | 8.5773 | 8.5972 | -0.193 | 0.9945–1.0094 | NEUTRAL | -0.0271 |
| rle_dense_open | 1 | 10.9076 | 10.0579 | 5.807 | 0.8954–0.9909 | WIN | -0.0108 |
| rle_dense_open | 8 | 4.8895 | 4.6453 | 8.787 | 0.8547–0.9734 | WIN | -0.1041 |

Wikidata wins at all four thread counts: 7.779%, 4.794%, 2.560% and 2.054%
paired elapsed gains. Text is neutral at every thread count, including the 8T
point estimate of 1.011% harm whose interval crosses one. There is no primary HARM.
The largest guard slowdown point estimate is 0.579% on runs/1T, also neutral;
no guard is HARM. The largest paired RSS growth is 0.140% on random/8T, and
Wikidata's approximately 1,648–1,652 MiB median footprint is essentially unchanged.
There is no material memory regression hidden behind the wall verdict.

## Disposition and next action

The physical-transfer prerequisite is satisfied for this repaired pair. A bounded
production-port assessment is now justified under ordinary admission, with the
shipped decoder as comparator and all normal correctness, malformed-input, B5
if unsafe changes are proposed, C6 and PERFORMANCE-POLICY gates. This result alone
neither authorizes adoption nor substitutes for those gates. No production source
change, new experimental arm or further workstation attempt is part of this readback.

The run obligation is complete. Its published exact queue row may be retired under
ordinary queue ownership after this readback integrates; no queue or ready tag is
changed by this narrowed readback contribution. The archived attempt remains the
permanent duplicate-prevention and numerical evidence record.

The bounded `read-physical-evidence` continuation watcher timed out because its
bundle index did not recognize this recipe/pin; a fresh CLI resume likewise says
no matching bundle. This is an indexing observation, not absent evidence: the
immutable receipt, verified archive and two exact head fields above establish
arrival. The waiter exited and released its waiter reservation. Its unresolved
continuation metadata remains visible for ordinary bookkeeping repair; this
contribution does not alter infrastructure or rewrite archived evidence.
