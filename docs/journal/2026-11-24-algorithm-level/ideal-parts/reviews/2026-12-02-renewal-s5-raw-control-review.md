# Independent raw-control review: renewed five-factor ideal-parts screen (2 December 2026)

*Review required by §5 of [`renewal-s5-registration.md`](../renewal-s5-registration.md) before `frontier/model/receipt.json` may move from `historical` to `validated`. Reviewer: an agent that neither built the harness (antigravity), queued the run (antigravity) nor admitted the readback (codex). Characterisation only: no production or adoption verdict changes.*

## What was reviewed

- **Bundle:** `origin/evidence` `1a52aaaad9bbce42ba855d1ed74e589ff4f431d3`, `ideal-screen/run-20261202T112413Z.tar.gz`, SHA-256 `1324112293d9a7ba2bdec3d8b53c739d63d60328f012c6496cc07b548f3412ef` (matches its sidecar).
- **Pin:** `3d91c2f561554327ed6d91ea8c7c99699dc6f228`, `dirty=false`, performance fingerprint `a3608a9babf26a8bebe07d3f11048afc05b7ae1665c9303965333878dfdeac4e`. That is identical to the fingerprint of `origin/master` `232303e8` at review time, so the receipt reads `current`.
- **Host:** physical i9-10900K, 10 cores / 20 CPUs all allowed, cgroup quota unlimited, `powersave` governor with turbo enabled, `perf` with `perf_event_paranoid=0`.

## How

1. Re-ran `research/ideal-screen/score.py --dir <bundle> --require-i9` at `232303e8`. The report is byte-identical to the archived `score.txt`: VALID, `receipt_eligible=true`, oracle/paired/cache controls `pass`.
2. Wrote and ran a separate audit ([`2026-12-02-renewal-s5-audit.py`](2026-12-02-renewal-s5-audit.py)) over `raw_runs.jsonl`, which does not import `score.py` or `model_pressure.py` and re-derives every frozen §4 rule and every contrast from the raw rows. **0 failures.** It checks:
   - **Completeness and pairing:** all 204 runs, all 17 arms in each of 12 rounds, no duplicates. Each round's execution order reproduces `random.Random(20261201*1000 + r).shuffle(arms)`, so the randomisation ran as frozen.
   - **Output identity:** every run `success`, 838,800,784 B, SHA-256 `02949df2…77bf`.
   - **Plan invariance:** `(8 workers, 32 slots, lazy, no service, not pipelined)` on every row, `real-default` included.
   - **Removed work:** S/M/R `(real, replay)` exact on every arm, and D `copied`/`discarded` exact. For C: `c_record = 932 admitted, 0 refused, 932 four-lane, 0 fallback`, identical on all rows. Every C-ideal arm has zero construction, zero real walk, `replayed = 932` and exact lane-route parity. Every real-C arm has zero replay.
   - **Lock-free replay:** S/C/M active stores ran on the frozen `OnceLock` path (0 locks).
   - **Store sizes:** identical on every screen row (S 47.77, C 115.03, M 31.96, R 199.99 MiB).
   - **perf:** timed-pass scope with 100% enabled on all four events.
   - **Normalized rows:** match the raw walls and hashes one for one.
3. Contrasts recomputed with a paired Student t (df = 11) agree with `score.py` to every printed digit.

## Raw control diagnostics

| control | value | reading |
|---|---|---|
| clock: per-arm median cycles/ref-cycles | 1.32576–1.32586 (spread 0.008%) | no clock-mode split between arms (limit 5%) |
| `none / real-default` paired geomean | 1.0226 [1.0091, 1.0362] | Within the frozen ±5%, but the interval excludes 1. Holding the four oracle stores (395 MiB) makes the all-real screen arm about 2.3% slower than the shipped binary. Ratios within the screen are internally paired. Absolute screen milliseconds overstate the shipped decoder by about 2%. |
| C edge-copy handover | 4.70 ms/worker (405 MiB per pass), 6.9% of real construction CPU; per arm C 6.9%, SC 8.7%, CM 6.1%, CR 8.0%, CD 6.8% | Above the 5% reporting line, so flagged. The handover is a cost the C oracle pays and the real decoder does not, so **C's measured room is understated, not inflated.** |
| C cold-store walk shift | Δwalk(C−none) +1.73 ms/w; Δwalk(SC−S) +5.66 ms/w | The replayed `&Built` is cold, and more so once the scanner is free and workers run faster. This cost is also in the C arms, so it understates C, and S×C most of all. |
| R store traffic | LLC load misses 2.7 M → 10.0 M with R ideal | R's 200 MiB copy-handover store costs more than RLE1 + CRC saves. |
| `user_s`, `maxrss` | whole-process (Record and Check included) | Not timed-pass. Not used for any conclusion. |

None of these needs `review-required`. The registration's review-required triggers are perturbation outside ±5%, clock spread above 5%, multiplexing, whole-process perf scope and varying stores, and none of them fired. The handover and cold-store warnings move C in the conservative direction. **Attestation:** `oracle_checks`, `paired_controls` and `cache_controls` are `pass`, as published in the receipt.

## What the renewed cell says (Wikidata ×4, shipped 8-worker plan, i9)

Medians: shipped `real-default` 166.0 ms, 5.05 GB/s. Screen all-real 170.1 ms.

- **Direct room (log saving, 95% CI):** C +0.095 [0.081, 0.109], M +0.070 [0.053, 0.088], S +0.047 [0.034, 0.060], D +0.016 [0.005, 0.027]. **R −0.022 [−0.042, −0.002]**: its room is *unresolved* (masked by oracle handover), not shown absent, as in the 25 November matrix.
- **Complementary pairs:**
  - **S×C** joint +0.452 (wall 0.637×, 108.7 ms, 7.7 GB/s oracle), 4q −0.310 [−0.329, −0.290], C|S +0.405, S|C +0.357.
  - **S×M** joint +0.175, 4q −0.058 [−0.081, −0.034].
- **Substitutes, not complements:** C×M 4q +0.047 [+0.030, +0.064]. Both are worker-side, so freeing one makes the other worth less.
- **The scanner/worker tie still governs the 8-worker plan.** Freeing S alone or C alone buys 5–10%. Freeing both buys 36%. This is the 25 November S×C pattern (195 → 125 ms) re-established on the current four-lane default. The values are measured, not carried forward.

## Limits

- **One cell:** Wikidata ×4 at the shipped 8-worker plan. There is no text cell (where about 11 in 12 blocks route to `Segmented`, outside C's hook), no 1-worker cell and no other placement.
- **Factors:** E (emission) has no oracle on the four-lane walk. There are no triple arms, so S×C×M is unobserved.
- **Not forecasts:** oracle rooms are diagnostics, not production gains or upper bounds. In particular, 7.7 GB/s with both S and C ideal is not a ceiling or a forecast of any paid composition.
