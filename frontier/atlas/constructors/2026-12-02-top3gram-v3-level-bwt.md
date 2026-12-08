# A breadth-first top-3-gram trie loses to the depth-first record

Claim: `permutation-constructor-golf`. **Scoped STOP for `v3_level_bwt`.** It is exact on every tested input, but in the development screen it is 1.23–1.30× *slower* than the matched `v2_back_trie_mlp4` constructor, against a frozen continuation requirement of ≤ 0.90× in at least one build. No held-out run was made, and no constructor record, paid break-even or decoder gain is claimed. The v0–v2 receipts and verdicts (`2026-12-01-top3gram-flat-c32-online-baseline.md`) stand unchanged, as do all BandBipartite and #992/#1013/#1038 STOPs.

## Contract and reproducibility

- **Product:** the exact `top_3gram_flat_c32_1lane` forward first-return map (`A = [l3, r3) ∪ {orig_ptr}`, `FlatSpanMap`, 1-lane c32 consumer), unpriced, online.
- **Registration:** `d66a66b9d19d773f3d2965944e3a53cce1d0b17a`, `research/permutation-constructor-probes/top3gram-flat-c32/protocol-v3.md`, pushed before any implementation or timing.
- **Measured implementation:** `6a9baecae4279d96f62a5f4dc96fc42b93324bd0` (`construct_v3_level_bwt` in `src/constructors.rs`; the `bench3`/`guards3` arms and v3 exactness in `src/main.rs`). The later untimed `profile` subcommand does not touch timed code. All code is under the crate's `forbid(unsafe_code)`. No root `src/`, root `Cargo.toml`, `catalog.json`, queue or production change was made.
- **Raw evidence:** `research/permutation-constructor-probes/top3gram-flat-c32/data/v3/` contains the environment, binary SHA-256 values, test and exactness logs, development outputs, per-repeat TSVs, child-specific `wait4` process receipts, `dev-summary.txt` (from `data/summarize_v3.py`), callgrind function summaries and `MANIFEST.sha256`. The runner is `data/run_v3.py`, which refuses to overwrite.
- **Cell:** a cloud VM with an `Intel Xeon Processor @ 2.10GHz`, 4 vCPU, 2 MiB L2 per core and 260 MiB L3, pinned to `taskset -c 2`, Rust 1.99.1, baseline x86-64 and `-C target-cpu=native`. This is a **new local cell**. Its values are not comparable with the 2.30 GHz Haswell receipt (where `v2` C ≈ 750 ms), and EVICT64 (64 MiB) does not flush this L3.

## Mechanism tested

`v3` keeps the shared Phase 1 (`discover`) and Phase 2 (`build_packed_runs`) unchanged. It replaces the depth-first trie with a level-synchronous frontier of affine pieces `(lo, hi, dst, node)` kept in increasing BWT order:

- `LF_c` is order-preserving, so children appended to 256 per-byte lists come out already sorted and need no sort.
- The `runs` cursor is monotone within a level.
- Node identity comes from adjacency (`last_parent[c]`).
- Spellings come from parent pointers.
- Width-1 nodes use the same path as wide nodes: there is no separate singleton chase or MLP queue.

The hypothesis was that removing the DFS linked-list bookkeeping and the random `runs` lookups would cut `prop`.

## Exactness (Rule 0): PASS

Both builds pass 3/3 release unit tests. `exact` passes on both builds, with v3 checked per anchor `(next_anchor, word bytes)` against v0, with equal `m`/`mark`, equal word count and spelling length to v2, and byte-identical decoded output:

- invalid-input rejection: 3/3 for v0–v2 and 3/3 for v3;
- exhaustive `n = 1..=6` permutations with every `orig_ptr`: 5,039/5,039;
- exhaustive binary strings: 642/642;
- synthetic and multicycle suite: 14/14;
- guards: 8/8 ×3;
- all 431 Wikidata blocks: 233 admitted plus 198 forced.

The product is identical to v2's: 35,980,334 B total, 421,433 distinct words and 2.867 M visits on the 117 development blocks.

## Development screen (first 117 admitted blocks, 3 repeats)

