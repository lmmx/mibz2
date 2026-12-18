# Emission from nine grammar cuts, against the shipped emission

Investigation `decoder-composition--grammar-cut-emission` (mechanism
`grammar-cut-parallel-emission`). Journal task **T6** of
[docs/journal/2026-12-08-routing-and-spelling](../../../docs/journal/2026-12-08-routing-and-spelling/README.md)
(16:52Z entry): "the wall time when ten workers emit one block from the grammar using the 9 cuts
per block, against the shipped emission".

## Closest prior work, and what changes

- **#2789** (`research/synthesis/in-block-cut-glue-threaded-open/`, merged 8 December): Open's
  own induced cycle cut at 256 anchors, dealt to four waiting helpers, each staging pre-RLE1
  bytes, then an `O(S)` glue and a parallel copy. Held out: `P_4` 317.5 µs against the shipped
  walk's 492.0 µs. RLE1 and CRC (about 110 µs) stay serial after it, and the staging copy costs
  45–80 µs per thread.
- **The 16:52Z cut bundle** (`bwt_surface_and_output_cuts/cuts`, `grammar`): nine cuts per block
  at decoded offsets `ceil(jD/10)`, each with its encoded position, row and full RLE1 entering
  state, all 2,097 exact. It priced acquisition only; it states that "output emission, the
  shipped residual-walk comparison and a ten-worker production decode are separate experiments".
  This is the first of those.
- **What is different here.** A cut that carries its decoded offset and RLE1 entering state lets
  each worker finish its piece completely: spell, undo RLE1, take the CRC register of its piece,
  and write the final bytes into their final range. No glue, no serial RLE1/CRC pass; ten
  segments, not 256. The cost is fewer, longer segments (at most one dependent chain per
  segment).

## Protocol (frozen before any timing)

### Inputs

- Corpus and construction exactly as #2789: canonical `wikidata.bz2` rebuilt from
  `origin/bench-data` `windows/wikidata-20261019/w00..w11.bin`, its 233 Open-admitted blocks, the
  replica `Open1Kernel::construct` at `LIMIT = 16` (included by path, unmodified, from
  `research/composition-probes/iterated-open-contraction/src/`). Development: blocks `0..16`.
  Verdict: the 116 held-out blocks (`117..233`) only. Blocks whose lanes do not fit or with
  `m < 4·256` are excluded (as in #2789, so the anchor arm is defined); counted.
- **Cuts (oracle, untimed).** The grammar route's cut tuples are supplied, not acquired: from the
  block's exact pre-RLE1 output a stateful RLE1 pass finds, for `j = 1..9`, the earliest encoded
  boundary whose decoded offset is at least `ceil(jD/10)`, with its decoded offset and entering
  state `(previous byte, equal-literal streak 0..4)`; one walk of Open's induced cycle from the
  mark converts its encoded position to Open's coordinates (retained row, offset into that row's
  word). This is the same tuple the bundle's grammar descent returns (row, encoded and decoded
  offset, state), expressed in the coordinates of the walk that emits. Acquisition is reported
  separately from the bundle's own timings, never folded into an arm.

### Arms (per block, one thread unless stated)

- `E0` (shipped emission): the replica's `walk_perm` (shipped `src/open/lanes.rs`: 16 anchors,
  four lanes, 4 KiB slabs), then shipped `mibz2::rle::unrle` and `mibz2::crc::crc32` into a reused
  decoded `Vec`.
- `Q4` (#2789's best arm, then serial RLE1/CRC): #2789's `walk_pooled` at four threads (copied
  verbatim), then `unrle` and `crc32` on the caller.
