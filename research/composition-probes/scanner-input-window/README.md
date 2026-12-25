# Reading compressed input where it arrived

Claim: `scanner-adaptive-seam-composed`. Base: master at 3d04bf96, which is 0.5.37 with #3992 (designed on 37155579).

## The cost

`BzReader::parallel` reads its source in 4 MiB chunks on one thread and scans them on another.
The scanner copied every chunk onto the end of one window, and moved the window's tail down as
it went. On the i9 at ten threads the scanner sets the time of the whole call: 147.4 ms of
149.2 ms on Wikidata x4 (`docs/journal/2026-12-19-cost-planner.md`). An earlier i9 trace put
the window's upkeep at 10.4 ms (`frontier/deltas/2026-11-28-scanner-adaptive-seam-window-verdict.md`).
Together they bound the gain at about 7% of the call. That trace is from November; the upkeep
has not been traced again on the i9.

The same idea was refused in November, when eight workers were slower than the scanner and
nothing it saved could show. It did gain at nine workers, where the scanner was the limit. That
verdict stands for the decoder of the time.

## The change

- A chunk is read where the writer put it. At a chunk's end, only the bytes on either side of
  the boundary are copied, into a buffer kept for that.
- The scanner asks for a quarter more than its recent largest block (64 KiB to 1 MiB), not
  always 2 MiB, so less is copied at a boundary. A block that runs past what it was given is
  read again with at least 1 MiB.
- Up to three spent chunks are kept for the writer, not one.

It is smaller than the November prototype (`d6552b29`): one decaying peak in place of a 16-entry
history, and no new trace marks. There is no unsafe code. The short first chunk is a sibling
investigation's, `decoder-composition--input-arrival-window`.

## Exploratory timings

4-vCPU VM (Xeon, 2.1 GHz), paired rounds in alternating order, medians of ratios to master with
bootstrap 95% intervals. These chose the design and decide nothing.

In the first table the workers discard their blocks, so the scanner sets the time, as it does
on the i9.

| input | wall | scanner CPU |
|---|---|---|
| Wikidata x1 | 0.954 [0.917, 0.977] | 0.942 [0.912, 0.976] |
| 3,532 distinct Wikidata blocks, first read after the design was fixed | 0.913 [0.891, 0.964] | 0.922 [0.891, 0.952] |
| Wikidata x4 (earlier build, 512 KiB first lookahead, one spare chunk) | 0.940 [0.888, 0.996] | 0.951 [0.885, 0.993] |

With real workers at 4 threads the workers set the time, and the wall does not move:

| input | wall | scanner CPU |
|---|---|---|
| Wikidata x4 (same earlier build) | 0.995 [0.979, 1.038] | 0.961 [0.951, 0.965] |
| text | 0.971 [0.960, 1.030] | 0.946 [0.925, 0.984] |
| random | 1.008 [0.916, 1.077] | 0.954 [0.939, 0.968] |
| records | 1.014 [0.951, 1.050] | 0.948 [0.918, 0.955] |
| runs | 1.024 [0.963, 1.035] | 1.004 [0.938, 1.101] |
| pattern | 0.982 [0.961, 1.010] | 1.071 [1.035, 1.127] |
| onebyte | 0.986 [0.939, 1.034] | 1.051 [0.820, 1.167] |

The `pattern` scan is slower beyond noise, by 0.05 ms of a 30 ms call.

Keeping three spare chunks rather than one made no difference I could resolve (scanner CPU
1.006 [0.989, 1.029] on x1). The sibling investigation measured a small gain from it. Peak RSS at
4 threads, three runs each: Wikidata 63 to 68 MiB against 69 to 74, random 61 to 65 against
72 to 76, text 66 to 69 against 62 to 68.

**On #4028.** That PR gives two and three threads a faster decoder, so the comparison was repeated
with it in both builds (same VM, `ab`, paired rounds, 95% t intervals on the logarithms of the wall
ratios). Two threads leaned slow in the first 16 rounds (x4 1.035 [0.983, 1.091]), so it was run
again for 60; both are kept.

| threads | rounds | Wikidata x1 | Wikidata x4 |
|---|---|---|---|
| 2 | 16 | 1.020 [0.978, 1.063] | 1.035 [0.983, 1.091] |
| 2 | 60 | 0.990 [0.964, 1.017] | 0.988 [0.963, 1.013] |
| 3 | 16 | 0.996 [0.960, 1.034] | 0.979 [0.957, 1.002] |
| 4 | 16 | 0.974 [0.953, 0.995] | 0.992 [0.971, 1.014] |

The harness is `vm/`: `instrument.py` adds the scanner's thread clock and the discarding workers
to a copy of each tree, `main.rs` reads a file to its end, `paired.py` pairs the runs.

## Checks

- The full test suite and clippy pass. Two tests are new: the window's views against the input
  over random chunk and view sizes, and whole decodes and errors across chunk boundaries.
- The 3,532 distinct blocks decode to their registered SHA-256 (2.67 GB); six generated corpora
  decode as `bzip2` decodes them.
- 150 damaged files, cut, bit-flipped or padded, mostly within 300 kB of a chunk boundary, give
  the same bytes and then the same error as the base (`damaged.py`, which says how to rebuild it).
- The independent review compared 333 random inputs. One visible difference is meant: when the
  source itself fails part-way, `BzReader::new` delivers more correct blocks before that same
  error, because it asks for less input ahead.

