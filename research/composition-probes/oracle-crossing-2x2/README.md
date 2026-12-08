# The 83.88 ms oracle crossing: which supplied information closes the gap?

Investigation `decoder-composition--oracle-crossing-2x2` (lease `hold/decoder-composition--oracle-crossing-2x2`).
Registered 6 December 2026, **before any timing**. Diagnostic oracle screen: it changes no
production path, adoption or release gate, and an oracle crossing is not a decoder result.

## Question

The i9 ideal-parts receipt ([`frontier/model/receipt.json`](../../../frontier/model/receipt.json),
pin `3d91c2f5`, Wikidata x4, unpinned 10T/8W) gives 170.05 ms all real and 108.71 ms with
ideal scanning and construction together (`SC`). In that arm all 932 Open blocks still run the
shipped four-lane walk. 83.88 ms is 10 GB/s for the 838,800,784 decoded bytes.

Holding scanning and construction ideal on the shipped anchors, cross two supplied quantities:

| arm | supplied to the timed four-lane walk |
|---|---|
| `SC` | nothing: the shipped `lanes::walk` (the unchanged joint arm; **control**) |
| `SCv` | nothing: the probe's own copy of the shipped walk (**vendoring control**) |
| `SCa` | (a) each segment's code IDs in traversal order **and the segment order** (relabelled before timing: the arm recovers the cycle's segment order from the precomputed offsets; code IDs alone are not tested) |
| `SCb` | (b) each segment's exact final pre-RLE1 destination span |
| `SCab` | (c) both |
| `SCM` | nothing, with ideal MTF/RLE2 on top of ideal S and C (**competing explanation**) |
| `real-default` | the default-feature decoder, nothing ideal (regime context only) |

**Which arm crosses 83.88 ms?** A crossing shows what information suffices. Only a paid
constructor that reproduces the crossing would establish a decoder result.

## Prior attempts (searched by operation, not name)

- **Ideal-parts screen** (`research/ideal-screen/`, `bench-ideal-screen`, receipt above): the
  harness, oracles and child discipline reused here; it measured `SC` but supplied nothing to
  the walk.
