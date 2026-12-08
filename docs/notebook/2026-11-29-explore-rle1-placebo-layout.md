# The RLE1 placebo arm does not reproduce head's code layout

In one line: PR #1567's head (`df6c129a`) moves every one of 327 comparable `mibz2` functions to a new 64-byte alignment against its base (`7ee1731b`), though only the three RLE1 kernels changed. The placebo arm `rle1-2load-random-discriminator` freezes (new kernels compiled in, old ones dispatched, new ones kept with `black_box`) restores head's 64-byte alignment for only 159 of 326. A `#[used]`-static variant that adds no caller-side code restores 89 of 329. So a placebo is another layout draw, not head's layout, and a clean `random` in it cannot attribute the loss to the mechanism.

- **Claim:** `explore` (recurring). Primary evidence only: release `examples/ab` builds (`cargo build --release --example ab`, pinned rustc 1.99.1, fat LTO, one codegen unit, the same command `bench.yml` uses for both arms) and `nm -S`. No timings.
- **Census:** [`layout_census.py`](2026-11-29-explore-rle1-placebo-layout/layout_census.py) `REF OTHER...`. It counts the `mibz2` text symbols present once and at equal size in both binaries that start at the same address mod 64 and mod 4096.

## Base against head

Only `rle::find_runs_avx2` (304 → 1,083 B) and `rle::unrle_avx2` (865 → 931 B) change size, and `rle::grow_out` (63 B) is new. No caller changes size, so nothing new is inlined anywhere. Every other function moves: 598 symbols by −112 B (≡ 16 mod 64) and 788 by +800 B (≡ 32 mod 64). Same start mod 64: **0/327**. The Column route's hot code, which `random` and `records` take for 100% of blocks, is all realigned:

| function | size | start mod 64: base → head |
|---|--:|---|
| `mtf::mtf_checkpoints_avx2` | 2,408 | 48 → 0 |
| `bwt::build` | 4,040 | 32 → 48 |
| `bwt::room_segments::<32,1,true>` / `<…,false>` | 6,714 / 6,729 | 48 → 0 / 32 → 48 |
| `crc::clmul_update` / `crc::update` | 1,221 / 547 | 32 → 0 / 48 → 16 |
| `block::decode_runs` (scanner) | 10,290 | 0 → 32 |

So on `random`, where RLE1 is 0.6% of a decode, a +2.6% wall change can come from the other 99.4% of the code. That layout can do this is already established (DECODER.md: JCC alignment swings the A5/A6a/`OutQ16` loops by 1.5–3.1% of 1W wall). Further support: on the Intel VM the prototype made `records` 2.0–2.9% *faster* (`2026-11-29-explore-rle1-gate-visibility`). On EPYC it was 1.0% *slower* at 1T, a sign flip across machines.

## The two placebos against head

| build | resized against head | same start mod 64 as head | mod 4096 |
|---|---|--:|--:|
| claim's placebo (`black_box(fn ptr)` at each dispatch) | `finish`, `parallel::finish_block`, `rle::unrle_in_place` (the `black_box` adds code where the dispatch inlines), `rle::unrle_avx2` (+11 B) | 159/326 | 0/326 |
| `#[used] static` holding both new fn pointers | `rle::unrle_avx2` only (+11 B) | 89/329 | 0/329 |

Both are built from head with base's `unrle_avx2` and `find_runs_avx2` appended as `*_old` before `#[cfg(test)]` and dispatched to. In the claim's placebo, most Column hot functions match head mod 64 (`mtf_checkpoints_avx2`, `bwt::build`, both `room_segments`, both `crc`, `decode_runs`). These do not: `bwt::walk_back` (head 32, placebo 0), `runs::cuts` (32 → 0), `runs::fill` (16 → 48), `SegScratch::assemble_reversed_with` (48 → 16) and `unrle_in_place` (48 → 16, resized). The `#[used]` variant keeps the callers identical but moves twice as much code. Neither matches head at page level.

## What follows for the frozen stop test

- **"Placebo slower beyond noise → layout"** stays sound: the new kernels never run in it.
- **"Placebo clean → the mechanism's; STOP the head as shipped"** is not sound. Half the functions sit at alignments head never had, including part of the Column walk. A clean placebo is as consistent with "head drew a bad layout" as with "the new kernels cost `random` 2.6%".
- **A discriminator with layout held fixed by construction:** one binary, two arms. Put both kernel pairs in the head build, choose between them at run time (a `Kernels` field, or a relaxed atomic read once a block, set by an `ab` arm such as `mibz2-rle-old`), and run `mibz2` against `mibz2-rle-old` in the same `ab run`. Arm against arm is then pure mechanism, since the layout is identical. Each arm against `@base` gives the layout term. The stop test is frozen before data and no data has been taken, so the holder can change the design now without relaxing C2.

## Caveats

- This VM's paths differ from CI's (`/home/runner/work/...`, and `.base-src` for base). Panic-location strings live in `.rodata`, so `.text` should not move with them, but this is not verified byte for byte against CI's binaries.
- The census shows that layout changed and the placebo does not hold it. It does not show that layout *caused* the `random` loss. No timings were taken: this VM's ±8–11% noise is too wide for a 2.6% effect.
- `src/rle.rs` belongs to the live hold `rle1-2load-random-discriminator`. Nothing here was pushed to `src/`.
