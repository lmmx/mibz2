# Constructor receipt: the 128-row destination directory does not pay

- **Claim:** permutation-constructor-golf; one bounded distinct v6 follow-on.
- **Verdict:** **NO ESTABLISHED BENEFIT / scoped STOP** for the frozen v7 directory tradeoff. Exact output and product metrics are preserved; only 1/8 primary phase cells passes the required 5% reduction, and only 5/8 passes the 2% full-cost bound. No retuning or rerun.
- **Contract:** sampled-cut, single-round BandBipartite labelled first-return map in the f1a envelope; not RePair's F1a/F1b product and not a price-linked atlas record. The only candidate change is a 128-row destination directory instead of 32 rows. The same forward correction finds the unique containing band. Sample selection, cut, dictionary, contraction and consumer are unchanged.
- **Pre-data protocol:** `4dfb4171c4843a224295f4aaf1a39b897127c31b`, `research/permutation-constructor-probes/band-bipartite-f1a/protocol-v7.md`; [pre-data issue record](https://github.com/lmmx/mibz2/pull/145#issuecomment-7318098125).
- **Implementation:** `0ed03c95d90edf36c3a5ee492519d8a379a9c647`, the standalone crate's `src/band_bipartite.rs` and `src/main.rs`. Portable process logger at `03a5b33a3c70cd81a7d42f880231f295c5746eb8:research/permutation-constructor-probes/band-bipartite-f1a/data/run_v7.py`; these commits remain on `research/constructor-coarse-directory`. Root baseline `58a83dd64018ed762a4a40aac0e25a55d16a2457`; the probe's existing `open_core.rs` is unchanged. All source uses the existing `forbid(unsafe_code)` boundary.
- **Raw evidence:** `research/permutation-constructor-probes/band-bipartite-f1a/data/v7/`: exactness logs, complete raw phase repeats, rendered tables, summary, machine/toolchain/binary identities, and process resources. `data/summarize_v7.py` computes each repeat's sort+census sum before taking its median; medians of phases are not silently added.

## Cell, inputs and costs

Intel Xeon Platinum 8573C cloud machine; five exposed CPUs, four-CPU cgroup quota, one thread pinned to CPU 0. Exposed LLC is 260 MiB, L2 2 MiB/core. Rust **1.90.0**, baseline x86-64 and `-C target-cpu=native`. These are new local indicative cells; they cannot revise the historical Rust 1.99.1 Haswell records. Existing 64 MiB eviction is labelled **EVICT64**, not established cold LLC. Ordinary scheduling noise and code layout remain possible; every sample is retained.

Canonical corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks (233 admitted, 198 forced non-admitted). No parameter sweep: the first 117 admitted blocks remain the old development split; timing uses the last 116 (104,398,845 rows), seven rotating interleaved repeats in each regime. Existing runs/text/random guards use five warm repeats. Both actual timing invocations exited 0: baseline 63.317 s / 367,812 KiB process peak RSS; native 59.552 s / 367,604 KiB. No hidden successful or failed timing invocation exists; the initial missing `/usr/bin/time` launch never executed the binary and is retained separately.

C includes the actual online probe's A6a/A6b, sorting/directory creation, sampling/cut, dictionary materialisation, rank and wiring; E is its actual forward emitter. MTF/scanning/input loading and the independent correctness comparisons are outside this constructor/consumer diagnostic. No default decoder wall, current C0/E0 price, i9 projection or adoption result follows. Each arm has separate reusable buffers, avoiding v6's larger directory allocation contaminating v7's scratch metric; old `bench`/`train` commands retain their previous shared-buffer regime.

## Exactness before timing

Both builds pass all four tests in debug and release: exhaustive small permutations/invalid rejection, exhaustive directory partitions and bucket boundaries, synthetic/multicycle cases, and guard corpora. The full command reports **5,039/5,039** generic orbit checks plus **5/5** invalid rejections; **429/429** synthetic checks; **264/264** for each of three guards; **7,689/7,689** admitted checks with zero one-use violations; and **6,534/6,534** forced non-admitted checks. A separate direct v6/v7 comparison checks output and every product metric except intentionally different scratch bytes: **4,310** real-corpus comparisons and **80** per guard, **4,550 per build**, all identical, at both forced and guarded cut settings. Directory lookup is also checked against a direct containing-band oracle over all interval partitions up to length 12, at three scales, plus 513 singleton bands crossing every bucket boundary.

## Primary single-lane results

Times are medians in ms. Each arrow is matched **v6 -> v7**, within this run only. C+E is the median of per-repeat totals, not the sum of the displayed C and E medians. Full tables, ranges, four-lane cells and all raw repeats are retained in the logs.

| Build / regime / product | sort+census | C | E | C+E | C+E ratio |
|---|---:|---:|---:|---:|---:|
| baseline / WARM / FullShort | 42.214 -> 44.745 | 255.48 -> 266.09 | 75.77 -> 74.75 | 331.25 -> 340.84 | 1.0289 |
| baseline / EVICT64 / FullShort | 42.151 -> 46.381 | 258.71 -> 277.91 | 74.81 -> 76.76 | 334.13 -> 355.53 | 1.0641 |
| baseline / WARM / LitOnly | 37.758 -> 35.335 | 248.90 -> 249.56 | 81.94 -> 76.67 | 330.84 -> 324.16 | 0.9798 |
| baseline / EVICT64 / LitOnly | 34.132 -> 35.753 | 240.80 -> 251.47 | 78.16 -> 79.63 | 318.39 -> 327.83 | 1.0296 |
| native / WARM / FullShort | 43.545 -> 45.302 | 242.85 -> 246.68 | 75.50 -> 75.72 | 316.61 -> 321.97 | 1.0169 |
| native / EVICT64 / FullShort | 42.894 -> 44.751 | 245.36 -> 245.99 | 74.31 -> 74.57 | 321.01 -> 320.56 | 0.9986 |
| native / WARM / LitOnly | 34.351 -> 36.189 | 227.44 -> 229.91 | 77.42 -> 78.66 | 304.86 -> 307.85 | 1.0098 |
| native / EVICT64 / LitOnly | 35.526 -> 35.877 | 225.65 -> 228.61 | 77.82 -> 78.48 | 303.98 -> 305.89 | 1.0063 |

The directory saves about 2.6–3.6 ms in median sorting/directory time across primary cells, but census rises about 2.1–7.4 ms. The frozen combined-phase criterion passes only baseline warm LitOnly; seven other primary cells are 1.0–10.0% slower. The local full-cost bound fails in three baseline cells. Some unchanged phases also move: baseline one-lane wiring is about 9–11 ms slower in v7 while native wiring differs by about 0–1 ms. Code layout and scheduling are confounders, not post-hoc corrections or grounds for a rerun. For example, baseline warm LitOnly C+E ranges overlap broadly (v6 316.96–426.67 ms, v7 318.80–685.05 ms). This excludes a demonstrated benefit under the frozen test; it does not prove every coarse-directory implementation slower.

## Representation, scratch and guards

Products are identical: FullShort **10.642 M** visits, **425.0 KiB/block** representation; LitOnly **11.033 M**, **437.0 KiB/block**. Both have zero one-use visits and zero held-out fallbacks. Four-lane variants have the same products; their full-cost ratios range 0.9803–1.0604 and none rescues the required single-lane phase condition.

Tracked peak scratch falls in every primary cell: FullShort **1,768.2 -> 1,749.5 KiB** baseline and **1,718.4 -> 1,699.7 KiB** native; LitOnly **1,688.3 -> 1,670.1 KiB** baseline and **1,639.7 -> 1,621.4 KiB** native. This is about 18–19 KiB, roughly 1.1%, not a 75% reduction in total memory. The 75% reduction applies only to directory entries. The inherited scratch estimator counts vector lengths and hash allocations, not every retained capacity or allocator overhead; whole-process peak RSS above includes the corpus and all ten arms and cannot be attributed to either arm.

Runs and random guards retain **8/8** fallbacks and zero one-use visits in every arm/build. Text FullShort retains its 0.044 M-visit product; text LitOnly retains **8/8** fallbacks. Timing variation is retained rather than hidden: baseline LitOnly runs C+E is **7.01 -> 7.77 ms**, native **6.88 -> 6.69**; FullShort text **1.95 -> 2.14** baseline, **1.87 -> 2.09** native; FullShort random **15.97 -> 16.58** baseline, **16.09 -> 16.40** native. Correct fallbacks do not certify unchanged runtime.

## Disposition and next distinct lever

Preserve v7 as an exact negative diagnostic; do not replace the v6 comparator or claim a new constructor record. Prior v1–v6 verdicts, #992/#1013/#1038 STOPs, the catalogue and production code remain unchanged. The broad opportunity remains live: v6's larger rank/materialisation phase is untouched and still has a distinct existing research lever. Under the recurring constructor claim, reducing those allocations/passes is a more material next question than another directory-width sweep. Any future directory causal study would need a separately frozen control for code layout; no successor experiment is launched here.
