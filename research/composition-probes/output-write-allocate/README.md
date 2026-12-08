# Where does the output path pay write-allocate? (`decoder-composition--output-write-allocate`)

7 December 2026. A census and paper pre-screen, plus one exploratory VM model. No i9 time, no
`src/` change, no queue entry. VM timings here are exploratory and decide nothing.

## Question (frozen before any data)

The i9 bandwidth calibration (`decoder-composition--i9-bandwidth-budget`, bundle
`i9-bandwidth-budget/run-20261207T025937Z`, SHA-256 `ed78f64b…b36c`, reproduced here) found
ordinary stores at 16.1 GB/s against 37.6 GB/s non-temporal at 10 threads, so writing the
838.8 MB output once costs 52 ms with ordinary stores and 22 ms without write-allocate. Its
delta left an opening: price whether the decoder's own output writes can avoid write-allocate.

Which stores on the shipped default decode's output path pay write-allocate (RFO) DRAM traffic
under the pinned Wikidata x4 10T contract (examples/ab.rs: `BzReader`, drained in 4 MiB
`read`s into a streaming hash), and what is the largest saving that non-temporal stores or a
cache-resident handoff could buy at each site?

**Decision rule (frozen):** a site is *eligible* for non-temporal stores only if its lines are
written whole and not read again before they would be evicted. A site is *credible* only if
its upper-bound saving is at least 5 ms against the i9 calibration. Prototype or register a
physical comparison only for a credible eligible site. Otherwise record a scoped STOP for that
site and say where the traffic actually comes from.

## Material

- Calibration: `research/composition-probes/i9-bandwidth-budget/` and the bundle above
  (1T: write 16.79, ntwrite 38.77, memcpy 35.42 GB/s; 10T: write 16.14, ntwrite 37.63,
  read 32.95 GB/s).
- Memory-controller counts: the copy-free oracle crossing cell with S and C ideal and Read
  delivery (`rle1-output-origin` arm A: 82.42 ms, DRAM 1.291 GB per decode, **reads 1.023,
  writes 0.268 GB**; `origin/research/rle1-output-origin` findings.tsv); the all-real
  shipped decode of 24 November (`math-targets/data/character-stage1/report.txt`: k = 10,
  0.1993 s, **reads 1562 MiB, writes 1233 MiB**; k = 8, 807 / 679 MiB; k = 1, 219 / 146 MiB).
- Delivery: `docs/journal/2026-11-24-algorithm-level/delivery/README.md` (ready-bytes
  high-water 6.9 MiB at 8W, 12.0–14.6 MiB at 9–10W; copy-out 34 ms at 8W, 44–78 ms at 10W),
  `docs/journal/2026-10-27-output-side.md` §5.
- Source at `42b7c1b8`: `src/parallel.rs` (`worker`, `StreamDecoder::read` copies at most one
  block per call, line 954), `src/lib.rs` (`decode_owned` runs RLE1 in place on the output
  buffer, line 738; `decode_parallel` appends each block with `extend_from_slice`, line 921),
  `src/python.rs` (`decompress` = `decode_parallel`, then `PyBytes::new` copies the whole
  output again).

## The bound

On a write-back cache every line filled from DRAM for ownership is dirtied, so it is written
back once when evicted, or is still cached at the end. Hence, for any decode,

  RFO fills from DRAM ≤ memory-controller writes + cache capacity (20 MiB L3 + 10 × 256 KiB L2
  ≈ 23 MB on the i9).

Non-temporal stores remove at most the RFO fill, never the write-back. So the most any store
change can save is that many DRAM reads, and only for lines not read again before eviction.

## Census of the output path (shipped default, pinned Read contract)

| site | bytes stored per x4 decode | read back by | when | RFO from DRAM? | NT-eligible |
|---|---:|---|---|---|---|
| scanner symbols, MTF `ll`, kernel scratch (edges, spelling, T-vector on fallback) | several × output | the same block's next stage | at once | yes, when the recycled per-worker set has been evicted | **no**: read back at once, randomly for the walk's tables |
| walk output into the recycled `out` buffer | ≈ output | in-place RLE1 + CRC | at once | yes, same cause | **no** |
| in-place RLE1 writes | 838.8 MB | CRC (fused), then the reader | at once / after ready→taken | **no**: it rewrites lines it has just read | no saving to buy |
| reader copy into the caller's 4 MiB buffer | 838.8 MB | the caller's hash | at once | no: ≤ one block (≤ 0.96 MB) lands at the front of a reused buffer each call, so the lines are L2/L3-resident | **no** |

No site is eligible under the pinned contract. The stores that miss to DRAM are the recycled
per-worker buffers, and each is read back within its block. The stores that are read back late
(the ready block, read by the reader after the handoff) rewrite lines RLE1 has just touched, so
they have no RFO to remove. Making them non-temporal would only force the reader's copy to read
all 838.8 MB from DRAM.

