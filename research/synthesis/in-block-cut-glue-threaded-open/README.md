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

- The protocol was committed at `05805828` before the probe existed. The probe compiled at the
  second attempt (a closure lifetime, fixed by a named `Shared` struct); no arm, rule or
  parameter changed. The guard and wikidata exactness checks were widened before any timing to
  every block, not only Open-admitted ones (the reference output is the shipped inverse for
  every block).
- `exact`: all 431 wikidata blocks × `W ∈ {1,2,4}` equal the shipped output byte for byte (702
  threaded takes; the rest are blocks with `m < 4S` or a wide table, which take the reference
  emitter); 48 guard checks (text, runs, records, random, onebyte) pass, 12 by the reference
  fallback ([data/exact.txt](data/exact.txt)).
- `dev` (16 train blocks, [data/dev.tsv](data/dev.tsv)) and a phase diagnostic on four of them
  ([data/diag.txt](data/diag.txt)), then `confirm` (116 held-out blocks, one run,
  [data/confirm.tsv](data/confirm.tsv)). The binary digest is in [data/pin.txt](data/pin.txt).
  Its first line names the protocol commit the binary was built on. The source of that binary
  was committed unchanged at `c0df2c1e`.
- After all measurements, `ef21b76f` applied `rustfmt` to `src/main.rs` (layout only) and told
  `cargo-machete` that `bzip2` is used by the path-included `corpora.rs`. The measured binaries
  are the ones whose digests are in `data/pin*.txt`.

## Results

### 1. Frozen verdict: POOL-GATED

Held-out medians over 116 blocks (µs; one thread unless stated):

| scan | MTF/RLE2 | Open invert (construct + emit) | RLE1 + CRC | one-block decode `D` | `A0` emission |
|---:|---:|---:|---:|---:|---:|
| 166.3 | 111.1 | 942.4 | 101.7 | 1314.5 | 542.7 (0.397 of `D`) |

| `W` | `T_W` | `A0/T_W` | `SPAWN_W` | `f = median(Δ_W/D)` | `f′` (spawn removed) |
|---:|---:|---:|---:|---:|---:|
| 1 | 598.8 | 0.864 | 0.1 | −6.2% | −6.2% |
| 2 | 564.3 | 0.957 | 62.8 | −1.9% | +2.8% |
| 4 | 512.5 | 1.101 | 131.8 | **+3.7%** | **+13.1%** |

`f = 3.7% < 10% ≤ f′ = 13.1%`: under the frozen rule the gain exists only without the per-block
spawn, and the follow-up must first price the pool's wake on the same cell. `T_4` beat `A0` on 85
of 116 blocks.

### 2. Where the time goes (diagnostic, four train blocks)

- Staging costs about 6–10% at one thread (`T_1` against `A0`): the extra copy of every byte
  from the lane buffers to its offset (about 30 µs) and zeroing the output (about 15 µs).
- At four threads the walk phase takes about 170–190 µs per thread, against 380–470 µs on one: a
  2.3–2.6× speedup, not 4×, because three of the cores read the construction's tables (about 2
  MB of edges and inline words) from another core's cache.
- The copy phase takes 45–80 µs per thread for a quarter of the block, since three quarters of
  what each thread copies was staged on other cores.
- The main thread starts walking 65–100 µs late, after spawning three threads. Dynamic dealing
  absorbs the stagger (the segment counts per thread vary from 0 to 101), but the spawn sits on
  the critical path.

## Follow-up P: price the pool (frozen before its arm existed)

The verdict above sends the follow-up to the pool first. It is carried forward here, inside the
same investigation and budget, as one further frozen arm.

**Why the wake may be free.** On a single-block file the helpers can be woken when the block's
scan starts. The emission is preceded by the scan, MTF/RLE2 and Open's construction, about
1.0 ms of the 1.31 ms `D` here, so a wake (or even a spawn) of a few hundred microseconds is
hidden if it is issued at block start. What remains on the critical path is the cost of handing
the emission to threads that are already waiting.

**Arm `P_W`, `W ∈ {2, 4}`.** Per block, one `std::thread::scope` spawns `W − 1` helpers once.
Each helper owns its `n/W` slice of the output and its staging for the whole scope and spins on
an epoch. Each round, the main thread resets the segment counter, advances the epoch and runs
thread 0's part; a spin barrier separates the walk from the copy; the round ends when every
thread reports done. The round is timed from the epoch's advance to the last report. The arm runs
in the same rotation as the others (its scope is opened before the round's timed part and closed
after it, so neither spawn nor join is timed). The anchors, lanes, staging, glue and copy are
those of `T_W`. Its output is checked against the shipped output on every timed block.