- `G_W`, `W ∈ {1, 2, 4}` (grammar cuts): ten segments, segment `s` on thread `s mod W`; a thread
  walks its segments as interleaved lanes, each lane spelling into its own staging buffer until it
  has exactly its segment's encoded length. Then per segment: a stateful scalar head until the
  RLE1 parse is resynchronised, shipped `unrle` for the rest into a reused piece buffer, the CRC
  register of the piece by shipped `crc::update_with(0, ·)`, and a copy of the piece into its
  range of the reused contiguous output. Helpers are already spinning (as #2789's `P_W`): the
  timed part runs from the epoch's advance to the last thread's report, plus the caller's
  combination of the ten CRC registers (`x^{8L}` shifts mod P).
- `S_s` (diagnostic, for the ten-worker projection): each segment alone, one lane, one thread,
  the same per-segment work as a `G` worker holding one segment.

### Measurement

Seven rounds per block, arms in rotated order, per-block medians. Every arm's decoded output and
CRC must equal shipped `unrle` of the shipped inverse and its `crc32` on every block it takes,
before timing; any mismatch voids the verdict. An exact pass over all 431 blocks and #2789's guard
corpora precedes timing.

### Decision rule (frozen)

On the held-out blocks:

- `r4 = median(E0 / G_4)`: **FASTER** if `r4 ≥ 1.10`; **SLOWER** if `r4 < 0.95`; otherwise
  **NEUTRAL**. This is the measured answer on this host.
- `q4 = median(Q4 / G_4)`: **BEATS-ANCHOR-GLUE** if `q4 ≥ 1.05`; **LOSES** if `q4 ≤ 0.95`;
  otherwise **TIES**.
- **Ten workers.** This VM has four vCPUs, so ten workers cannot be measured here. The projection
  `P10 = max_s S_s + combine` (every segment on its own idle core, no cross-core penalty) is
  reported with `median(E0 / P10)`, as an upper bound and with no verdict. The measured ten-worker
  cell is the follow-up's i9 step.
- **Net of acquisition.** The arm's saving `E0 − G_W` is set against the bundle's per-block
  acquisition costs (another host; cited, not measured here). No net verdict is drawn across
  hosts.

### Budget and standing

At most two hours of this 4-vCPU cloud VM (Intel Xeon @ 2.30 GHz, shared host); no workstation queue entry. A screen, not acceptance
evidence. No decoder, test or workflow change.

---

## Investigation log

- The protocol was committed at `ae1c9574` before the probe existed. The probe was committed at
  `12f6caf7` (binary digest in `data/pin.txt`) and measured from that build; no arm, rule or
  parameter changed after the freeze. The synthetic check was widened before any timing (texts
  RLE1-encoded from random runs of length 1–300 over alphabets of 1, 2, 3 and 5 bytes) so that
  cuts falling between a run's four literals and its count are exercised: none occur on the
  wikidata cuts.
- `exact` ([data/exact.txt](data/exact.txt)): 916 synthetic two-piece splits (158 of them with a
  pending count at the cut); all 236 wikidata blocks whose lanes fit (the 233 Open-admitted
  blocks and 3 more) at `W = 1, 2, 4` and the one-lane spans, byte for byte and CRC; 12 guard
  blocks (text, runs, records, random, onebyte). The other 195 blocks have no Open lanes, so no
  arm here applies.
- `dev` (16 train blocks, [data/dev.tsv](data/dev.tsv)), then `confirm` (116 held-out blocks,
  one run, [data/confirm.tsv](data/confirm.tsv)).
- Post-freeze addendum (not part of the rule): the 16:52Z bundle's own acquisition programs
  (`cuts/scalar.cpp`, `cuts/full.cpp`, unmodified, `g++ 13.3 -O3`) were run on this VM on the same
  twelve windows, so that acquisition and emission are priced on one host
  ([data/acquisition_scalar_vm.csv](data/acquisition_scalar_vm.csv),
  [data/acquisition_full_vm.csv](data/acquisition_full_vm.csv)).

## Results

### 1. Frozen verdict: FASTER; BEATS-ANCHOR-GLUE

Held-out medians over 116 blocks (µs), none skipped:

| arm | median µs | `E0 / arm` | blocks faster than `E0` |
|---|---:|---:|---:|
| `E0` shipped emission (walk, RLE1, CRC; one thread) | 489.2 | 1 | — |
| `Q4` #2789's `P_4`, then RLE1 and CRC | 476.5 | 1.080 | — |
| `G_1` ten segments, one thread | 688.3 | 0.703 | 0 / 116 |
| `G_2` | 413.2 | 1.264 | 108 / 116 |
| `G_4` | **331.9** | **1.652** | 109 / 116 |
| `P10` projection: slowest lone segment + combine | 132.5 | 3.625 | — |

- `r4 = median(E0/G_4) = 1.652 ≥ 1.10`: **FASTER** (10th–90th percentile 1.16–2.03). The median
  saving is 202 µs per block.
- `q4 = median(Q4/G_4) = 1.486 ≥ 1.05`: **BEATS-ANCHOR-GLUE**; `G_4` is faster than `Q4` on 111
  of 116 blocks, by a median 154 µs.
- **Ten workers (projection, no verdict).** With every segment on its own idle core and no
  cross-core penalty, the slowest segment plus the CRC combine takes 132.5 µs, 3.63× under `E0`.
  It is an upper bound: #2789 measured only 2.3–2.6× from four cores walking one block's tables,
  because the other cores read them from the constructing core's cache.

### 2. What the arms say

- **The work per byte is higher, and it parallelises cleanly.** `G_1` does the same work as the
  ten workers on one thread and is 1.41× slower than `E0`: a generic lane loop instead of the
  shipped four-lane specialisation, a staging pass, a per-piece copy and a stateful RLE1 head.
  The ten one-lane spans summed are 1.31× `G_1`: one dependent chain per segment loses the
  interleaving. At four threads the gain over `G_1` is 2.07×, close to the three-segment critical
  path (segments are dealt 3, 3, 2, 2).
- **Against #2789.** `Q4` walks faster than `G_4` (four lanes on each of four threads), but it
  then glues, copies, and runs RLE1 and CRC serially (about 110 µs). The cuts' decoded offsets and
  entering states remove all of that, which is the difference.

### 3. Net of acquisition (post-freeze addendum, same VM)

The bundle's programs on this VM, mean per block over the 233 blocks (median of five repeats):

| stage (bundle, single thread) | per block |
|---|---:|
| sparse acquisition of RLE1 counts and band labels | 1.005 ms |
| scalar annotation of the bare grammar | 1.054 ms |
| nine-cut query | 0.015 ms |
| **marginal acquisition given Open's grammar** | **2.07 ms** |
| from run records: acquisition / induction with sums / query | 0.809 / 2.622 / 0.016 ms |

Against a saving of 0.20 ms at four workers, or at most 0.35 ms at ten, acquiring the cuts by the
scalar grammar route costs about 10× (four workers) or 6× (ten, projected) what the cuts save.
**As a one-block decode route, emission from scalar-grammar cuts loses about 1.7–1.9 ms per
block on this host.** The emission is not the obstacle; acquisition is. To break even at four
workers, the nine tuples would have to cost under about 0.2 ms per block on top of Open's
construction, a tenth of the bundle's price, or come out of the construction itself.

## Placement

- **Answer to T6.** On this 4-vCPU host, emitting one block's final bytes from nine cuts takes
  331.9 µs on four waiting workers against 489.2 µs shipped (1.65×), and at most 132.5 µs
  (3.63×) on ten idle cores by projection; the measured ten-worker cell needs the i9. Both are
  emission only: the cuts are supplied.
- **Where it applies.** Only where blocks are fewer than workers (#2789's regime). On `B ≫ W`
  streams such as Wikidata x4 (932 blocks, ten workers), #2782's STOP stands: splitting a block
  moves only span.
- **The lead it leaves.** What made `G_4` beat `Q4` is that each piece knows its decoded offset
  and RLE1 entering state, not that the cuts came from the grammar. #2774's RLE1 normal form
  composes per-segment summaries (exit state and decoded length for each entering state). Walking
  #2789's anchor segments in parallel, summarising each, taking an `O(S)` scan for entering states
  and offsets, and then finishing RLE1 and CRC in parallel straight into place would need no
  acquisition at all. It is a different method (a new investigation), not a variant of this one.
- **Not shown.** The i9 (ten cores, a different cache), parked rather than spinning helpers,
  non-Open blocks, and any end-to-end decode. The `G` arms use a generic lane loop; a specialised
  one would lower `G_1` and so every `G_W`.

## Files

- `src/main.rs`: the copied corpus, cases and #2789 arms; `src/main_t6.rs`: the cut oracle, the
  piece RLE1, the CRC combination, the arms and the modes (`synthetic`, `exact`, `dev`,
  `confirm`). `#![forbid(unsafe_code)]`, standard library threads only.
- `data/`: raw outputs, the pin and binary digest, and the bundle's acquisition timings on this VM.

Reproduce (a few seconds per mode after the corpus is built once):

```bash
cd research/composition-probes/grammar-cut-emission
cargo build --release
./target/release/grammar-cut-emission confirm <windows_dir> <cache_wikidata_bz2>
```

`<windows_dir>` holds `w00.bin..w11.bin` from `origin/bench-data` `windows/wikidata-20261019/`.