**Upper bounds against the calibration:**
- Copy-free crossing cell (S, C ideal): RFO ≤ 0.268 + 0.023 ≈ 0.29 GB, i.e. ≤ 8.9 ms of
  10T streaming-read time, and only if the decode were read-bandwidth-bound. It ran at
  1.291 GB / 82.42 ms = 15.7 GB/s, 48% of the 32.95 GB/s streaming rate, so the realised
  share would be smaller still. There is no eligible site to spend it on.
- All-real decode (24 November pin): RFO ≤ 1233 MiB + 23 MB ≈ 1.32 GB (≤ 40 ms of streaming
  read time). This is the larger figure, but it belongs to scratch that is read back at once. The
  remedy is to keep the recycled working set inside L3, not to change how it is stored.
  The VM occupancy trace at 10 threads (`data/occupancy-vm-10t.txt`) shows the scale. Worker
  buffers average 1.41 MB each (14 MB for ten), ready-not-taken blocks average 5.2 MB with a
  16.2 MB maximum, and the scanner window holds up to 6.3 MB. That is about 27 MB before the
  open kernel's own tables, against a 20 MiB L3. The split between reads that are RFOs and
  reads that are genuine is **unknown**: no `OFFCORE_REQUESTS.DEMAND_RFO` or equivalent counter
  has been read on the i9.

**Verdict for the pinned contract: STOP for non-temporal output stores.** No site is both
eligible and credible. The calibration's 52 → 22 ms describes writing 838.8 MB into fresh
memory, and the pinned contract never does that.

## Where the calibration does apply: whole-output delivery

`decode_parallel` (and therefore Python `mibz2.decompress`, which then copies the whole output
again into `PyBytes`) appends every block to one fresh contiguous `Vec` on the reader thread.
Those lines are written once and not read before the call returns. That makes them eligible
and fresh, so every line is an RFO plus a page fault. The calibration's single-thread figures
put the store part alone at 838.8 MB / 16.79 GB/s ≈ 50 ms ordinary against ≈ 21.6 ms
non-temporal, a credible ≈ 28 ms site **outside the pinned contract**. The 879 KiB block copies
are below glibc's non-temporal threshold, so `extend_from_slice` stores ordinarily.

Exploratory VM model (`append.c`; 838.8 MB from 900 kB blocks of one hot source; 7 rounds,
arm order rotated; Xeon 2.1 GHz VM, 260 MiB L3, glibc 2.39, THP `madvise`; medians [min..max]):

| destination | memcpy (as `extend_from_slice`) | non-temporal 64-byte stores |
|---|---:|---:|
| fresh pages | 374.5 [352.0..442.2] ms | 502.8 [494.4..552.4] ms |
| prefaulted before timing | 121.2 [110.1..150.1] ms | 60.9 [56.1..77.6] ms (paired 0.497) |
| fresh, `MADV_HUGEPAGE` | 247.6 [221.8..286.5] ms | 248.1 [231.6..323.4] ms |

On this VM the first-touch page faults dominate whole-output assembly: about 250 ms of the
375 ms. Non-temporal stores help only once the pages exist, where they halve the copy, and
they hurt when every 64-byte stream also takes the fault. Virtualised fault costs are inflated,
so the i9 split is **unknown**. The ordering of levers is still clear: first the fault (a reused
or pre-sized, prefaulted output, or huge pages for the whole-output API), then non-temporal
appends.

## What this changes, and what it does not

- Decoder-composition lead 7's write budget: the 52 ms ordinary-store floor is a fresh-memory
  figure. Under the pinned Read contract the output's own stores do not reach DRAM as
  write-allocate traffic. The memory-controller writes come from the recycled working set
  exceeding L3, which bears on the existing footprint lines (`delivery-l3-working-set`, the
  packed/L2-tiled compositions), not on non-temporal stores.
- Open question for the workstation, not registered here: split the all-real decode's DRAM
  reads into RFO and demand reads with an RFO counter at 8 and 10 workers, at the current
  default (A6a V2 output stage). The bound above is all that is known until then.
- Outside the primary contract, the whole-output APIs (`decode_parallel`, Python `decompress`)
  have a credible fault-then-RFO site. A change there touches `src/lib.rs` and new `unsafe`
  (B5), and would need its own claim and an i9 comparison of `decode_parallel` wall. The
  Python double copy is already the owner decision `python-zero-extra-copy`.

## Files

- `append.c`: the VM model (C, no Rust `unsafe`); `data/append-vm.tsv` its rows.
- `data/occupancy-vm-10t.txt`: `occupancy corpora/wikidata.bz2 --threads 10 --rounds 1`
  (trace build at `42b7c1b8`, the pinned corpus, SHA-256 `82f65ace…9915`).
- `data/env.txt`, `data/SHA256SUMS`; `findings.tsv`.