**Measurement.** Held-out blocks only, one run, seven rounds, medians as before; the frozen
`A0`, `D` and `T_W` columns are re-measured in the same run (not reused) so that `P_W` is
compared within one run.

**Decision rule (frozen).** With `g = median((A0 − P_4)/D)`:

- `g ≥ 10%`: **GO** — a production follow-up for files with fewer blocks than workers: threaded
  Open emission on the decoder's persistent pool, the helpers woken at block start.
- `2% ≤ g < 10%`: **NARROW** — record, no production follow-up.
- `g < 2%`: **STOP** for single-block files on this route.

The spin is a best case for the pool's handoff (a helper that has parked pays an unpark). The
result is a VM screen; the i9 transfer stays the first step of any production follow-up.

### 3. Follow-up P result: GO (pooled handoff)

The arm `P_W` was added at `b84bf670` (after the freeze at `a76e1eef`), checked exact again on
all 431 blocks and the guards ([data/exact_p.txt](data/exact_p.txt)), developed on the 16 train
blocks ([data/dev_p.tsv](data/dev_p.tsv)) and run once on the 116 held-out blocks
([data/confirm_p.tsv](data/confirm_p.tsv); pin and binary digest in
[data/pin_p.txt](data/pin_p.txt)). The frozen columns were re-measured in the same run.

| arm | median µs | `A0/arm` | `median((A0 − arm)/D)` | blocks faster than `A0` |
|---|---:|---:|---:|---:|
| `A0` (shipped walk) | 492.0 | 1 | — | — |
| `T_4` (spawn per block) | 458.6 | 1.055 | +1.9% | — |
| `P_2` (pooled) | 471.2 | 1.055 | +1.9% | 77 / 116 |
| `P_4` (pooled) | 317.5 | 1.562 | **+13.5%** | **116 / 116** |

`D` = 1336.3 µs in this run (scan 181.2, MTF/RLE2 113.1, Open invert 928.9, RLE1+CRC 118.2).
Per block, `(A0 − P_4)/D` runs from 5.3% to 26.1% (10th–90th percentile 9.0%–18.0%).
`g = 13.5% ≥ 10%`: **GO** under the frozen rule. `P_4` includes zeroing the output (about 15 µs),
which a reused output buffer would not pay.

The run reproduces the frozen arms: `f` = +1.9% and `f′` = +12.0% at four threads (against
+3.7% and +13.1% in the frozen run), so the verdict of §1 stands.

## Placement

- **Where it pays.** On a file with fewer blocks than workers, Open's emission, about 40% of a
  one-block decode on this VM, can be cut at 256 anchors and walked by four threads. This removes
  13.5% of the block's decode (median, held out), provided the threads are already waiting when
  the emission begins. The handoff must not be a spawn: a spawn per block (`T_4`) keeps only
  1.9%. Nothing else in the identity changes. The skeleton `C(T·—)` is the `O(S)` glue every
  thread recomputes, the lanes `L(X)` are the segments, and cycles without an anchor are never
  walked.
- **Why the wake can be hidden.** The scan, MTF/RLE2 and Open's construction take about 1.0 ms
  before the emission starts. A pool's helpers woken at block start are spinning by then. This VM
  run spins for the whole timed part, so it measures that best case; the unpark is not timed.
- **What limits the speedup to 1.56× at four threads.** Three of the cores read about 2 MB of
  construction tables from another core's cache (a 2.3–2.6× walk speedup, not 4×). The copy from
  staging takes 45–80 µs per thread. A delivery that keeps output in pieces (streamed reads, the
  routine's second case) removes the copy, since each segment is already a contiguous piece in
  induced order.
- **Not shown here.** Behaviour on the i9 (ten cores, a different cache hierarchy). Whether
  helpers that were parked wake in time. The cost of the same split on 2- and 3-block files,
  where some workers are busy. Non-Open routes (`Segmented`, text blocks with high `m/n`).
  The destination cell's own STOP (#2782) is unchanged: on `B ≫ W` streams the split moves only
  span.

## Files

- `src/main.rs`: the probe (`exact`, `dev`, `confirm`, `diag`, `dev_p`, `confirm_p`), with the
  Open replica included by path. `#![forbid(unsafe_code)]`, standard library threads only.
- `data/`: raw outputs and pins.

Reproduce (about 10 s per mode on this VM, after building the corpus once):

```bash
cd research/synthesis/in-block-cut-glue-threaded-open
cargo build --release
./target/release/in-block-cut-glue-threaded-open confirm_p <windows_dir> <cache_wikidata_bz2>
```

`<windows_dir>` holds `w00.bin..w11.bin` from `origin/bench-data`
`windows/wikidata-20261019/`.
