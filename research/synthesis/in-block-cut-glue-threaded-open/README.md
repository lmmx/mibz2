# Threaded cut and glue on Open's retained map, for blocks fewer than workers

Investigation `grothendieckian-synthesis--in-block-cut-glue-threaded-open` (mechanism
`threaded-open-emission-single-block`). It reopens the computational side that
`research/synthesis/in-block-cut-glue-species/` (#2782, at `3d7edebb`) closed on the
destination cell and left open "where blocks are fewer than workers (single-block or small files)
or delivery keeps output in pieces". It draws on that identity and on the standalone Open
replica in `research/composition-probes/iterated-open-contraction/` (same pin), whose
`open1.rs`, `open2.rs` and `corpora.rs` this crate includes by path, unmodified.

## Protocol (frozen before any timing)

### 1. Question

Open already is the identity `C(X+T) = C(X) + C(T·L(X))` at two levels: its construction
eliminates thick strips so that each retained row carries the word spelled to the next retained
row (the lanes `L(X)`), and its emitter walks the induced permutation on the `m` retained rows
(the skeleton `C(T·—)`). The shipped emitter cuts that induced cycle again, at 16 anchors, and
walks four segments at once on one thread, staging 4 KiB slabs and permuting them in place.

Where a file has fewer blocks than workers, the other workers are idle for the whole block. Does
running the same cut on `W` threads, with `S ≫ W` anchors dealt dynamically to the threads
(each thread running four interleaved lanes), segments staged per lane and then copied in
parallel to the prefix-sum offsets of the induced order, reduce the emission wall against the
shipped single-thread four-lane walk, and by how much of a one-block decode?

### 2. Inputs (pinned)

- Corpus: the canonical `wikidata.bz2` (SHA-256 `82f65ace…9915`, `bench/wikidata.json`),
  rebuilt from `origin/bench-data` `windows/wikidata-20261019/w00..w11.bin` by the replica's
  `load_or_build_wikidata_bz2`; its 233 Open-admitted blocks. Development uses blocks
  `0..16` of the first 117 (the replica's train half); the verdict uses the 116 held-out blocks
  only.
- Construction: the replica's `Open1Kernel::construct` at `LIMIT = 16` (its stage-0 exactness
  against shipped `OpenCells` holds on all 431 blocks).
- Reference emitter: the replica's `walk_perm` (shipped `src/open/lanes.rs`: 16 anchors, four
  lanes, 4 KiB slabs).
- Stage reference for a one-block decode, per block, single thread: `mibz2::runs::front`
  (Huffman, MTF, RLE2), shipped `mibz2::bwt::OpenCells::invert_runs` (construction and
  emission), `mibz2::rle::unrle` plus `mibz2::crc::crc32` (RLE1 and CRC).

### 3. Arms (per block)

- `A0`: `walk_perm`, one thread.
- `T_W`, `W ∈ {1, 2, 4}`: `S = 256` anchors at `mark + ⌊k·m/S⌋ (mod m)`, tagged in bit 31 as
  shipped; `W` threads (the caller and `W − 1` threads spawned in one `std::thread::scope` per
  block), each running four interleaved lanes that take segments from one atomic counter; each
  lane writes its words into its own reused staging buffer with the shipped 16-byte inline
  copy; one barrier; every thread then computes the induced order and offsets from the `S`
  segment records (`O(S)`) and copies the segments overlapping its own `n/W` slice of the
  output. Any walk past `m` steps or `n` bytes, a cycle that does not return to `mark`, or a
  total other than `n` falls back to the replica's exact reference emitter (counted).
  `T_1` prices staging and copying with no parallelism.
- `SPAWN_W`: an empty `std::thread::scope` with `W − 1` spawned threads and one barrier, to
  separate the per-block spawn cost a persistent pool (`src/coop.rs` `Pool`) would not pay.

Blocks with `m < 4·S` are not split (counted) and are excluded from the timing.

### 4. Measurement

Seven rounds per block, arms in rotated order each round; per block the median of each arm.
Every arm's output must equal the block's shipped `OpenCells` output (SHA-256) on every timed
block and on the replica's guard corpora; any mismatch voids the verdict.

`Δ_W = A0 − T_W` per block; `D = front + invert_runs + unrle + crc32` per block (one-block decode,
one thread, construction shipped). The headline is the held-out median of `Δ_W / D` at `W = 4`,
reported with and without `SPAWN_4`.

### 5. Decision rule (frozen)

On the held-out blocks, with `f = median(Δ_4 / D)` and `f′` the same with `SPAWN_4` subtracted
from `T_4`:

- `f ≥ 10%`: **GO**: register a production follow-up for the single-block route (threaded Open
  emission on a persistent pool when blocks are fewer than workers).
- `f < 10% ≤ f′`: **POOL-GATED**: record that the gain exists only on a persistent pool; the
  follow-up must first price the pool wake on the same cell.
- `2% ≤ f′ < 10%`: **NARROW**: record, no production follow-up.
- `f′ < 2%`: **STOP** for single-block files on this route.

### 6. Budget and standing

At most two hours of this 4-vCPU cloud VM (Intel Xeon 2.1 GHz, no SMT, shared host); no
workstation queue entry. The VM is noisy and has four cores, so `W = 4` uses every core; this is a
screen, not acceptance evidence, and the i9 transfer would be the follow-up's first step.

---

## Investigation log

## Results
