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

