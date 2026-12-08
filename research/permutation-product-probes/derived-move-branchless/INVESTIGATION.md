# derived-move-branchless — append-only investigation record

Registration frozen at `6d1905af64aac8884dd7371ca11693978d4c9a65` (`registration.md`).

## 1. Implementation (pre-timing)

- Crate copied from `derived-column-routing` at `be83dcec`; controls (`packed_edges`,
  `derived_select_rle_u8`, `ctrl_open_fwd_4lane`) unchanged. New arms in `src/move_arms.rs`.
  The wavelet-matrix and reverse-LF arms remain compiled and synthetic-checked but are not in
  the timed set (they are not controls for this question).
- **Deviation, recorded before any timing:** the first balancer split once per band per pass
  with a 64-pass cap. On the held-out blocks pure `d = 1` balancing (which the balancing theorem
  guarantees terminates) hit that cap: cascades propagate one hop per pass. Replaced by a
  worklist balancer (band images partition `[0, k)`, so a new start re-queues at most one band).
  The `p64` non-constructibility bound becomes `> 4·B_0` splits instead of 64 passes. Neither
  arm hit it.
- Smoke run (1 repeat, not evidence): exactness 210/210 synthetic, 812/812 held-out decodes, and
  the exhaustive per-row move check on every block passed.

## 2. Stage 1 results (frozen rules applied; raw files in `data/`)

Runs: baseline run 1 **VOID** in its cold cell (`packed_edges` cold spread `1.2833`), retained as
`data/baseline_run1_void_*`; the single registered retry (`data/baseline_*`) and the native run
(`data/native_*`) are VALID in all four cells. Exactness: 210/210 synthetic, 812/812 held-out
decodes, exhaustive per-row move check on every block. Hardware: 4-vCPU Xeon @ 2.30 GHz cloud
container (`data/env.txt`); on it the incumbent's warm gap is `1.42–1.50×`, larger than the
`1.17–1.21×` of the 2-vCPU receipt, so only same-run ratios are used.

Structure: `B_0 = r_D = 741,399`; `d = 1` balanced `B = 984,452` (`1.328 r_D`); `p64`
`B = 991,409` (`1.337 r_D`); unbalanced `ff_max = 838`. Visit-weighted fast-forward on the
actual `d = 1` walk: `0/1/2` = `64.46% / 31.44% / 4.10%`.

| arm | routing B (×packed) | base warm ×p / ×u8 | base cold ×p / ×u8 | nat warm ×p / ×u8 | nat cold ×p / ×u8 |
|---|---:|---:|---:|---:|---:|
| packed_edges | 11,328,176 (1.000) | 1.000 / 0.667 | 1.000 / 0.831 | 1.000 / 0.703 | 1.000 / 0.932 |
| derived_select_rle_u8 | 5,847,585 (0.516) | 1.500 / 1.000 | 1.204 / 1.000 | 1.422 / 1.000 | 1.073 / 1.000 |
| move_d1_soa10 | 9,850,552 (0.870) | 1.273 / 0.848 | 1.148 / 0.953 | 1.197 / 0.842 | 1.100 / 1.025 |
| move_d1_br | 9,850,552 (0.870) | 2.256 / 1.504 | 1.594 / 1.324 | 1.915 / 1.347 | 1.348 / 1.255 |
| **move_d1_p64** | **7,937,304 (0.701)** | **1.365 / 0.910** | **1.150 / 0.955** | **1.215 / 0.854** | **0.998 / 0.930** |
| move_unbal_loop | 7,420,486 (0.655) | 6.656 / 4.438 | 3.442 / 2.859 | 5.888 / 4.142 | 2.933 / 2.733 |
| ctrl_open_fwd_4lane | 54,114,912 (4.777) | 4.000 / 2.667 | 3.753 / 3.118 | 3.732 / 2.625 | 3.396 / 3.163 |

Verdicts: byte gate PASS `p64`, `unbal`; FAIL `soa10`, `br`. **G1 FAIL** (`p64` warm
`1.365×`/`1.215×` packed). **G2 PASS for `move_d1_p64`** (warm `0.910`/`0.854` of the incumbent,
cold `0.955`/`0.930`). F1 not triggered. Mechanism: at identical bytes the branchy fast-forward
is `1.77×`/`1.60×` the branchless one (35.5% of steps fast-forward); `p64` unpacking costs
`0–7%` warm against `soa10`.

## 3. Stage 2 addendum — frozen before its data

Question: is the remaining warm gap of `move_d1_p64` to packed edges the compare chain after the
load? Variant `move_d1_p64src`: identical bands and bytes, but the bounds are stored in **source**
coordinates (`c1 = s + (b1 - t)`, or `s + len` when the image holds no interior start, and
`c2 = c1 + len1`), so `[r >= c1] + [r >= c2]` reads the old row in parallel with `r' = r + delta`.
Exactness gate as Stage 1. One baseline and one native run, same protocol and validity rule,
one retry each if VOID. Rule: `p64src` warm paired ratio to `p64` `<= 0.95` in both valid warm
cells → the compare chain is a material part of the residual; `>= 0.98` in both → it is not;
otherwise inconclusive. Stage 1 verdicts above are frozen and not revisited by this run.

## 4. Stage 2 results (code `8ba4fb7b`)

Exactness 225/225 synthetic, 928/928 held-out decodes, exhaustive per-row check for both bound
encodings. Warm cells VALID (`packed_edges` spread `1.161` baseline, `1.143` native); both cold
cells VOID (`1.475`, `1.678`) and unused (the Stage 2 rule is warm-only).

Paired `p64src / p64` warm, median of 7: **`0.9467` baseline, `0.9513` native** (per-repeat
`0.889–1.003`, `0.896–1.012`). Frozen rule: neither both `≤ 0.95` nor both `≥ 0.98` →
**INCONCLUSIVE**. Directionally the source-coordinate bounds shave about 5% warm; descriptively
`p64src` is `1.21×`/`1.14×` packed edges and `0.82×`/`0.81×` the incumbent warm in this run.
No retry (cells valid; an unchanged rerun to cross a threshold is not justified).