- **`construction-oracle-lanes-replay`** (#1943): makes `C` replay feed the real four-lane walk
  from recorded built structures; this probe adds the supplied information to that store.
- **Assembly removal without supplied spans**: `lanes-disjoint-slabs-build`,
  `lanes-zero-stitch-l6a-build`, the cycle-tape direct-to-out emitter
  (`cycle-tape-emitter-i9`, crossover only at 12-20 threads) and the bounded-slab K=6/8 and
  prefetch stops (`frontier/dead-ends.tsv`) all *paid* to discover where a segment's bytes
  land or which code follows. None supplied the destination spans or the code order as an
  oracle with S and C ideal, so none says whether that information would buy the remaining
  ~25 ms. That is the change, and why it matters: it prices the information before anyone
  pays for a constructor that would produce it.
- **Information-retention audit** (Dot's lead, same programme): asks whether any paid stage
  already holds this information. Complementary; not acquired here.

## Implementation (feature `ideal-crossing`, research only)

- `src/ideal/crossing.rs`: the arm switch and counters.
- `src/open/lanes/crossing.rs`: `trace` derives, from a block's recorded built structures
  (during `construction`'s untimed `Record` pass, once per distinct block, shared with the
  construction store's deduplication), each of the 16 anchor segments' code IDs, the marked
  row's cycle of segments and each segment's exact `[start, start + len)` in the block's
  pre-RLE1 bytes. `walk` then runs one of:
  - `SCv`: the shipped walk copied (4 lanes in step, 4 KiB slabs, tails, chunk permutation and
    backward shift), reading forward links;
  - `SCa`: the same slab walk and assembly, each lane reading its segment's supplied codes
    sequentially instead of loading forward links (the segment succession that comes with the
    traversal order replaces the reached-row trace);
  - `SCb`: forward links chased as shipped, but each lane writes straight into its supplied
    span in the block buffer: no slabs, tails, permutation or shift; off-cycle segments
    (periodic blocks) are not walked;
  - `SCab`: supplied codes written straight into supplied spans.
- Every arm, including those that read no forward links, pays the shipped replay's edge
  scratch copy (m x 4 B per four-lane block; it exists because the shipped walk tags anchors
  in place), so the arms differ only in the information given to the walk, not in that
  artefact. Its time is reported (`median_replay_edge_copy_ns`).
- Direct arms write in safe code (`#![forbid(unsafe_code)]`), so where the recycled block
  buffer is shorter than the cycle they zero-fill it inside the timed walk (counted:
  `grown_bytes`, `grow_ns`; about 19 MB of 838 MB on Wikidata x4 in the VM exactness run).
  In the real decoder `construct_capped` sizes this buffer, so this charge is conservative.
  They also reserve room for the whole block before writing, as the shipped walk does, so a
  periodic block's repeat does not reallocate.
- The supplied-information store (about 106 MB on Wikidata x4) is resident in every arm,
  `SC` included, so this run's `SC` is not byte-for-byte the receipt's `SC` process.
- Every arm writes exactly the shipped block or falls back to the shipped bounded walk
  (`emit`); fallbacks are counted and VOID the attempt. Unit tests check every arm against the
  plain inverse on random, periodic (off-cycle segments) and full-size blocks, into poisoned
  and recycled-longer buffers.
- `src/main.rs`: research/ideal-screen's child, with these arms; it records S, C (with the
  supplied information), M and R in every arm, asserts libbzip2-identical output on the record,
  timed and check passes, plan invariance, ideal construction (zero real constructions,
  932 four-lane replays), and for non-shipped walks `supplied == four-lane blocks`,
  `missing == bad == 0`.

VM exactness at the registering head (2 vCPU, not evidence of time): all six oracle arms on
Wikidata x4 at 10T decode 838,800,784 bytes with SHA-256 `02949df2…3577bf`, 1,724 blocks,
932 four-lane, 932 supplied, 0 missing, 0 fallback.

## Frozen contract

- Host: i9-10900K, 10 cores / 20 CPUs unrestricted, no CPU quota, baseline codegen environment
  (no RUSTFLAGS or profile overrides); Rust 1.99.1; `--locked --release`, fat LTO, one codegen
  unit. Clean checkout at the ready pin.
- Input: Wikidata x4 (47,419,732 B, SHA-256 `0b820d14…`), loaded before the clock; output
  838,800,784 B, compared with an independent libbzip2 decode.
- Each child: one fresh process, `BzReader::parallel(data, 10)` unpinned (the shipped plan,
  8 lazy workers), record pass, then the timed full decode into a sink, then a hashed check
  pass. Timed: decoder construction, every block's (ideal) scan and construction replay, the
  arm's walk, RLE1, CRC and in-order reader delivery, identical in every arm except the walk
  (and, for `SCM`, MTF/RLE2).
- 12 complete paired rounds; each round runs all seven arms once in an order drawn from
  `random.Random(20261206 + round)`; no settle; per-child timeout 180 s. Coretemp package
  temperature is read before each child (the matched-temperature check).
- Budget: one attempt, no automatic rerun, no sample extension, no selective rejection.
  Measurement expected 6-12 minutes; cap 1,800 s, enforced (no child starts after it; the
  grid is then incomplete and the attempt VOID); whole recipe at most 45 minutes including
  the build and corpus materialisation.

## Frozen decision rule (`physical.py score`)

**VOID** if any row is missing, duplicated or failed; any output differs; the decoder plan
differs between children; any non-shipped walk lacks or abandons supplied information or C is
not ideal; the vendored control's paired geometric-mean ratio `SCv/SC` lies outside
[0.97, 1.03]; or any arm's median pre-child package temperature differs from `SC`'s by more
than 5 °C, or (outside smoke runs) any child's package temperature could not be read.

Otherwise, for each of `SCa`, `SCb`, `SCab`, `SCM`:

- **CROSSES** if its median wall is at most 83.88 ms, the upper end of the paired 95% t-interval
  of its ratio to `SC` is below 1, and at least 8 of the 12 rounds are at most 83.88 ms;
- **CROSSES-ONLY-WITH-SIZED-BUFFER** (`SCb`, `SCab` only; not a crossing) if it fails that but
  median wall minus median `grow_ns` divided by 10 (the decoder's reported, requested thread
  count; the zero-fill runs on its 8 lazy workers, so the discount is understated) is at most
  83.88 ms with the ratio interval below 1;
- **NOT-CROSSED** otherwise, reported with its share of the `SC` gap closed,
  `(SC - arm) / (SC - 83.88 ms)`.

The reading: the crossing arms among `SCa`, `SCb`, `SCab` name the information that suffices
(code order alone, spans alone, either, or only both); none crossing means neither supplied
quantity closes the gap with S and C ideal. `SCM` crossing means ideal MTF/RLE2 also suffices.
`SC`'s median against the receipt's 108.71 ms is reported (`control_shift` outside ±10%); it
does not void, since every verdict is paired against the same-run control.

## What follows

- A crossing arm opens one paid-constructor question for exactly that information (with the
  retention audit's answer on where it could come from), charged for construction, mapping,
  memory and validation.
- No crossing: the remaining gap is outside the walk's information under ideal S and C; the
  record names the closest arm and its closure share for the next composition question.
- Results return to this directory (`findings.tsv`, the scored bundle) and one delta under
  `Claim: decoder-composition--oracle-crossing-2x2`.

## Running it

Workstation: `just submit bench-oracle-crossing-2x2` at the ready pin. Local smoke (any host,
smoke corpus, not evidence): `python3 research/composition-probes/oracle-crossing-2x2/physical.py run DIR --smoke`.
The probe's `Cargo.lock` pins the root crate's version; refresh it at the ready pin if master's
version moved (as for `research/ideal-screen`).
Tests: `cargo test --release --lib --features ideal-crossing crossing` and
`python3 -m pytest research/composition-probes/oracle-crossing-2x2/test_physical.py`.

## Readback (attempt `20261206T231241Z-8133626c253d`)

i9-10900K at pin `8133626c`, 12 complete rounds in 257 s (no cap), bundle
`oracle-crossing-2x2/run-20261206T231245Z.tar.gz` on `evidence` (commit `1cac106f`, SHA-256
`f670248f…7b615`), scored `score-20261206T231241Z-8133626c253d.json`. **VALID**: libbzip2-identical
output everywhere, 932/932 four-lane blocks supplied with no fallback, `SCv/SC` 1.0044 [0.991, 1.018],
package temperatures 49.5–50.5 °C. `SC` 107.50 ms, 0.989× the receipt's 108.71 ms.

| arm | median ms | ratio to SC [95%] | gap closed | summed walk ms | verdict |
|---|--:|--:|--:|--:|---|
| `SC` | 107.50 | 1 | 0 | 517.7 | control |
| `SCv` | 107.05 | 1.004 [0.991, 1.018] | 0.02 | 514.8 | in band |
| `SCa` codes and segment order | 96.12 | 0.897 [0.881, 0.915] | 0.48 | 389.9 | NOT-CROSSED |
| `SCb` destination spans | 104.32 | 0.974 [0.962, 0.987] | 0.14 | 455.4 | NOT-CROSSED |
| `SCab` both | 102.76 | 0.970 [0.895, 1.052] | 0.20 | 325.9 | NOT-CROSSED |
| `SCM` ideal MTF/RLE2 | 89.21 | 0.846 [0.821, 0.871] | 0.77 | 539.1 | NOT-CROSSED |
| `real-default` | 165.55 | 1.556 | — | — | context |

**Reading (frozen rule):** no supplied quantity crosses 83.88 ms under ideal scanning and
construction, and ideal MTF/RLE2 does not either. Code IDs alone were not tested.

What the numbers add, as observations rather than verdicts:
- The walk's dependent link loads are the larger walk-side lever: giving codes and segment order
  removes about 128 ms of summed walk time (25%) and 11.4 ms of wall, about half the gap.
- Removing the whole stitch (exact spans for free, no slabs, tails, permutation or shift) is
  worth only 2.6% (2.8 ms); the zero-fill it pays is 0.6 ms of wall. This bounds what any paid
  assembly removing the stitch (for instance M2 of `adaptive-limit-slab-stitch-open`) can buy
  at this cell with S and C ideal, unless it also changes RLE1/CRC.
- Both together are not additive: `SCab` has the least walk time (326 ms) but a worse and far
  noisier wall than `SCa` (max 125.9 ms). Four lanes writing straight into four distant
  regions of the block, in place of L1-resident slabs, appears to move cost downstream; this is
  a hypothesis for the counters, not a measured mechanism.
- Ideal MTF/RLE2 is the stronger single explanation (77% of the gap) but also falls short.
  Naively adding the `SCa` and `SCM` savings gives 77.8 ms; whether they compose is the
  smallest distinct next question (`SCM` + codes and segment order), and a crossing there
  would still be an oracle result only.

## Where the code is

This directory on master holds the frozen registration and the result. The research feature
`ideal-crossing` (`src/ideal/crossing.rs`, `src/open/lanes/crossing.rs` and its cfg-gated hooks),
the arm child, runner, scorer and tests ran at `8133626c` on branch `research/oracle-crossing-2x2`
(PR #2611, last head `2f7e3645`), with the bundle on the evidence branch. They are not merged:
master has since restructured `src/open`, the result is read, and the composition follow-ups are
stacked on that branch. They stay there unchanged. PR #2611 is superseded by this record.
