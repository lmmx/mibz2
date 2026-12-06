# Runt blocks and the 1-thread `ll` refill: investigation record

Investigation `explore--runt-ll-memset` (claude-code, session `2b86fc096acb`), mechanism `runt-small-route-buffer`. Append-only. Draws on [the OpenCells work anatomy](../../../docs/notebook/2026-12-02-explore-open-work-anatomy/README.md), whose Finding 1 traced the 1-thread `memset` to runts shrinking `Scratch::ll`.

## Question

The anatomy note found that a small block (a "runt", under 1 KiB) decoded on the run route leaves `Scratch::ll` short, so the next full OpenCells block's `construct_capped` (`src/open.rs:394`, `out.resize(n + INLINE, 0)`) zero-fills about 900 KiB that the walk then clears. Three things were open:

1. Can a change confined to `src/lib.rs` (unowned; `src/open.rs` is held by `default-a5a6a-fast-build`) remove that refill exactly?
2. What does it save on the production 1-thread path, `mibz2::decode`, which includes the scan, rather than on `decode_block` alone?
3. A first timing showed the runt fixture 20-38% slower than the clean one in repeated in-process decodes. Is that the refill?

This is exploratory evidence. No decision rule was frozen before data, and nothing here qualifies a production change.

## Method

- Source: `origin/master` `e6a3fa8e` (`src/lib.rs` blob `d2e92df2`; no `src/` change since `b7f148af`, where the first runs were taken).
- Inputs: the anatomy note's deterministic generator (`docs/notebook/2026-12-02-explore-open-work-anatomy/gen_corpus.py`), digests in `results/inputs.sha256`: `open_low_rn` (12 full Open blocks), `open_low_rn_runts` (the same with 12 interleaved runts) and `open_mid_rn`.
- Probe: [`decode1t_probe.rs`](decode1t_probe.rs), built as a local example. It calls `mibz2::decode` (the production serial path) and reports per-repetition wall time, minor faults and user/system ticks from `/proc/self/stat`.
- Instructions: Callgrind `Ir`, one decode per process, rustc 1.99.1 `--release`. The VM has 4 vCPUs, no SMT and no PMU.
- Allocator: `strace -e mmap,munmap,brk,madvise,mremap` over four repetitions in one process.
- Candidate: [`small-route.patch`](small-route.patch). On the run route, a block with `n < 64 KiB` (the same bound as `POOLED_FROM` in `src/parallel.rs`) is inverted into a separate `Scratch::small` buffer, so `ll` keeps its length. No unsafe code. It skips `record_allocation` on that route (test/trace bookkeeping only), which a production version would have to keep.

## Results

**1. The patch removes the refill exactly.** Output is byte-identical to `bzip2 -dc` on all three fixtures (SHA-256 prefixes `2e55754921ac4a4d`, `b55aaaa884b97d67`, `f7f997ce71dcbe57`).

| `mibz2::decode`, one process | total Ir | `__memset_avx2_unaligned_erms` Ir |
|---|---:|---:|
| master, `open_low_rn` | 310,413,578 | 628,064 |
| master, `open_low_rn_runts` | 315,216,084 | 5,019,915 |
| patch, `open_low_rn` | 310,440,763 | 628,223 |
| patch, `open_low_rn_runts` | 310,829,362 | 604,611 |

**2. The saving is 1.39% of instructions on the runt fixture**, which returns to within 0.13% of the clean fixture. That is smaller than the anatomy note's 3.2-8.1%, because that note's denominator was `decode_block` alone, while `decode` also counts the Huffman scan. `Ir` counts a `rep stosb` fill as few instructions, so the time saved is set by memory bandwidth: about 900 KiB written per runt-following block, a fraction of a millisecond per block. It applies only to the 1-thread path. The parallel workers already keep runts out of the pooled buffers (`POOLED_FROM`).

**3. The repeated-decode slowdown is not the refill. It comes from the allocator.** In four decodes in one process, the clean fixture reaches zero minor faults from the fourth repetition onward. The runt fixture keeps taking about 4,700 faults per decode, with or without the patch:

| per repetition (`taskset -c 2`) | master clean | master runts | patch clean | patch runts |
|---|---|---|---|---|
| minor faults, reps 3-5 | 1,883 / 0 / - | 4,691 / 4,678 / - | 1,883 / 0 / 0 | 4,682 / 4,677 / 4,674 |

`strace` shows why. On the runt fixture, every decode grows the `brk` heap by about 27.8 MiB (the output `Vec` doubling: +876, +820, +1,644, +4,380, +6,576, +13,152 KiB) and then shrinks it by exactly 27,828 KiB once the output is freed. glibc trims the top of the heap when the freed output sits at the top, and the next decode faults the pages back in. On the clean fixture, a live allocation sits above the output after the first decode, so nothing is trimmed and the pages are reused. The runts change only which allocation ends up highest. VM wall times are noisy (the clean fixture itself ranged 46-68 ms across repetitions), so this record gives fault counts, not a wall ratio.

## What this means

- The benchmark harness is not affected. `ab` runs each measurement in a fresh child process (`examples/ab.rs`, `child`), where both fixtures pay the same first-decode faults (about 5,900).
- Callers that decode repeatedly in one long-lived process, such as a service or a Python loop calling the bindings, can see this trim-and-refault cycle on some inputs and not others. The cost depends on allocation order, not on the codec's work. Whether it is worth handling (for example by reusing the output buffer through an API that accepts one) is a separate question, not answered here.
- The `ll` refill fix is small, safe and exact, but its value is about 1.4% of 1-thread instructions on runt-dense streams (real `wikidata.bz2` has 197 runts among 233 Open blocks). It has no effect on the 8-10 worker regime that the 10 GB/s target depends on. It would still need the production performance gates before adoption. An alternative inside `src/open.rs` (held now) would stop `construct_capped` zero-filling a buffer the walk immediately clears. Its queue staging needs `n + INLINE` initialised bytes, though, so a safe version would have to stage elsewhere. That is not priced here.

## Not done

- No i9 measurement, no wall-time claim, no production PR. The patch is kept as a file here only.
- Real `wikidata.bz2` was not available in this container.