Values are medians of per-repeat values in ms, from `dev-summary.txt`. EVICT64 was also produced by the existing suite and is reported, but the frozen decision uses WARM.

| Build / regime | `prop` v2 → v3 | `C` v2 → v3 (ratio) | C ranges v2 / v3 | `C+E` v3 / `ctrl4` |
|---|---:|---:|---|---:|
| baseline / WARM | 380.69 → 518.39 | 469.19 → 608.69 (**1.2973**) | 451.66–513.08 / 595.14–628.37 | 4.62 |
| baseline / EVICT64 | 374.40 → 507.08 | 460.22 → 595.52 (1.2940) | 457.43–464.58 / 587.62–596.09 | 4.56 |
| native / WARM | 383.91 → 496.64 | 474.60 → 584.19 (**1.2309**) | 459.01–499.39 / 581.13–591.39 | 4.38 |
| native / EVICT64 | 372.07 → 492.85 | 460.13 → 578.97 (1.2583) | 448.44–498.38 / 571.87–596.45 | 4.24 |

The control `ctrl_open_fwd_4lane` spreads are 1.0173–1.2446, all VALID. The baseline WARM control (1.2446) sits near the 1.25 gate. Process receipts: both invocations exited 0, 12.41 s / 12.32 s wall, about 316.6 MiB child peak RSS across corpus and all arms.

**Scratch price.** Retained-capacity accounting for v3 gives 4,340.7 KiB/block, against v2's length-based 660.1 KiB/block. The two estimators differ by construction, but v3 is clearly larger: it records all trie nodes (14.28 M nodes on 117 blocks) and double-buffers its frontier.

## Why it lost

Structural counts (untimed) on 117 blocks: v3 processes 23.33 M pieces, including 19.21 M of width 1, and mints 14.28 M nodes over 41,140 levels. v2 mints 2.47 M multi-row nodes plus 11.81 M singleton chase steps.

An instruction-count diagnostic (callgrind, construct functions only, first 20 development blocks, debug-info release build; untimed) gives **848.5 M instructions for v3 against 650.5 M for v2, a ratio of 1.304**. That matches the 1.23–1.30× wall ratios. On this cell the constructor is instruction-bound, not latency-bound:

- With 2 MiB L2, the about 1.2 MiB `runs` table is L2-resident, so BWT-ordered locality has little to recover.
- Uniform BFS turns v2's tight scalar singleton loop into general piece, node and list operations.
- Parent-pointer spelling adds a dependent walk per leaf byte (about 36 M instructions on 20 blocks).

v2's own profile has no single dominant site. Shared Phase 1+2 take about 23% of its instructions, the singleton drain about 29%, and DFS bookkeeping and vector operations the rest.

This is a scoped verdict for this mechanism and cell. It does not exclude a BFS on a smaller-L2 machine, where v2's random lookups miss.

## Paid-route bound on this cell (informational)

The control's development `C+E` is about 135 ms, and the top-3-gram consumer `E` is about 14 ms. A paid break-even at ≤ 0.95× therefore needs `C ≲ 114 ms`. The shared Phase 1+2 alone cost about 88 ms, which leaves about 26 ms for propagation over about 11.8 M singleton steps and 2.5 M multi-row nodes, about 1.8 ns per step equivalent. Any constructor that chases singletons one row at a time cannot plausibly meet that. Reaching paid break-even for this product online requires removing per-row singleton chasing and most of the discovery pass, not tuning trie bookkeeping. This is arithmetic from the measured medians, not a registered test or an impossibility theorem.

## Disposition and next lever

The v3 candidate is stopped under its frozen development rule. No held-out spending was warranted, and there will be no unchanged rerun. The recurring claim remains open only for a distinct credible lever. Two candidates:

1. A packed selective first-return operation that advances whole source intervals through base bands (the new reference under `research/labelled-interval-contracts/`, delta `2026-12-02-selective-labelled-first-return`). It is priced against v2 with the same full costs, and could avoid per-row singleton steps entirely.
2. A fused Phase 1+2 that removes the separate `table` pass, priced as a constructor record only.

Neither is a proven saving.

Effort: registration, implementation, exactness, the development screen, the diagnostic and this receipt fit well inside the 3-hour budget.
