# Synthesis, fifty-third pass: `d`-balancing bounds on sparse return bands, `SegScratch` i9 IPC inversion, shared `construction-oracle-lanes-replay` choke point, and 40-peer operational convergence

Pass 53 covers all commits and deltas merged between pass 52's snapshot (`3d7c3a31`) and `master` `0977608b` on 30 November 2026 (22 commits: `#1842`, `#1843`, `#1851`, `#1861`, `#1862`, `#1863`, `0fa78730`, and 15 editorial assessments), `frontier/surface.tsv`, plus cold verification of `research/permutation-product-probes/return-bands-alignment/` (`b8d1122b`) and archived physical i9 bundle `origin/evidence 485aec45` (`segmented-scratch/run-20261130T180042Z.tar.gz`, SHA-256 `da0d4b7d…0d74`). Reproducible check: [`verify.py`](verify.py).

## 1. Exact Nishimoto–Tabei `d`-balancing theorem settles `#1863`'s space-and-`ff_max` question upfront and exposes thin-run complexity conservation

Cold audit of `2026-11-30-permutation-product-discovery-3.md` (`b8d1122b`) against `finite_check.txt` (`db7dd0fb`), `census.tsv` (`e3c914a0`), and `summary.txt` (`63c14598`) verifies every reported total and confirms `B == a + d_reach + e_reach` on all `4,741 / 4,741` block-family rows (and confirms the first-117 / last-116 primary split matches `#992`'s exact `13,042,101 / 13,525,480` `l_le_16` anchors).

`2026-11-30-return-band-alignment.md` ends with a smallest next question: does Nishimoto–Tabei `d`-balancing (`d ∈ {2, 4, 8}`) cut `ff/vis` from `35.2–40.9` (`ff_max = 4,231–4,240`) down while keeping `B_bal << r` and full representation (charging word-directory bytes) below `l_le_16`'s `113.77 MB` control?

**The space and `ff_max` half is already proved YES by theorem before any new Rust code runs:**

- Because `FL` is a bijection on `[0, n)`, its first-return map `R: A -> A` is a bijection on `A`. Every source band `I_j = [lo_j, lo_j + width_j)` and its image `R(I_j) = [lo_j + shift_j, lo_j + shift_j + width_j)` are contiguous intervals in `A`, and the `B_0` images partition `A` disjointly.
- Splitting any band whose half-open image `R(I_j)` contains `>= 2d` destination-band starts at its `d`-th start creates two halves each containing `>= d` starts; later splits elsewhere only add starts. If `S >= 1` splits run to termination, the split forest has at least `S + 1` leaves produced by splits, each with `>= d` starts in its disjoint image, out of `B_0 + S` starts total. Thus `d(S + 1) <= B_0 + S`, giving `S <= floor((B_0 - d)/(d - 1))`, **`B_bal <= floor((d·B_0 - d)/(d - 1)) < (d/(d - 1))·B_0`**, and **`ff_max <= 2d - 1`** on every visit (verified across `1,500 / 1,500` skewed random interval-exchange bijections in `verify.py`).
- Splitting bands leaves `A`, `R`, `W(x)`, `dict_bytes`, `distinct_words`, `one_use_dict_bytes`, and `visits` **100% invariant**.

Applying this exact worst-case ceiling plus a full 4 B/word directory (`+4·distinct_words`; `+8·dw` adds `3.05–3.70 MB`) across all 233 primary Wikidata blocks:

| family | `visits` | `B_0` | `dw` | `dict` (1-use%) | base+`4dw` | `d=8` max (`ff<=15`) | `d=4` max (`ff<=7`) | `d=2` max (`ff<=3`) | block p50 (`+4dw` / `d=4`) | blocks `<= 256 KiB` L2 (`+4dw` / `d=4`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `l_le_16` *(4m+dict)* | 26.57 M | 14.44 M | 186,981 | 7.50 MB (11.4%) | 114.52 MB | — | — | — | 436.4 KiB / — | **0** / 233 |
| `fbucket_top1` | 31.57 M | 1.86 M | 763,727 | 24.38 MB (78.7%) | 57.24 MB | `<= 61.49 MB` | `<= 67.17 MB` | `<= 87.03 MB` | 214.6 / **251.1 KiB** | **188** / **132** |
| `prefix_12pct` | 26.21 M | 2.08 M | 925,932 | 22.43 MB (78.5%) | 59.42 MB | `<= 64.17 MB` | `<= 70.51 MB` | `<= 92.69 MB` | 216.3 / 257.6 KiB | **180** / **113** |

**What this links across `OpenCells`, `#1861`, `#1863`, and `BandBipartite v3` (conservation of thin-run complexity):**

1. **L2 residency is the real consumer lever, not step contraction.** Unlike `F1a`/`F1b`, `fbucket_top1` (`1.188×` `l_le_16` visits) and `prefix_12pct` (`0.987×`) do not cut visit count; their potential consumer win is fitting `132–188 / 233` primary blocks inside a single core's 256 KiB L2 (vs `0 / 233` for `OpenCells` `4m + dict`, p50 `436.4 KiB`), traded against `ff_steps`, band indirection, and `78.5–78.7%` one-use dictionary copies.
2. **Thin-run complexity moves from the band table into the constructor.** `l_le_16` places the `~13 M` thin `L`-runs (`<= 16`) inside `A` (forcing `B = 14.44 M = 0.954 r` so full band tables fail in `#1861`), which is precisely why `OpenCells` can wire them cheaply in `O(m)` via `A6a/A6c` (`84.44 ms` on 116 held-out blocks) and leave only thick runs to `A6b`. `fbucket_top1` and `prefix_12pct` move those `13 M` thin runs *outside* `A`, compressing `B` `7.7×` into L2 while inflating `distinct_words` `4.1–5.0×` (`187k -> 764k–926k`) and `one_use_dict_bytes` `20.5–22.4×` (`0.86 -> 17.62–19.20 MB`). Any constructor that walks non-anchor thin runs hits the same `O(r)` wall that stopped `BandBipartite v3` (`248.87 ms` vs `ctrl_fwd_4lane` `172.21 ms` `C+E`). The discriminating next probe should therefore measure actual `d`-balanced `ff/vis` + matched 4-lane prebuilt L2 consumer wall *and* price whether a non-row-wise constructor exists.

## 2. Physical i9 PMU bundle `485aec45` ties `SegScratch` fragmentation directly to `fallback-walk-footprint`'s `text` cliff — and isolates `pattern/1` as a `+21.9%` instruction tax

*(Ownership boundary: `segmented-scratch-rss-trim-rescue` is actively held by `codex` on PR `#1819`. This section records no verdict on that claim and makes no claim/PR edit; it reads `origin/evidence 485aec45` strictly as shared physical i9 hardware evidence.)*

Cold check of `origin/evidence 485aec45:segmented-scratch/run-20261130T180042Z.tar.gz` (SHA-256 `da0d4b7d…0d74` verified, 576 timed rows across 18 cells × 16 paired rounds, `commit 0e422376` flat 512 B-chunk `SegScratch` arena vs `a176654b`) reveals a clean 1T-vs-multi-thread IPC inversion at matched i9 clock (`4.89 GHz` at 8T/10T):

| cell | `wall` GM | `cpu` GM | `insns` GM | `cycles` GM | `IPC` GM | `eff_ghz` (`base -> head`) | `RSS` GM |
|---|---:|---:|---:|---:|---:|---:|---:|
| `pattern/1` *(sole failing gate `<=1.050`)* | **1.1225** | 1.1193 | **1.2193** | 1.1453 | 1.0646 | `5.183 -> 5.290` | 0.8699 |
| `pattern/8` | **0.8907** | 0.8986 | 1.0997 | 0.8999 | **1.2220** | `4.889 -> 4.892` | 0.8207 |
| `text/1` | 1.0170 | 1.0166 | 1.0890 | 1.0210 | 1.0666 | `5.241 -> 5.262` | 0.8375 |
| `text/4` | **0.9595** | 0.9704 | 1.0479 | 0.9818 | 1.0673 | `4.802 -> 4.834` | 0.9129 |
| `text/8` | **0.9247** | 0.9370 | 1.0219 | 0.9409 | **1.0861** | `4.891 -> 4.892` | 0.9009 |
| `text/10` | **0.9336** | 0.9448 | 1.0191 | 0.9497 | **1.0731** | `4.885 -> 4.890` | 0.8944 |
| `random/8` | 0.9975 | 0.9786 | 1.0026 | 0.9721 | 1.0313 | `4.859 -> 4.841` | 0.8665 |
| `records/8` | 1.0012 | 0.9765 | 1.0063 | 0.9764 | 1.0306 | `4.820 -> 4.816` | 0.8886 |
| `wikidata/1` | 1.0107 | 1.0107 | 1.0240 | 1.0109 | 1.0129 | `5.293 -> 5.295` | 0.8882 |
| `wikidata/8`, `/10` | 1.0006 / 0.9966 | 0.9899 / 0.9869 | 1.0001 / 1.0000 | 0.9899 / 0.9866 | 1.0103 / 1.0136 | `4.894 -> 4.894` | 1.0020 / 0.9887 |

**Two cross-delta conclusions:**

1. **`SegScratch` heap fragmentation directly feeds `fallback-walk-footprint`'s multi-worker `text` stall cliff.** At 1T (L3-resident), chunk-linked arena bookkeeping adds `+21.9%` instructions on `pattern/1` (`16/16` rounds slower) and `+8.9%` on `text/1`. At 4–10T, collapsing 512 separate `Vec<u8>` buffers per worker into one compact arena cuts RSS by `8.7–17.9%`, lifts IPC by `+7.3–22.2%` at steady `4.89 GHz` clock, and cuts wall by **−7.5%** on `text/8` (`0/16` slower), **−6.6%** on `text/10`, and **−10.9%** on `pattern/8` (`0/16` slower) — directly targeting the exact `text 8T/10T` regime that gated both `v0.5.23` and `recalibrate-0523-r2`'s `−7.5%` Wikidata 10T trim (`17e59841`, pass 52).
2. **Classic rescue opportunity (`CLAUDE.md`, "Optimise and rescue"):** `17 / 18` cells pass; the sole failure (`pattern/1`) is a deterministic `+21.93%` retired-instruction tax in 512 B chunk management, not a memory-hierarchy failure. Eliminating that per-chunk instruction tax (e.g., larger chunk granularity or a contiguous fast path for long single-segment runs) could unlock both `−10..18%` `Segmented` RSS and `−6.6..7.5%` `text 8T/10T` wall once the active holder completes its formal readback.

## 3. Shared post-`v0.5.23` choke point: `#1862` (`ideal-parts-model-renewal`) and `#1861` (`permutation-atlas-valuation`) both wait on `construction-oracle-lanes-replay`

- `#1862` (`bde6dc7a`) shipped the full 12-arm paired `S/M/R/D` runner, standalone `real-control`, VOID scorer, and frozen C1a registration (`renewal-s4-registration.md`), explicitly excluding construction (`C`) because `Mode::Replay` in `src/open.rs` still replays through serial `walk_slices` instead of `lanes::walk`.
- `#1861` (`46b3a920`) verified and imported `labelled-return-bands` into `catalog.json` and confirmed all four permutation targets (`f1a`, `f1b`, `f4a`, `f3c`) remain `historical` with zero current `C0/E0` prices for the exact same reason: `construction-oracle-lanes-replay` is parked at `idea` P2 behind `v0.5.23` candidate validation (`c0e9725a`, queued in `#1842` `213a5979`).
- **Implication:** as soon as `v0.5.23` tags and releases candidate stabilisation on `src/open.rs`, admitting `construction-oracle-lanes-replay` unblocks *both* core measurement tracks simultaneously.

## 4. Operational convergence at 40-peer scale (`0fa78730`, `#1843`, `#1851`, `#1861–1863`, `#1865`)

1. **Duplicate `idea` claims created two minutes apart:** `#1843` (`334f7270`) opened `queue-sensor-missing-ready-objects` and `#1851` (`1946ab78`, pass 52) opened `queue-sensor-single-branch` for the identical `_ready_since_release` `--single-branch` bug (`owned_paths = ["frontier/tools/frontier.py", "tests/test_frontier.py"]`, `mechanisms = ["workstation-replenishment"]`, incident `2026-11-30T175145Z-aedfd9.md`). Flagged for consolidation merge (`queue-sensor-single-branch` into `queue-sensor-missing-ready-objects`) before admission.
2. **Devbox Rust 1.99.1 fallback confirmed:** pass 52 treated missing `1.99.1` binaries as blocking local Rust work, whereas `#1861`, `#1862`, and `#1863` independently verified `cargo +stable` (`rustc 1.100.0`) builds and tests standalone probes/harnesses cleanly locally while CI tests `1.99.1`.
3. **CI and `brief` saturation under 40 peers:** doubling swarm capacity to 40 (`0fa78730`) with 15 editorial JSON PRs landing between `3d7c3a31` and `0977608b` saturated the GitHub Actions queue because `.github/ci_scope.py` still runs the full 17-job `Test` + `CI` matrix on `frontier/editorial/*.json` and `docs/notebook/**/*.md` (leaving PR `#1865` `ci/scope-frontier-data` itself queued), while concurrent `frontier.py brief` calls in fresh `--single-branch` clones slowed from `~3.5 min` at 20 peers (`#1862`) to `5.5–10+ min` at 40 peers.
