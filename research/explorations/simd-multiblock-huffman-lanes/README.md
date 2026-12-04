# Lane-parallel Huffman decoding of several bzip2 blocks in one thread: scoped STOP

Investigation `explore--simd-multiblock-huffman-lanes`, 4 December 2026, base `origin/master`
`1f1083a072`. Registration frozen before data: [registration.md](registration.md) (commit
`659e291069`). Probe: [probe/](probe/) (standalone Cargo project depending on this crate by
path; research only, its `unsafe` is SIMD intrinsics and never reaches production). Raw
11-repeat samples: [results/wikidata.txt](results/wikidata.txt),
[results/text-docs.txt](results/text-docs.txt).

## The connection that was tested

Knuth's broadword computing (*TAOCP* pre-fascicle 1a, §7.1.3; inventory concepts
`broadword-computing`, `swar`, `packing-and-unpacking` in `spin-arb/knuth-fascicles` at
`ad101d65`) treats a register as a vector of independent fields that one instruction advances
together. Lifted from fields of a word to lanes of an AVX2 register, each lane becomes a whole
Huffman decoder for a different bzip2 block: its 64-bit bit buffer (two YMM registers hold
eight), byte position, table base and group countdown all live in vector registers, and one
step decodes one symbol (or, in the `K` arms, up to three) for every lane. bzip2's blocks are
independent once their starts are known, so the serial scanner's one dependency chain becomes
8, 16 or 24 chains in one thread with no extra thread and no CPU moved to the workers. That is
the representation the existing two-lane scalar study (`scanner-two-lane-interleave`, deferred
P5) could not reach because two lanes already exhausted the general-purpose registers.

## What was built (all arms symbol-exact on every block)

Every arm's symbols were compared with the shipped `mibz2::stream::Scanner` on all 431 Wikidata
blocks and all 18 text blocks (`21/21` arms exact on both corpora).

| arm | design |
|---|---|
| `P` | shipped `Scanner` (A2 tables + A3 `K = 3` decode + framing), whole input |
| `S1` | the probe's scalar single chain on its own `B = 10` single-symbol `u16` tables |
| `V8` | 8 lanes, one chain, per-step EOB and group branches |
| `C1..C3` | 1-3 interleaved 8-lane chains (8-24 blocks in flight), branch-free group switch |
| `R1..R3` | rescue 1: as `C`, with vector-only chunk boundaries (state stays in registers, next table base by masked gather, EOB by OR-accumulated compare) |
| `K1..K3` | rescue 2 (distinct): `R` with the shipped decoder's packing, up to 3 symbols a lane a step (`u32` packed root plus single-symbol root for a group's last two symbols; `pdep` expansion per lane after each chunk) |

`g` arms use `vpgatherdd`/`vpgatherqq`; `e` arms emulate every gather with scalar loads, the
path a Gather Data Sampling-mitigated Comet Lake would need. This VM is an Emerald Rapids Xeon
(48 KiB L1d, 2 MiB L2, GDS not affected), so the `g` arms are its most favourable case.

## Results (11 interleaved repeats, one thread, median)

Wikidata (`corpora/wikidata.bz2`, SHA-256 `82f65ace…`, 24,979,299 symbols, 3.73 used
tables a block, 0.68% of codes longer than 10 bits):

| arm | paid ms | vs `P` | decode only ms |
|---|---:|---:|---:|
| `P` | 53.47 | 1.000 | (A3 is ~81% of S: ~43) |
| `S1` | 138.92 | 2.598 | 123.97 |
| `V8g` / `V8e` | 87.25 / 82.56 | 1.632 / 1.544 | 72.31 / 67.62 |
| `C3g` / `C3e` | 76.78 / 82.22 | 1.436 / 1.538 | 61.83 / 67.27 |
| `R2g` / `R3g` | 66.03 / 66.29 | **1.235** / 1.240 | 51.09 / 51.34 |
| `R3e` | 73.56 | 1.376 | 58.61 |
| `K1g` / `K2g` | 69.67 / 69.15 | 1.303 / 1.293 | 46.54 / **46.02** |
| `K2e` / `K3g` | 85.37 / 91.53 | 1.597 / 1.712 | 62.24 / 68.40 |

Text guard (`bzip2 -9` of this repository's `docs/**/*.md`, 15,748,271 bytes,
SHA-256 `5860a900…`, 18 blocks, 6.00 used tables a block): best `K1g` 1.273x, `R3g` 1.440x,
`R3e` 1.530x of `P` (18.85 ms).

**Frozen rule: continue only at <= 0.80x of `P` on Wikidata and <= 0.90x on text. Every arm
is >= 1.23x on Wikidata and >= 1.27x on text, and every arm's minimum exceeds `P`'s minimum.
Verdict: scoped STOP.** Even with the table build removed from the clock, the best lane decode
(`K2g`, 46.0 ms) is about the shipped A3 alone (~43 ms), on a machine with fast gathers.

