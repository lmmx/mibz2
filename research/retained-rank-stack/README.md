# Direct retained-rank construction on the merged worker stack (Candidate B)

Feature: `par-fused,worker-kernel-stack,retained-ranks` (opt-in; default build unchanged).
Control: `par-fused,worker-kernel-stack` (NO `split-flatq`).

**Status:** Implemented, verified locally, and pre-registered for i9 breadth + counter
confirmation. **Not yet queued:** pushing a `ready/` tag or editing `bench/workstation-queue.txt`
awaits independent C6/B5 review.

## Why Candidate B (and not Candidate A)

From `research/cost-map/results/step3-candidates.json` (anchored to `#3786` KEEP, `#3800` STOP,
and `#3799` overlap `alpha = 0.1641`; note `bench-retained-rank-breadth-i9` attempt
`20261220T130454Z-ade042e7d380` ended `exit 3` after overrunning `batch_seconds = 900` with
metadata only and zero timing data):

| Candidate | Default Wikidata x4 10T | jcc32 Wikidata x4 10T | Non-Open waste | Guardrail blocks touched |
| --- | ---: | ---: | ---: | ---: |
| Baseline (`#3800` `worker-kernel-stack`) | 102.424 ms | 102.782 ms | 0 | 0 |
| **Candidate B (`retained-ranks` on `OutQ16` + `Pass`)** | **98.552 ms (0.9622x, 8.511 GB/s)**<br>conservative: 99.187 ms (0.9684x) | **98.646 ms (0.9598x, 8.503 GB/s)**<br>conservative: 99.325 ms (0.9664x) | **0 / 198** | **0 / 21** |
| Candidate A (routed `split-flatq` + `retained-ranks`, overlap-adjusted) | 98.133 ms (0.9581x)<br>vs B: -0.419 ms (-0.42%) | 97.442 ms (0.9480x)<br>vs B: -1.204 ms (-1.22%) | 0 on WD (fragile gate) | `text#7` (and `runs#0` under `hmin_4096`) |

Candidate A is **not** killed on guardrail risk (per standing rule 4). It is deferred because its
incremental Wikidata gain over Candidate B on default (`-0.42%`) sits inside `#3800`'s
`[-3.4%, +1.0%]` noise CI and depends on `split-flatq`, whose claimed L2-residency mechanism was
absent in `#3800` (`l2_rqsts.miss = 0.9996x` D / `0.9953x` J).

## Mechanism and counter predictions

`src/open/endpoint/out_scratch_flat/retained.rs` (`#![forbid(unsafe_code)]`) builds the `Narrow`
elimination arena directly in retained coordinates from `self.edges[0..3*ns]` after `OpenCells::cap`
has already admitted the block. This eliminates `finish_with`'s `first[a] + sw[1] += first[a] +
image_order` scatter pass and `induced_out_scratch_flat`'s 3-pass classic node construction with
random `image_order` gather.

Registered `perf stat` counter predictions for `wikidata_x4_10t` (both `default` and `jcc32`):

* `instructions`: `0.965x..0.988x` (**required** `<= 0.992x`)
* `L1-dcache-load-misses`: `0.950x..0.992x` (**required** `<= 0.995x`, OR `l2_rqsts.miss <= 0.997x`)
* `l2_rqsts.miss`: `0.955x..0.995x`
* `l2_rqsts.references`: `0.955x..0.995x`
* `cycles`: `0.955x..0.985x`
* `branch-misses`: `0.950x..1.010x`
* `LLC-load-misses`: `0.920x..1.080x`

`i9/score.py` enforces `PERFORMANCE-POLICY.md` §§1–2c across Wikidata x4 10T, Wikidata x1 1T, and
all 5 breadth guardrails (`text`, `runs`, `pattern`, `records`, `random` at 10T and 1T), plus the
mechanism confirmation rule: a timing pass without the required counter drops returns
`UNEXPLAINED`, not `PROMOTE`.

## Runtime budget (vs `batch_seconds = 900 s`)

Single-shot `just submit bench-retained-rank-stack-i9` (no multi-batch cooperative wrapper):

* 4 scratch `--locked` release builds (shared per-build target dir): ~1.5–2 min (~90–120 s)
* Pre-timing SHA-256 exactness (6 corpora + `onebyte`, 1T & 10T) and malformed parity (6 files): ~35 s
* 12-round paired AB/BA timing across 12 cells × 2 builds (warm + timed + untimed SHA-256 verify per invocation): ~6–7 min (~360–430 s)
* `perf stat` counter collection (`wikidata_x4` 10T × 2 unmultiplexed groups × (1 warm + 10 decodes) × 2 builds × 2 arms): ~10–12 s
* **Total:** **~8–10 min (~500–600 s)** — comfortably below the 900 s (`expect=15m`) cap that
  `bench-retained-rank-breadth-i9` overran (`1720.24 s > 900 s`, exit 3, zero timings).

## Reproduction

```sh
python3 research/retained-rank-stack/i9/validate.py
python3 research/retained-rank-stack/checks/mutate.py
bash research/retained-rank-stack/i9/run.sh   # i9 workstation, scratch --locked build
```
