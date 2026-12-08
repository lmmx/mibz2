# Independent raw-control review: the s6 ideal-parts screen on the 0.5.24 default (8 December 2026)

*Review required by §5 of [`renewal-s5-registration.md`](../renewal-s5-registration.md), re-pinned unchanged by [`renewal-s6-registration.md`](../renewal-s6-registration.md), before `frontier/model/receipt.json` may move to the s6 bundle. Reviewer's involvement: did not write the harness, the s6 re-pin, the recipe or the queue entry, and did not run the bundle. The same session admitted the readback (#2826, a card-only `blocked` -> `open` change) and publishes the receipt. The audit script is the 2 December reviewer's, run unmodified; it does not import `score.py` or `model_pressure.py`. Characterisation only: no production or adoption verdict changes.*

## What was reviewed

- **Bundle:** `origin/evidence` `9a0a31dfef5f98310e8928e2c5625ac8bb4c6e57`, `ideal-screen/run-20261208T010309Z.tar.gz`, SHA-256 `c9cd45560c2f0faccb95b7779106d41042c5a481d6be3db843f7d3771988921a` (matches its sidecar).
- **Pin:** `ebaec66307e554ae36789f83ec220ef1a539b6d6`, `dirty=false` (shallow clone), performance fingerprint `98f3f37a4a4259f2d63b1f6b22782b3d7c7c12c0b83575e74d8410d247251424`. `provenance.json` names `renewal-s6-registration.md` with SHA-256 `92fa7eb4…719e`, identical to the file on master.
- **Host:** physical i9-10900K, `powersave` governor, turbo enabled, `perf_event_paranoid=0`.

## How

1. Re-ran `research/ideal-screen/score.py --dir <bundle> --require-i9` at master `5d4fa5c8` (`score.py` is byte-identical to the pin). The report matches the archived `score.txt` line for line: VALID, `receipt_eligible=true`, oracle/paired/cache controls `pass`.
2. Ran [`2026-12-02-renewal-s5-audit.py`](2026-12-02-renewal-s5-audit.py) over `raw_runs.jsonl`. **0 failures.** It checks:
   - **Completeness and pairing:** all 204 runs, 17 arms in each of 12 rounds, no duplicates; every round's order reproduces the frozen seeded shuffle (seed 20261201).
   - **Output identity:** every run `success`, 838,800,784 B, SHA-256 `02949df2…77bf` (the same digest as the 2 December cell).
   - **Plan invariance:** `(8 workers, 32 slots, lazy, no service, not pipelined)` on every row, `real-default` included.
   - **Removed work:** S/M/R `(real, replay)` and D `copied`/`discarded` exact. C: 932 admitted, 0 refused, 932 four-lane, 0 fallback on every row; C-ideal arms have zero construction and zero real walk with `replayed = 932` and lane-route parity.
   - **Lock-free replay** for S/C/M; **store sizes** identical on every screen row (S 47.77, C 115.03, M 31.96, R 199.99 MiB); **perf** timed-pass scope, 100% enabled.
   - **Normalized rows** match the raw walls and hashes one for one (192 rows).
3. Contrasts recomputed with a paired Student t (df = 11) agree with `score.py` to every printed digit.

## Raw control diagnostics

| control | value | reading |
|---|---|---|
| clock: per-arm median cycles/ref-cycles | 1.32576–1.32592 (spread 0.013%) | no clock-mode split (limit 5%) |
| `none / real-default` paired geomean | 1.0043 [0.9926, 1.0162] | Within ±5% and the interval now includes 1 (2 December: 1.0226, excluding 1). Holding the oracle stores no longer measurably slows the all-real screen arm. |
| C edge-copy handover | 4.75 ms/worker, 8.7% of real construction CPU; per arm C 8.7%, SC 10.9%, CM 7.8%, CR 10.1%, CD 8.8% | Above the 5% reporting line (2 December: 6.9%). A cost the oracle pays and the decoder does not, so **C's room is understated**. The share rose because real construction got cheaper while the copy did not. |
| C cold-store walk shift | Δwalk(C−none) +1.25 ms/w; Δwalk(SC−S) +6.57 ms/w | Cold replayed `&Built`; also understates C, S×C most. |
| R store traffic | LLC load misses 2.62 M → 10.2 M with R ideal | R's 200 MiB copy-handover store still costs more than it removes. |
| `user_s`, `maxrss` | whole-process | Not timed-pass; not used. |

No review-required trigger fired. **Attestation:** `oracle_checks`, `paired_controls` and `cache_controls` are `pass`.

## What the renewed cell says (Wikidata ×4, shipped 8-worker plan, i9, 0.5.24 default)

Medians: shipped `real-default` 158.8 ms (5.28 GB/s; 2 December 166.0 ms); screen all-real 160.6 ms; S+C ideal 109.5 ms.

| contrast | 8 Dec (s6) | 2 Dec (s5) |
|---|---|---|
| direct S | +0.072 [0.059, 0.086] | +0.047 |
| direct C | +0.037 [0.018, 0.056] | +0.095 |
| direct M | +0.036 [0.030, 0.042] | +0.070 |
| direct D | +0.014 [0.007, 0.022] | +0.016 |
| direct R | −0.027 [−0.042, −0.012] | −0.022 |
| S×C 4q | −0.266 [−0.287, −0.246] | −0.310 |
| S×C joint | +0.376 (wall 0.687×) | +0.452 |
| S×M 4q | −0.079 [−0.106, −0.052] | −0.058 |
| C×M 4q | +0.021 [−0.007, +0.050] | +0.047 |

- **The scanner/worker tie still governs, and the scanner is now the larger single.** With A6a V2's cheaper output stage the worker side shrank: C and M's direct room roughly halved, S's grew by half. Freeing S alone buys 7%, C alone 4%, both 31%.
- **Complementary:** S×C (C|S +0.304, S|C +0.339) and S×M (M|S +0.115, S|M +0.151), both with negative 4q intervals excluding zero.
- **C×M is no longer resolved as substitutes** (its interval now includes zero). Other pairs (S×D, S×R, C×D, C×R, M×D, M×R, R×D) show no resolved interaction.
- **R remains unresolved** (handover-masked), not shown absent.

## Limits

- One cell: Wikidata ×4, shipped 8-worker plan. No text cell, no 1-worker cell, no other placement. No E oracle on the four-lane walk; no triples, so S×C×M is unobserved.
- Oracle rooms are diagnostics, not production gains, upper bounds or forecasts; 7.66 GB/s with S and C ideal is not a ceiling.
- Master moved after the pin (#2802, #2824: `src/pooled.rs` and one `[[example]]` entry, all under the research feature `pooled-division`). See the carry review [`frontier/model/2026-12-08-carry-2802-2824-review.md`](../../../../../frontier/model/2026-12-08-carry-2802-2824-review.md).
