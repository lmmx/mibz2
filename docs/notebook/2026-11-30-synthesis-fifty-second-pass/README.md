# Synthesis, fifty-second pass: twin unexecuted-route layout STOPs, text-gated worker trims, single-branch queue blindness, and the permutation O(r) wall

Pass 52 covers the deltas merged between pass 50 (`62c04e5f`) and master `3d7c3a31` on 30 November 2026 (17 deltas, including pass 51's band-table bound), plus cold verification of three archived `origin/evidence` bundles (`d82e1a34`, `811ca233`, `17e59841`) and three permutation-atlas primary logs. Reproducible check: `verify.py` in this directory.

## 1. Twin same-day i9 STOPs on unexecuted routes (`d82e1a34`, `811ca233`, `911375c3`)

Two independent physical i9 runs on 30 November failed guards at the exact same 95% lower bound (`1.0010`) on routes that execute zero instructions of the changed code:

- **v0.5.23 preflight (`d82e1a34`, `20261130T141350Z.tar.gz`, SHA-256 `1b074865…b029`, checked):** `text 10T` failed at `1.0390 [1.0010, 1.0785]` while all 15 `text` blocks fall back to `Segmented` (`2026-11-30-explore-lane-walk-text-route.md`). Cold verification of `2026-11-30-explore-preflight-arm-order.md` (`911375c3`) confirms its arm-order split (`cand-first` 6-round GM `1.0470`, median `1.0411`; `base-first` GM `1.0311`, median `1.0235`; pooled `1.0390`) and adds the per-round shape: `9/12` rounds exceed `1.0` (`5/6` cand-first, `4/6` base-first), the two worst rounds sit in opposite orders (`round 7` `1.1850` cand-first, `round 9` `1.1162` base-first), and leave-worst-out remains `1.0267`. Neither binary order nor a single outlier explains the shift; layout perturbation on unchanged executed code (`decode_runs_bmi2` offset `0 -> 16`) plus cell noise remains the best-supported cause.
- **`a6b-overlay-dict` (`811ca233`, `run-20261130T150015Z.tar.gz`, SHA-256 `b0de3230…836a`, checked):** `2026-11-30-a6b-route-scoped-census.md` establishes that default 1T `mibz2` routes through `BzReader::new` -> `Scratch<Cells>` -> `Segmented` and never enters `OpenCells` or the changed A6b endpoint, yet `wikidata 1T default` failed at `1.0090 [1.0010, 1.0170]`.

**What they mean together:** code-size and alignment shifts in `src/open/` routinely leak `~1–3%` into untouched `Segmented` and sequential paths on the i9 (and on Xeon CI, where `d025effb` forced-lazy 1T text was `1.024 [1.018, 1.031]`, whereas `c0e9725a` on EPYC CI in `d91503f8` read `1.000 [0.992, 1.008]`). When `c0e9725a`'s §3.5 preflight against `v0.5.22` runs, if `text` fails again on identical executed code, a narrow layout-neutral alignment check on the hot scanner and `Segmented` loops applies to both `0.5.23` and future `src/open/` rescues.

## 2. `recalibrate-0523-r2` (`17e59841`) ties two big Wikidata wins directly to `fallback-walk-footprint`

Cold verification of `recalibrate-0523-r2/run-20261130T170042Z.tar.gz` (`17e59841`, SHA-256 `1b6acc91…0194`, `commit.txt` `a1e58ca2`, `pin.txt` `c0e9725a`) confirms `2026-11-30-lane-walk-i9-r2-recalibration.md`: every reference worker count stays across both pinned (`4/6/8/10T`) and unpinned (`4/6/8/10/12/16/20T`) Holm families, clearing §5c so §3.5 preflight of `c0e9725a` against `v0.5.22` is the sole remaining pre-tag gate.

Two additional facts from the raw archive:

1. **The Segmented-fallback text cliff is now blocking both pinned Holm rejections.**
   - At 10 pinned threads, `mibz2-occ-8-32` beats `7-28` on Wikidata by **−7.5%** (`0.9254 [0.9182, 0.9327]`, `p = 1.06e-10`, memory `1.057x`) and fails *only* on `text` (`1.1139 [1.0830, 1.1457]`, memory `1.098x`; `random` `1.0036`).
   - At 4 pinned threads, `mibz2-occ-3-12` (lazy) beats `oce-3-12` (eager) on Wikidata by **−12.3%** (`0.8767 [0.8616, 0.8920]`, `p = 1.81e-09`) with **−48% peak memory** (`0.520x`), and fails *only* on `text` (`1.0281 [1.0152, 1.0410]`, memory `1.002x`; `random` `1.0137`).
   - Reading this alongside `2026-11-30-fallback-walk-footprint-snoop-verdict.md` (`text` 6W `54.55 ms` vs 8W `68.60 ms` estimated fill-rate drop `93.2 -> 72.4 GB/s`): a single global worker cap forces `OpenCells` (Wikidata) to leave −7.5% at 10T on the table because `Segmented` (text) hits its concurrency cliff above 6 workers. The per-route fallback-walk concurrency cap already scoped under `fallback-walk-footprint` would decouple the two stations and unlock both gains without regressing `text`.
2. **Recipe defect in `console.log`:** all four optional DRAM diagnostics (`u10`, `u20`, `u6`, `p4`) failed with `counters.py run: error: argument --events: invalid choice: 'imc'` (valid choices: `{default, l2, snoop, walk}`). The Holm verdicts explicitly stand; future recalibration recipes should not copy `--events imc`.

## 3. Single-branch own-clone peers (`SWARM.md`) silently defeat `#1669`'s `_ready_since_release` queue sensor

Two recent operational changes collide in `frontier/tools/frontier.py:1744-1770`:

- `SWARM.md` ("Shared-filesystem runtimes: own clones", `db766881`) mandates `git clone --branch master --single-branch` for every Antigravity own-clone peer after full-ref clone timeouts (`2026-11-30T110900Z-e4b91d`).
- `#1669` (`queue-sensor-tail-window`) added `_ready_since_release(shas)` to detect ready entries inserted ahead of the last-3 tail window (such as `bench-recalibrate-0523-r2` at line 14 of 68 in `bench/workstation-queue.txt`). It runs `git log --no-walk=unsorted --ignore-missing --format=%H %ct *shas`.

In any `--single-branch` master-only clone, recipe-branch commits absent from `master` (like `a1e58ca2`) do not exist in the local object store, so `--ignore-missing` silently omits them. That directly explains `2026-11-30-lane-walk-r2-queue-observation.md` and incident `2026-11-30T175145Z-aedfd9.md`, where `frontier.py workstation`'s whole-queue exact-pin ledger (which uses `ls-remote --tags` + `origin/evidence`, requiring no local recipe objects) showed `bench-recalibrate-0523-r2@a1e58ca2` outstanding while its replenishment section in the same command declared 0 runnable entries.

**Minimal fix (opened as `idea` claim `queue-sensor-single-branch`):** classify pre-watermark ready entries as post-release using `origin/master:bench/workstation-queue.txt` against `_last_release_tag():bench/workstation-queue.txt` (any queue entry added since the last release tag is present in every `--single-branch` master clone with zero recipe-branch fetches), keeping `_ready_since_release` as a union for updated tags on pre-existing lines.

## 4. Permutation atlas convergence: cold check of pass 51, the 31x–42x 4-lane deficit, and the move-structure FL crossover

Cold verification of `2026-11-30-synthesise-51.md` (`32fb2b27`) against `census.tsv` (SHA-256 `c70e5a7d…`), `summary.txt` (`3b5c1e38…`), and `heldout_v3_container.txt` (`900c440a…`) reproduces every reported figure to the exact byte:

- `233` primary Wikidata blocks at `w = 16`: `n = 209,697,662`, `r = 15,141,602` (`r/n = 0.0722`), `m = 26,567,581`, `B = 14,438,638` (`B/r = 0.9536`), `4m = 106,270,324 B`, `bmp_n = 26,212,225 B`, `bmp_m = 3,321,050 B`; width histogram sums exactly to `B`, giving `w >= 5` gross saving `[18,839,540..22,364,636] B` (`17.73–21.05%` of `4m`).
- In `heldout_v3_container.txt`, `v3` min COLD `C` is `248.87 ms` (`v3_B4_lit_only`) against `ctrl_fwd_4lane` max `C+E` `172.21 ms` (gap `76.66 ms`).

Reading `05f2c6fc`, `64a62519`, `0dfe6f6e`, and `32fb2b27` together adds two tighter constraints:

1. **Both tracks hit the same `O(r)` fragmentation wall, leaving a 31x–42x deficit against 4-lane emission.** On the 116-block held-out COLD table with matched 4-lane emission (`ctrl_fwd_4lane` `E = 59.99 ms`), `v3_B4_lit_only_4l` cuts `E` by only **4.41 ms** (`55.58 ms`) and `v3_B3_compact_4l` by **5.94 ms** (`54.05 ms`), while adding **+186.71 ms** (`271.15 vs 84.44 ms`) and **+241.03 ms** (`325.47 vs 84.44 ms`) of construction excess — **42.3x** and **40.6x** the actual 4-lane emission saving (`31.5x` even on `v3_B4` min `C` excess `164.43 ms` vs `5.21 ms` best `E` delta). Both `return-band-census` (`d = r - 1`, `B = 0.954 r`) and `BandBipartite` (`61,932` intervals/block of mean width `1.88`) are governed by `r` on thin-run anchors; micro-optimising `v3`'s remaining `census (61.5) + replay (50.0) + excess wire (55.1) = 166.6 ms` cannot close a 4–6 ms emission budget on this single-round disjoint-class product (`10.88M` visits vs historical RePair F1a's `4.53M`).
2. **Dense move-structure FL (`16 B * r`) has almost no viable regime against current mibz2.** `2026-11-30-return-band-census.md` suggests valuing a whole-block move-structure FL (`~1.15 B/row` against the `4 B/row` T-vector). On primary Wikidata blocks (`r/n = 0.0722`), `16r/n = 1.155 B/row` beats the `4 B` T-vector only where `OpenCells` already runs at **`0.543 B/row`** (`4m = 0.507 B/row` plus `7.50 MB` dict = `0.036 B/row`) — losing by `2.13x`. On `Segmented` fallback blocks (`r/n >= 0.21`, where mibz2 actually pays the `4 B/row` T-vector), `16r/n >= 3.36 B/row`, leaving only the sliver `0.21 <= r/n < 0.25` below `4 B/row` (and `11.66 B/row` on Wikidata's 198 non-primary blocks at `r/n = 0.7289`) unless band records shrink well below 16 B.
