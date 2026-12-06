# Registration: lane-parallel Huffman decoding of several bzip2 blocks in one thread

Frozen 4 December 2026, before any timing data, by investigation
`explore--simd-multiblock-huffman-lanes` (base `origin/master` `1f1083a072`).

## Source and connection

Knuth, *TAOCP* pre-fascicle 1a, §7.1.3 (inventory `spin-arb/knuth-fascicles` at `ad101d65`,
concepts `broadword-computing`, `swar`, `packing-and-unpacking`): treat a machine word as a
vector of independent small fields and advance all of them with one instruction. Here the
"fields" are whole Huffman decoders: each SIMD lane carries one bzip2 block's bit position,
table base and group countdown. The connection is the representation, not a particular Knuth
algorithm; whether it helps is the question.

## Question

Can the serial scanner's symbol decode (`A3`) run 8 independent blocks at once in one thread,
with every lane's state in YMM registers and one table lookup per lane per step, at materially
fewer cycles per symbol than the shipped single-chain `K = 3` decode? Which obstruction binds?

## Contract

- Input: `corpora/wikidata.bz2` (SHA-256 `82f65ace…`, 431 blocks), plus a text guard
  (`bzip2 -9` of this repository's `docs/` Markdown concatenated, recorded by SHA-256).
- Output: every block's MTF/RUNA/RUNB symbol sequence (`u16`, ending in EOB), compared
  symbol-for-symbol with `mibz2::stream::Scanner` on every block. Any mismatch voids the arm.
- Arms, one thread, same binary, interleaved, 11 repeats (median, min..max):
  - `P`: shipped `mibz2::stream::Scanner` over the whole input (A2 + A3 + framing).
  - `S1`: the probe's own scalar single-chain decoder, single-symbol `B = 10` root LUT with
    second-level tables for longer codes, one block at a time.
  - `V8g`: the same tables, 8 blocks in AVX2 lanes, LUT entries fetched with `vpgatherdd`.
  - `V8e`: as `V8g` with the gather emulated by scalar loads (the GDS-microcode-safe path the
    i9-10900K would need).
  Table construction is timed separately and added to the decode arms' paid total.
- Primary measure: paid ns per symbol (decode + own table build) of `V8g`/`V8e` against `P`,
  and decode-only `V8*` against `S1` (the lane gain at fixed table design).

## Decision rule (frozen)

- **Continue** (a production-shaped successor is justified) only if the better of
  `V8g`/`V8e` paid is `<= 0.80x` of `P` on wikidata and `<= 0.90x` on the text guard.
- Otherwise **scoped STOP**, naming the binding obstruction from the measured arms
  (lane gain at fixed tables `V8/S1`, gather vs emulated, long-code and refill exits).
- This VM is an Intel Xeon @ 2.10 GHz with AVX-512/GFNI (not the i9-10900K). Station `S`
  levers have transferred near 1:1 (vm-i9-transfer-ledger), but gather is the exception:
  the i9 carries Gather Data Sampling microcode. A `V8g`-only pass would therefore not count;
  the continue rule needs `V8e` or an explicit GDS-free argument.

## Budget

One session (about two hours of this VM), no workstation queue, no production source edits.
