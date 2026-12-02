# Independent MTF chunks through rank permutations

A chunk of move-to-front ranks can be evaluated without its incoming alphabet.
Its output is a sequence of **labels into that incoming alphabet**, and its final
list is a permutation of those labels. Prefix-composing the permutations gives
each chunk's actual alphabet. This removes an algebraic serial dependency inside
MTF; it does **not** establish a faster decoder.

The contribution includes an executable reference, an allocation-safe two-pass
variant, a proof, error-order counterexamples, and a logical cost census. It
changes no production code. A clone-local Rust 1.99.1 installation recovered the initially missing native
capability. Both native adapters are exact, but their paid local MTF-stage screen
loses on every tested Wikidata/text pair. No production integration is justified
by these results.

## Exact interface and law

Input is a scanner-valid symbol sequence, an injective alphabet `A` of `q` bytes
(`1 <= q <= 256`), and a block output cap. Symbols 0/1 are RUNA/RUNB, symbols
`2..q` select MTF ranks `1..q-1`, and `q+1` is EOB. The result is the exact last
column and its 256 counts, or the scalar implementation's error variant. The
source contract is `src/mtf.rs` at
`ad5d4003aab95d05926a871748a2597140918b56`. The Python reference is mirror-based and mathematically justified; the
subsequent safe Rust adapters are also differentially checked against both the
actual scalar and detected AVX2 kernels. Partial scratch bytes after an error and Huffman validation are outside
the interface.

For a chunk evaluated on identity labels `0..q-1`, write its output label events
as `E` and final list as `P`. With incoming list `A`, its output events are
`A[E]`, and its final list is `A[P]`.

Proof by induction on symbols: selecting rank `j` selects the same position
under every injective relabelling, and moving that position to the front commutes
with relabelling. A run emits copies of position zero and changes no list
position. Run weights and EOB recognition depend only on encoded symbols, not
on alphabet values. Thus every step preserves the invariant. List composition
is associative: `A[P][Q] = A[P[Q]]`. A work-efficient prefix scan therefore
resolves all incoming lists with O(q k) work and O(q log k) span for k chunks;
the current Python reference uses a serial O(q k) prefix.

The final list can also be reconstructed from output alone: take the last
occurrence of each distinct emitted label in reverse order, then append unseen
labels in initial order. Every literal moves its label to the front; run events
repeat a label already at the front. This adapter could reuse the existing
native identity-alphabet MTF decoder without exposing its private SIMD list.
A backward scan of expanded output is O(n) in the worst case; it is not free.

## Seams and malformed ordering

Cuts are after a non-run symbol, never between RUNA/RUNB digits or between the
last run digit and its terminating literal/EOB. A target cut advances through
those digits and the terminating symbol. On valid runs this is bounded by the
run-weight check; a malformed arbitrarily long digit suffix can still make a
chunk large, although local evaluation stops on its 22nd run digit. The reference
partitioner scans to EOB and copies symbol slices; a native implementation must
charge discovery and can retain spans instead of copies.

A naive split of symbols `[0, 2, 3]` over alphabet `[11, 77]` into `[0]` and
`[2, 3]` produces only `[77]`; the correct output is `[11, 77]`. A trailing run
without its terminating symbol is discarded by the scalar source, while its
weight overflow is still an error. Symbols after EOB are ignored.

Local summaries retain output events before the first local `RunTooLong`.
Global validation examines chunks in stream order, checks each output length
against the remaining cap, then observes that chunk's local error. An overflow
inside the local emitted prefix means `BlockTooLong` occurred before its later
run-weight failure. Conversely, an oversized pending run is not emitted before
its terminating symbol, so run-weight failure can precede the cap check. The
fixtures preserve both orderings. Speculative work after an earlier error never
changes the returned variant.

## Three paid representations

Let m be encoded symbols, n last-column bytes, e output events, k chunks and q
alphabet size. Every version still does the local rank-list updates. Scalar
list shifting is O(m q); a native SIMD list changes constants, not this contract.
All versions pay chunk discovery, permutation construction/prefix, histogram,
output and scheduling; none removes scanner or BWT work.

| Representation | Additional logical storage, excluding final output | Additional work |
| --- | --- | --- |
| Expanded local labels | n bytes + O(q k) | Remap n labels; recover final lists from output if the kernel hides them |
| Compact run events | 5e packed or typically 8e aligned bytes + O(q k) | Map/expand e events; recover counts while emitting |
| State-only, then replay | O(q k) permutation/length metadata | A second local MTF pass; replay directly with resolved incoming alphabet |

