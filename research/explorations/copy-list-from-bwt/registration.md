# Registration: Can a Block's Copy List Be Found from the BWT for < ~33 ns/copy? (6b, Rank 6)

- **Claim ID:** `explore--copy-list-from-bwt`
- **Mechanism:** `bwt-run-copy-list-discovery`
- **Base commit:** `21a7b15bc0856cf9a6d7481130f632b470e3d833`
- **Status:** Frozen before any timing.

## Question

Moonshot rank 6 ([Claude #1](../../../docs/journal/2026-12-17-moonshots/claude-moonshots.md)) observed that on Wikidata (~900 KB/block), a greedy copy list rebuilds each block from ~6,200 copies + ~57,000 literal bytes, and executing a supplied copy list runs at ~16 GB/s (0.062 ns/B) on one core. The 10 GB/s budget for discovering the copy list from the compressed BWT structure is roughly **33 ns per copy** (~205 µs/block at 6,200 copies).

Starting with the cheapest test that can rule it out:
1. What are the exact oracle copy-list counts (`copies`, `literals`) and paid execution costs (charging fresh output memory + RLE1 + CRC-32) on real Wikidata, `docs_md`, and `rust_src` blocks?
2. What is the **irreducible lower-bound cost** of discovering text-order copy coordinates (`dst_pos`, `src_pos < dst_pos`) from the BWT run structure (measuring BWT runs `r`, singleton runs `r_1`, splitting runs, run-graph `LF` build cost, and minimal retained-cycle coordinate traversal cost in `ns/oracle_copy`)?
3. How fast is a real, byte-exact, CRC-verified BWT-to-copy-list prototype (`RunCopy`: BWT runs -> phrase contraction -> cycle-order copy-list emission -> copy-list execution + RLE1 + CRC) in `ns/copy` and total `ns/B` vs shipped `mibz2` block decoding?

## Exactness & Safety Contract

- Prototype lives strictly outside `src/` under `research/explorations/copy-list-from-bwt/probe/`.
- Every decoded block must be **100% byte-exact** against `mibz2` / `bzip2`, with exact **bzip2 CRC-32** verification and malformed-input rejection.
- No CPU-name gates, no `src/` edits, no new unsafe code needed (100% safe Rust).
- All costs charged: MTF+RLE2 run extraction (or BWT run input), run-graph setup, copy-list discovery, copy-list execution, RLE1, CRC-32, and fresh output allocation.

## Corpora & Builds

- Corpora: `wikidata.bz2` (first 64 real blocks, ~57.6 MB decoded; plus full-corpus census), `docs_md.bz2` (all 28 blocks, ~25.2 MB), `rust_src.bz2` (all 34 blocks, ~30.6 MB).
- Builds: both **default** (`cargo build --release`) and **32-byte branch-aligned (`JCC-32B`, `-C llvm-args=-x86-branches-within-32B-boundaries`)**.

## Frozen Kill Rule

**STOP** (rule out rank 6 / do not register an i9 run) if, on Wikidata under the **32-byte branch-aligned (`JCC-32B`)** build (with fresh memory, setup, and CRC charged):
1. The **irreducible BWT coordinate-discovery floor** (run-graph `LF` build + minimal retained-cycle traversal over non-contractible rows needed to learn `dst_pos` and `src_pos < dst_pos`) ALONE exceeds **`33.0 ns / oracle_copy`** (or `> 205 µs/block`), **OR**
2. The exact constructive BWT-to-copy-list discovery (`RunCopy` find-only) exceeds **`33.0 ns / copy`**, **OR**
3. Total `find + execute + RLE1 + CRC` fails to beat shipped `mibz2` block decoding on both Wikidata and non-Wikidata (`docs_md`, `rust_src`).

An i9 workstation run is justified **ONLY** if an exact, byte-exact, CRC-checked BWT-to-copy-list prototype clears `<= 33.0 ns/copy` discovery AND beats shipped `mibz2` block decoding on both Wikidata and non-Wikidata in both default and `JCC-32B` builds.
