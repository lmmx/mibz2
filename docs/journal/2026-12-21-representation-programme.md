# Constructor-first inversion programme, 21 December 2026

## Entry and freeze, before the comparison

Question for explore--representation-programme, base f7e599814. Can a
constructor starting with information the worker actually has beat the
work it removes? Target 838,800,784 decoded bytes in 83.88 ms at ten
threads on the i9-10900K. The [parent readback](../../frontier/deltas/2026-12-20-retained-rank-stack-readback.md)
has 101.15 / 100.43 ms candidate medians (default / jcc32), with noise
in default. The [algebra](../../research/composition-probes/decoder-algebra/README.md)
projects 98.552 / 98.646. Neither the 94.494 FlatQ projection nor
10t_stream's 251.98 active CPU ms ×1 is the comparator. The roughly
359 / 379 / 265 active CPU ms ×4 construction / consumption and settle /
front clusters motivate the search only. Wall and summed CPU differ.

Read the December 19 whole-span map, December 20 big leaps, algebra,
backward observability, mathematical sourcing, law-aware mathematics,
bulk synthesis and the [counterexample branch](https://github.com/lmmx/mibz2/blob/7271eb73d0847b17bae19adabd93345d6aa18ff1/docs/journal/2026-12-20-decoder-counterexample-search.md),
the December 21 catalogue, floor, stage pages, atlas and dead ends.
In particular a 14.541 ms compulsory I/O estimate is no bound on the
cost of ordering. B3b requires the thin order. All proposals below keep
the order or a way to recover it. None assumes a prebuilt index,
repetition across copies, an already validated block or an output oracle.

## Inventory and first eliminations

All rows use the existing path outside Open (198 of 431 blocks, 6,358
decoded bytes). No free dispatch credit. At a compact-symbol fork a
deployment must still pay for admission or retry on a wrong prediction.
All keep stream parsing, concatenation, primary semantics, RLE1, CRC,
errors and fallback. P/I/W mean Pass 1, induction and wiring.

| Family | Entire work removed | What must be constructed online and decision |
|---|---|---|
| Atlas f1a/b, f4a and f3c | No discovery stage | Must identify equal return words after induction, relocate labels and retain references. Drop as relocation. |
| Atlas top-2/3gram, bands, direct64, flat and CSR | Could replace Open P/I/W | Finding phrase cuts, internal occurrences, marked splits and exact links from runs needs ordered context. The prebuilt atlas layouts alone supply no new constructor. Stop the layout-only variants. |
| Nested references #3813, SLP and run-length grammar | Flat word materialisation | Joins from elimination need reachable roots and resolution. Preserve the B4 memo stop (even 959 repeat roots save only 2,386 leaf visits). |
| Word contraction, optimal retained rows, LZ77 from BWT (Policriti and Prezza), #3832 | Could omit original chase or literal spelling | Runs give no text positions. Need source discovery, text order and an overlap-safe parse. W5 acquisition alone 763.5 ms CPU ×4 in the counterexample study. Stop the same parse. |
| Tunnelling (Baier) | Interior repeated paths | Equal rectangles, exits and reconstruction marks must be discovered in the unmodified L column. A tunnelled file or supplied marks change the input. Drop the premarked variant. |
| #3838 retained gap fusion | No further complete stage | Already retains thin ranks. Remaining 5.39 ms ×1 node build alone is below the paper threshold. |
| Same-table cursors, rank relabelling and speculative MTF | No complete stage | Cursor synchronisation or full rank transition from symbols remains. Preserve two-cursor STOP and the dense-rank oracle result. |
| A, affine LF on capped runs (RLBWT) | P/I/W and return-word spelling | From actual packed records and front histogram compute L starts and stable F starts, keeping byte labels. No coalescing pass. |
| Q, inverse affine directory | P/I/W and return-word spelling | Same input, count records by byte and scatter in stable order to store F start and labelled L start. |
| M, move directory (Nishimoto and Tabei) | P/I/W and return-word spelling | Add the containing source interval for every image start via a monotone merge. No constant-time claim for an unbalanced partition. |
| W, weighted wavelet matrix (Claude, Navarro and Ordóñez) | P/I/W and return-word spelling | Stable bit partitions of capped records with prefix masses, row boundaries and final bucket bases. Charge all eight levels and scratch. |
| D, dense labelled Psi | Run handoff, P/I/W and return-word spelling | Start at compact Huffman symbols. Use the real column-producing MTF/RLE2 and measured run-lanes scatter. The expanded column and histogram are never free. |

These replace the compressed chase with a different obligation to visit
rows. No consumer saving is banked. A directory is transient per block.
The point of A/Q/M is to separate the price of an affine map, choosing
the other orientation, and adding the move information.

## Frozen constructor gate

One mechanism experiment, up to 600 seconds on the workstation. Two
builds (default and jcc32), one untimed validation and warm-up, balanced
rotations of the arms. Use the SHA-256 in bench/wikidata.json, all
233 Open ids from block-costs.tsv in file order, check every represented
row against scalar stable placement, check the actual parent accepts
and reproduces retained counts. No timings from this development host.
One failure invalidates the grid. Compare summed elapsed time on one
pinned core for the same 233 blocks within each round. Require median
paired candidate/parent strictly below one in both builds, report
ranges. A/Q/M/W start after the unchanged run front and must beat
construction alone. D must beat compact front plus construction.
No credit for avoided spelling, settlement or hypothetical overlap.
A missing price is pending, never a pass. One 24-hour investigation,
no unchanged retries. Only a pass opens the consumer and overlap-aware
plan.py gate (at least 3% full decode versus retained ranks), Lean
equivalence, parity, feature and breadth work in that order. No new
unsafe code or default decoder changes.

### Count correction and primitive audit

Correction to the inventory's non-Open count. Summing block-costs.tsv by
is_open gives 8,895 pre-RLE1 rows and **8,892** decoded bytes outside
Open. 209,691,304 + 8,892 = 209,700,196. The incorrect 6,358 above
does not enter any comparison.

D's existing scatter alone costs 83.233 / 78.534 ms per 233 blocks
(run_lanes_sse2). The catalogue's wavelet_step 5.177 / 5.204 ms is
4096 queries per block on a built level. It does not price W's
construction. Neither rank512 nor an unsegmented prefix sum covers
stable record scattering. The older i9-prices.json 1t default P/I/W
medians sum to 329.571 ms ×4, with different worker features. Require
direct i9 measurements of the missing composite operations and matched
controls. Do not subtract the above prices from a wall forecast.

## Constructor evidence, before workstation timing

Base f7e599814, Rust 1.99.1, release with par-fused,worker-kernel-stack,retained-ranks.
The bench-data windows at 21f17ee6f rebuilt to 11,854,933 bytes,
82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915.
All twelve streams passed the windows tool's libbzip2, lbzip2 and
decoder comparisons. Both builds printed the same line in check mode.

    exact blocks=233 rows=209697662 records=16320934 max_records=185251

The [probe](../../research/explorations/representation-programme/probe.rs)
re-encodes the scanner's explicit EOB and wide symbols in the compact
worker format, including the 256 exceptions. Scalar MTF and scalar
stable placement supply the oracle only. The timed functions never
receive oracle L, ranks, suffix samples or text. Parent checks admission
and the recorded retained count at the cut just before try_walk_settle.
Every candidate checks each row, including labels. M also checks the
predecessor brackets. No byte-emitting consumer is built here.

| Constructor | Exact D/J | Logical product per block, r capped records | Measured price gate |
|---|---|---|---|
| A | 233/233 both | 8r | Pending paired parent |
| Q | 233/233 both | 8r | Pending paired parent |
| M | 233/233 both | 12r | Pending paired parent |
| W | 233/233 both | 40r + 1024 + eight usize, plus 4r work | Pending paired parent |
| D | 233/233 both | 4n, plus n column and histogram | Pending paired front_parent |

Bytes exclude capacity slack, common inputs, mark, row count and
stack cursors. Max r = 185,251. M's peak product is 2,223,012 bytes
and W's arrays alone can exceed 8 MB per worker including scratch.
No ten-thread memory or wall inference follows. [Lean](../../research/explorations/representation-programme/Affine.lean)
checks record translations, cap splitting, packing bounds, the hint
direction, stable bit partitions, navigation, bucket mass and bias
arithmetic using Std in 4.37.1. This is a pointwise constructor
certificate, without an executable refinement or whole decoder proof.

The single indivisible bench-representation-constructors-i9 grid
uses 14 rounds per build, cyclic rotations paired with reversals so
each arm occupies each slot twice. One core, private reused buffers,
each build checked before its own warm-up and timing. There are 196
timed sweeps. Freeze a 570 s grid timeout plus up to 5 s termination
grace inside the 600 s allowance. Both builds and all raw samples
must arrive together. No reliance on #3851's idle-queue exception.
The generic cooperative driver exports a single crate subtree, which
would omit the actual parent and catalogue. This matched scratch
build uses the standalone recipe path of #3812. It needs an ordinary
queue hold and reviewed green head before signalling. No queue row
or ready tag has been issued at registration.

## Question for a compressed-index specialist (draft, unsent)

Given only a bzip2 primary row, byte histogram and L-order capped
runs, is there an output-sensitive inverse that emits every byte in
forward order, with a sequential constructor and bounded working
space per block, that avoids both constructing a per-row successor
array and paying a dependent predecessor lookup at each emitted row,
including the cost of discovering any samples or move hints online?

Our 233 large Wikidata blocks have 209,697,662 rows, 15,141,602
maximal runs (16,320,934 records capped at 127) and 26,567,581
retained rows after contraction. On an i9-10900K the dense SIMD
scatter alone takes 83.233 ms for those blocks with L already
expanded. Our retained-rank decoder measured 101.15 ms default
median for four copies at ten threads, including front end, RLE1
and CRC, against a target of 83.88 ms. There is no stored index,
trusted cycle structure or reuse between copies.