These are prospective native layouts, **not measured Python storage or RSS**.
The reference's tuples, integers, symbol slices and output pieces cost more.
Two full q-byte tables per chunk hold the summary and incoming permutation;
streaming or tree-prefix storage can trade scheduling against retained tables.

The state-only variant first computes only final list, emitted length and local
error, checks ordered total lengths, and only then emits output. It avoids
speculatively expanding every malformed chunk to its individual cap. A native
implementation must use checked lengths (a wide counter, such as u64, with the
scanner's bounded symbol count), and must validate the total before allocating
or writing disjoint output intervals. The Python reference uses unbounded ints
and joins separately allocated pieces; no native disjoint-write implementation
or memory-safety refinement is claimed.

## Evidence

Run from any directory:

```sh
python3 research/composition-probes/mtf-permutation-chunks/verify.py
python3 research/composition-probes/mtf-permutation-chunks/census.py
```

`verification-v3.json` records zero failures in **118,358 event-based and
118,358 two-pass byte/count/error comparisons**, comprising 102,108 exhaustive,
16,000 seeded and 250 adversarial comparisons per implementation. It also
records 14,049 associative permutation triples, 472,885 output-to-permutation
reconstructions, and 16,000 shuffled chunk-schedule checks. Seed and enumeration
digest are retained. The CPU duration is diagnostic test cost, not throughput.
Earlier raw `verification.json` and `verification-v2.json` remain unchanged.
The first implementation checkpoint is
`43c3523e9fba441c75346732689d3bfcdc66ec18`; subsequent variants are described in
`INVESTIGATION.md` before their tests.

`logical-costs.json` pins each input and last column. The census uses the first
32,768 bytes of two repository source files and two explicitly synthetic
controls, with an independent forward MTF/RLE2 encoder. All 12 cases recover
the known last column and histogram. They are **small structural fixtures**, not
a Wikidata benchmark, production distribution, or a speed result.

At 1,024-symbol target chunks:

| Fixture | q | Chunks | Events | 8-byte events | Summary + prefix bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| `src/lib.rs` prefix | 93 | 18 | 15,027 | 120,216 | 3,348 |
| `src/rle.rs` prefix | 92 | 17 | 14,562 | 116,496 | 3,128 |
| Constant synthetic | 1 | 1 | 1 | 8 | 2 |
| Uniform synthetic | 256 | 32 | 32,766 | 262,128 | 16,384 |

Each last column is 32,768 bytes. Even packed events cost 72,810–75,135 bytes
on these two text fixtures, so compact-event materialisation is **not** a
universal memory rescue. Run-heavy data reverses the comparison. State-only
replay eliminates both extra label formats at the cost of duplicating rank work;
this is a distinct candidate, not a measured win. These fixtures establish no
parameter choice or adaptive dispatch rule for real workloads.

## Initial proposed native test (subsequently executed below)

The exact operation is complete and reusable. The initially missing compiler
was recovered by installing the public, repository-pinned Rust 1.99.1 into this
clone's ignored target directory; its incident has a resolved receipt. The
following proposed comparison was then carried out within the original budget.

The proposed branch-only comparison used (a) current
AVX2 MTF, (b) identity-alphabet AVX2 decode plus output-derived permutation and
remapping, and (c) state-only prefix plus direct replay. Use actual scanned
Wikidata and text blocks, matched worker/core budgets, exact malformed checks,
and whole paid time and memory, including discovery and scheduling. It should
first answer whether intra-block parallelism compensates for remapping or the
second rank pass. Existing block parallelism may make that answer negative;
this primitive is most relevant when there are too few independent blocks or a
changed fused pipeline needs intra-block work. It is not evidence to replace the
shipped worker plan or duplicate the held block-parallel fused-scan investigation.

## Native paid screen: scoped STOP

Implementation and pre-data registration pin:
`8a6d19989a1fe9e72a36e0eb142e6d24883d384f`. The native harness is
`native/src/main.rs`, with `#![forbid(unsafe_code)]`, depending on the unchanged
mibz2 crate at that pin. Rust 1.99.1, release opt-level 3, default x86-64 codegen,
detected AVX2 enabled. The companion build adds the repository's JCC-32B flags.
The VM reports Intel Xeon Platinum 8573C and five vCPUs; the whole process is
restricted to CPUs 0–3. Other swarm work shares the VM, so scheduler interference
and the broad timing ranges are real limitations.

The first 16 parsed blocks of the checked Wikidata `w00.bin` window yield
8,999,932 last-column bytes. Reading the window directly preserves the same
first-block selection without needing to rebuild the entire corpus or install
lbzip2. Source-text input contains 3,707,822 last-column bytes. Two small guards
use one constant and one seeded-uniform input. `native-inputs.json` records hashes;
`prepare_inputs.py` reproduces the generated inputs. These are a partial primary
sample and generated source text, **not the full primary acceptance panel**.

The adapters charge discovery, symbol-slice copies required by the public API,
local summary, prefix maps, chunk output allocation, mapping, histogram, final
copy and thread creation. Identity decode first scans symbol-only lengths and
errors so it can reject malformed expansion and allocate bounded chunks. The
state variant replaces that pass with scalar list-state summaries, then calls
the actual native decoder with each resolved alphabet. The native prototype
uses fixed 256-entry tables, one Symbols object and one 256-bin histogram per
chunk; it does not realise the compact q-byte layouts in the earlier logical
census. Its incremental storage includes copied symbols, chunk outputs plus
final output (approximately 2n output bytes), and O(256k) metadata. The scalar
and block controls also allocate fresh output vectors. No allocation is
subtracted from timed execution; separate peak-RSS measurements were not made.

Native differential testing passes **19,948** candidate comparisons against the
scalar and detected kernels, including malformed orderings. Each dataset/build
also checks all eight adapters' complete bytes and histograms before timing.
`data/*.csv` retains **640 timed rows**, eight alternating-order rounds of ten
arms across four datasets and two builds. The eight adapters are two mechanisms
× chunk targets 4096/16384 × one/four workers. Checks precede the timed loop;
outputs are consumed with `black_box`, without a timing-perturbing byte comparison
inside every timed call. `native-summary.json` and `summarize_native.py` retain
paired ratios to each round's single-thread detected-kernel control.

Selected 16,384-symbol/four-worker medians (milliseconds; ratio is the **median
of paired round ratios**, not a ratio of the displayed medians):

| Build / sample | Control | Identity | Paired ratio | State replay | Paired ratio |
| --- | ---: | ---: | ---: | ---: | ---: |
| Default / Wikidata subset | 5.527 | 30.821 | 5.378 | 15.875 | 2.918 |
| JCC / Wikidata subset | 4.838 | 26.115 | 5.370 | 16.076 | 3.368 |
| Default / source text | 11.419 | 18.564 | 1.645 | 17.842 | 1.544 |
| JCC / source text | 12.094 | 16.813 | 1.421 | 15.615 | 1.379 |

**All 256 paired primary-sample adapter rows are slower than their same-round
control**, across both chunk sizes, both worker counts and both builds. The
smallest observed ratio is 1.048 (default source text); the best paired median
across variants is 1.379 (JCC source text). Thus neither implementation meets the
frozen requirement of a consistent stage win. This is a scoped STOP on the two
materialised native adapters, not a rejection of the exact permutation law.

The four-worker *block*-parallel control is also recorded: source text is
0.465/0.719 paired median ratio in default/JCC, whereas the Wikidata subset is
1.824/3.123. It retains all returned blocks until batch end, unlike the serial
per-block adapter loop, and is not a whole-decoder scheduling experiment. Those
uneven results and wide individual-round ranges forbid a general parallel-scaling
claim. Random has mixed near-parity results (JCC identity 0.972 paired median,
4/8 faster rounds), while constant's sub-microsecond control is dominated by
thread/setup overhead and timing noise. Neither rescues the primary losses.

No whole-decoder prototype or i9 run is warranted from this screen. A materially
different future consumer could use the exact summary law without materialising
or replaying the last column, or amortise an existing worker pool's scheduling,
but those are unmeasured possibilities, not an authorised production change or
an automatic successor. The current bounded contribution is complete: exact
operation, attempted paid realisation, memory rescue, and preserved negative
native evidence.

To reproduce, prepare the checked window from `origin/bench-data`, use source pin
`8a6d19989a1fe9e72a36e0eb142e6d24883d384f` for native code and root input files,
place Rust 1.99.1/Cargo on PATH, then run `run_native.sh NEW_OUTPUT_DIRECTORY`.
Its guard creates a new directory and does not overwrite these archived rows.