## Why: where the instructions go (callgrind, one pass, Wikidata)

| | Ir / symbol | lookups / symbol | Ir / lookup |
|---|---:|---:|---:|
| shipped `decode_runs` (A3) | 11.9 | 0.48 (census: 2.08 symbols a lookup) | ~24.7 |
| `R3e` single-symbol lanes | 14.5 | 1.00 | 14.5 |
| `K2e` packed lanes | 13.0 | 0.48 | ~27 |

1. **Lanes are cheaper per lookup, but the shipped decoder does not look up per symbol.** The
   census (`CENSUS=1` mode of the probe) gives 2.08 symbols a lookup for greedy `K <= 3`
   packing inside `B = 10` bits on Wikidata (2.11 on text; 2.44 at `B = 12`, 2.60 at
   `K <= 4, B = 12`). A single-symbol lane at 14.5 Ir a lookup loses to 24.7 / 2.08 = 11.9 Ir a
   symbol.
2. **Packing gives the lanes nothing net.** Variable symbol counts per lane mean variable
   output positions: the expansion costs ~6 scalar instructions per lane-lookup (`pdep`, store,
   count, add), and the gathers, group-tail root selection and countdown arithmetic bring a
   packed lane-lookup to ~27 Ir. The per-symbol figure (13.0) stays above the shipped 11.9.
3. **More chains stop helping at 2-3.** `C1 -> C2 -> C3` and `R1 -> R2 -> R3` gain, then flatten
   or regress (`K3` regresses sharply: 24 lanes of two 4 KiB `u32` roots per table no longer fit
   L1d). The vector kernel becomes bound by its own instruction stream (gathers are multi-uop),
   not by latency, before it overtakes the shipped chain.
4. **The latency the lanes hide is already mostly hidden.** Measured on this VM, a dependent
   scalar L1 load chain costs 2.4 ns a step, an 8-lane `vpgatherdd` chain 9-11 ns and an
   emulated 8-load chain 8-9 ns (`probe/src/bin/lat.rs`). The shipped chain amortises its ~7-cycle
   lookup over 2.08 symbols and overlaps refills (#1343); lanes amortise a ~4x longer lookup over
   8 lanes but only one symbol each. The two amortisations end near the same cost.

## Transfer to the i9-10900K: worse, not better

Three properties of the target move against the lanes, so this VM result is an upper bound:
the i9 carries the GDS microcode (gather arms unavailable at speed; the emulated arms were
already slower here), its 4-wide core sends every vector insert, permute and shuffle to port 5,
and its 32 KiB L1d / 256 KiB L2 cannot hold the lanes' tables: 24 lanes x 3.73 tables x 2 KiB
`u16` roots is ~179 KiB (L2), and 16 packed lanes x 3.73 x 8 KiB is ~477 KiB (L3). No
workstation run is justified.

## What the Knuth inventory lacked, precisely

- **Broadword computing has no cost model for memory indirection.** §7.1.3's speed-ups count
  register operations; table lookup is outside its broadword chains, and MMIX has no gather.
  Huffman decoding's per-symbol work is an indexed load, and on x86 a vector of indexed loads
  is a sequence of scalar loads (or their emulation). The fascicle's central promise, `n` fields
  advanced for the price of one instruction, therefore did not apply to the operation that
  dominates the scanner. What would have mattered: a cost model in which a lane-parallel
  table lookup is charged per lane, and the latency/issue balance it implies.
- **The inventory has no table-driven prefix-code decoding.** The inventoried Huffman material
  (Vol. 1 §2.3.4.5, path length and Huffman's construction) concerns building codes; the
  quantity that decided this comparison, symbols per `B`-bit lookup as a function of the code
  length distribution (a renewal count: with mean code length 3.80 bits a Wikidata symbol, a
  10-bit window holds 2.08 whole codes under the `K <= 3` cap), appears nowhere in it.
- The Vol. 1 units are index stubs (algorithm labels and pages only), so the permutation
  material that might bear on the workers (§1.3.3) carries no mathematical content to operate on.

## What this leaves open

The scanner floor at 10 GB/s needs fewer *instructions per symbol*, not more latency hiding:
the shipped chain is near the point where its latency and issue costs meet. The census marks
the remaining lever on that axis: wider windows raise symbols a lookup (2.08 -> 2.44 at
`B = 12`), but at 16 KiB a `u32` root that is the L1d trap the two-lane study already met.
Not a new claim; recorded so the next scanner question starts from the Ir-per-symbol budget
(11.9 shipped) rather than from latency.

## Reproducing

`corpora/wikidata.bz2` was rebuilt from the `bench-data` branch's windows with
`bench/wikidata.py build` (SHA-256 checked); this VM had no `lbzip2`, so its oracle check ran
through `bzip2 -dc` instead. Then, from `probe/`: `cargo run --release -- ../../../../corpora/wikidata.bz2 11`
(`CENSUS=1` prints the packing census; `cargo run --release --bin lat` the latency chains).
