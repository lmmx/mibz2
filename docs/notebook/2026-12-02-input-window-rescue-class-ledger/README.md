# `input-window-rss-trim-rescue`: measured per-class mapping and context-switch ledger

Consolidation contribution, 2 December 2026, on master `efdbe4bc`. Diagnostic VM evidence only (4 vCPU, shared host); it is not a gate, an i9 measurement, or a frozen registration.

## Why

Three consolidations (30 Nov, 1 Dec, 2 Dec) retained this card at `idea` on arithmetic over archived counts. The 2 December delta asked that the next step count the real candidate's mappings rather than infer them from threshold sweeps. This record does that for the cheapest lever and decomposes the remaining cost by buffer class, so the deferral below names what actually has to change.

## Arms

| arm | binary | what |
|---|---|---|
| `base` | `ab` built from master | control |
| `h1660` | master + `7997b311` (#1660's source commit; one trivial `src/stream.rs` conflict resolved by keeping both the `at_end_magic` fn and the new test module) | the stopped trim |
| `h1660s` | `h1660` + [`syms-bound.patch`](syms-bound.patch) | lever (a): `syms` reserve bounded to `n_sel.min(MAX_SELECTORS) * GROUP` in `src/block.rs` instead of unconditional `MAX_SYMS` |
| `s_tt_only` | `h1660s` under `MALLOC_MMAP_THRESHOLD_=1048576` (diagnostic only) | maps `tt` (3516 KiB) but not output (936 KiB) |
| `s_none` | `h1660s` under `MALLOC_MMAP_THRESHOLD_=4194304` (diagnostic only) | maps neither |

The two env-pinned arms are a decomposition device. Setting allocator policy from the library remains excluded by the card.

Corpus: `ab gen 4` `pattern.bz2`, SHA-256 `322d3789804a350f…` (identical to the earlier audits). Command: `ab child mibz2 T pattern.bz2`.

## Mapping ledger (`strace -f -e trace=mmap,munmap`, [`ledger.py`](ledger.py), default glibc unless stated)

| arm | T | mmap | munmap | large munmaps by size (KiB × count) |
|---|---:|---:|---:|---|
| base | 4 | 41 | 16 | 4100×3, 65536×3, 2 arena-sized |
| h1660 | 4 | 75 | 50–51 | 516×2, **936×17, 1760×13, 3516×4**, 4100×1, … |
| h1660s | 4 | 60–61 | 36–38 | 516×2, **936×14–16, 3516×4**, 4100×1, … |
| h1660s @1 MiB | 4 | 51 | 20 | **3516×4**, 4100×1, … |
| base | 8 | 53 | 22–24 | 4100×3, 65536×5–7, … |
| h1660 | 8 | 106 | 75–78 | 516×2, **936×21, 1760×24, 3516×8**, … |
| h1660s | 8 | 82–83 | 51–52 | 516×2, **936×21–22, 3516×8**, … |

The base and `h1660` counts reproduce the 1 December audit (41/16 and 75–76/50–51 at 4T). Bounding `syms` removes every 1760 KiB `syms` mapping (13 at 4T, 24 at 8T) and nothing else. The frozen-to-be Clause 6 bar at 4T is ≤ 45 mmap and ≤ 17 munmap; `h1660s` is at 60/37. Even with output removed (`@1 MiB` row) the four per-worker `tt` mappings leave 51/20, which fails, exactly as the 2 December ledger predicted.

## Context switches by class ([`pair.py`](pair.py), 21 alternating shuffled rounds after one warm run each; whole-process `ru_nvcsw`, medians)

| arm | T=4 nvcsw | T=8 nvcsw |
|---|---:|---:|
| base | 66–67 | 102–113 |
| h1660 | 137 | 178 |
| h1660s | 115 | 169–178 |
| s_tt_only (output not mapped) | 93 | 130 |
| s_none (nothing mapped) | 69 | 122 |

Differences attribute the excess voluntary switches (the 29 November metric for the churn) to classes:

| class | T=4 | T=8 |
|---|---:|---:|
| `syms` (h1660 → h1660s) | ≈ 22 | ≈ 0–9 |
| output buffers, 936 KiB (h1660s → s_tt_only) | ≈ 22 | ≈ 39 |
| `tt`, 3516 KiB (s_tt_only → s_none) | ≈ 24 | ≈ 8 |
| residual not explained by mappings (s_none − base) | ≈ 2 | ≈ 9–20 |

So the cheap lever removes about a third of the 4T excess and almost none of the 8T excess, which is where #1660's frozen STOP fell (`pattern/8`). At 8T the output-buffer pool is the dominant class; at 4T output and `tt` share it.

Whole-process wall on this VM (process start included) has an inter-decile ratio range of about ±20% at 21 rounds and cannot resolve the 5–7 ms effect; the wall columns in the JSON files are retained but carry no verdict. Peak RSS on `pattern` is unchanged across arms (40–42 MiB at 4T, 72 MiB at 8T).

## Correctness of the `syms` bound

`decode_runs` and `Patches::flush` append to `syms` with safe `Vec` growth (`src/huff.rs` is `#![forbid(unsafe_code)]`; `decode_runs_bmi2` only differs in target features), so a smaller reserve can grow but cannot overrun. On the `h1660s` tree, `cargo test --release --lib` gives 226 passed, 1 failed, 2 ignored. The failure is `trace::tests::ledger_matches_a_workers_buffers`, whose assertion `syms_cap == ledger "symbols".alloc` encodes the memory ledger's fixed `2 * MAX_SYMS` (`src/trace.rs:914`). It passes with the bound reverted. A real candidate must update the ledger's `symbols` entry to the per-block bound; this is a documented-invariant change, not a decode error. `examples/bzcat` from base and `h1660s` gives SHA-256-identical output to Python's `bz2` on all six `ab gen 4` corpora at 1, 4 and 8 threads (36/36 cells). Error text and exit codes are identical for a corrupt header and for `text`, `records` and `runs` truncated at 1,000 and 50,000 bytes.

## What this changes

The rescue cannot pass its own count clause by fixing `syms`, and an extra `tt` mapping per worker alone breaks the clause. Both remaining classes are decoder-lifetime pool allocations, not per-block churn. The next real lever is a representation change in the delivery path: output slots that are below any plausible mmap threshold (chunked output segments), or one shared mapping that owns both the output pool and the workers' `tt`. That is architecture in `src/parallel.rs` and `src/bwt.rs`, not a rescue of a 12-line constant change.