## i9 registration (frozen before any i9 data)

`bench-scanner-input-window-i9`: `BzReader::parallel` over a file, this change against the base,
16 paired rounds, in two batches of eight, of Wikidata x4 and x1, text and random at 1, 2, 4, 8,
10, 12, 16 and 20 threads. Those are release-scaling's thread counts and its placement
(`--spread`: one CPU a core where there are cores enough). One thread is `BzReader::new`, which
shares the scanner's lookahead but not the window. One condition differs: release-scaling holds a
spinner through each run at 10 threads or fewer, and this plan spins the CPUs for 100 ms before
each run instead. `score.py` holds the rule and reads the archived `batch-NNNN.json` files;
`registered.sha256` pins it and the runner.

An independent review before any i9 data widened the grid from 4, 8, 10 and 20 threads, and had
the scorer read the archived form and refuse repeated, unregistered or non-finite runs. The
thresholds did not change.

Before any i9 data the pair moved four times: from 37155579 to fbc95900, because #4028 changed the
default decoder at two and three threads; to 6ea9d4e0, because #4046 runs 7 workers instead of 8 at
12 unpinned threads; to 24c75b11, because #4052 runs 6 workers with a window of 24 at 10 threads pinned
one a core; and to 3d04bf96, because the branch needed a master with #3992, which changes how blocks
that use all 256 byte values are decoded. The change to `src/` is otherwise the same. The thread
counts and thresholds stay.

**ADMIT** needs a Wikidata cell faster beyond noise at 8 or more threads, no Wikidata cell slower
beyond noise, no `text` cell slower beyond noise by more than 1.5%, no `random` cell more than 5%
slower, and no cell's peak RSS up by more than 10%. Any one of ten cells can supply the gain, so
the scorer counts those that do. In the reviewer's simulations of the smaller grid, with no real
change and 1.5% noise, 34 of 300 still said ADMIT: read a single marginal cell with care.

**What ADMIT covers.** The current scanner only. No arm runs #3923's whole-block pool, so ADMIT
says nothing about it. The four combinations of scanner or pool, each with and without this
change, get their own rule before their own data, at the 8, 10 and 20 threads where that pool was
admitted (`../scanner-window-composition/i9/README.md`).

**Predictions.** Wikidata x4 at 10 threads 0.94 to 0.98, x1 less sure because its fixed costs are
a larger share; level at 4 threads, where the workers set the time; peak RSS 0.88 to 1.0.

If the whole-block pool of #3923 becomes the default where it wins, the in-place window no longer
runs there, because the pool has its own feeder. The new lookahead still does: the pool calls
`Scanner::next_compact` for a block it does not hold whole.

## i9 result, 25 December 2026: STOP

The run at f6ae4608 is complete and valid: 16 rounds, both bundles' SHA-256 checked, `score.py` rerun
offline. Window over copied, wall time:

| threads | Wikidata x4 | Wikidata x1 | text | random |
|---|---|---|---|---|
| 1 | 0.995 [0.991, 0.999] | 0.995 [0.993, 0.997] | 1.000 [0.997, 1.002] | 1.004 [0.992, 1.015] |
| 2 | 0.987 [0.979, 0.995] | 0.992 [0.980, 1.004] | **1.096 [1.013, 1.186]** | 0.973 [0.932, 1.015] |
| 4 | 0.973 [0.963, 0.983] | 0.975 [0.960, 0.990] | 1.009 [0.982, 1.037] | 0.993 [0.981, 1.006] |
| 8 | 0.947 [0.943, 0.951] | 0.957 [0.948, 0.966] | 1.013 [0.989, 1.038] | 0.994 [0.978, 1.010] |
| 10 | 0.945 [0.942, 0.948] | 0.956 [0.951, 0.962] | 1.004 [0.984, 1.025] | 0.997 [0.984, 1.011] |
| 12 | 0.935 [0.912, 0.959] | 0.960 [0.955, 0.965] | 1.000 [0.980, 1.020] | 0.990 [0.972, 1.008] |
| 16 | 0.926 [0.907, 0.946] | 0.946 [0.925, 0.968] | 1.001 [0.977, 1.025] | 0.998 [0.981, 1.016] |
| 20 | 0.958 [0.920, 0.997] | 0.955 [0.902, 1.010] | 0.979 [0.953, 1.005] | 0.994 [0.980, 1.008] |

Text at two threads refuses it. Peak memory on Wikidata x4 is 11% to 18% lower. The prediction for x4 at
10 threads (0.94 to 0.98) held; the one for four threads (level) did not, because Wikidata gains there
too. The one re-run that the policy allows that cell is registered in
[`text-recheck/`](text-recheck/README.md).

## The re-run of text at two threads, 25 December 2026: CLEARED

640 rounds at 83eb821b on the same pair: 1.0015 [0.9878, 1.0155]. Late decodes were as common in both
builds, 234 of 640 with the change and 254 without. The STOP above stays as recorded
([delta](../../../frontier/deltas/2026-12-25-scanner-input-window-text-i9-readback.md)).

CI's paired bench at 83eb821b flags `pattern` at four threads, +5.4% (+1.3%, +9.7%), about 1 ms. The owner
accepted it for this change alone ([decisions](../../../docs/journal/decisions.md)). The i9 runs did not
include `pattern`, and neither i9 build has #3940, which changes no `src/` file that this change does.
