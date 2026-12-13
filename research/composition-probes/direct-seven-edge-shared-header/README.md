# Direct seven-edge formation: scoped STOP

Starting at `58da72a9323f9baacf2ea247636acd872a5b5ac5`, the band-order
prototype emits complete groups directly, stages only split groups, and passes
the six verified blocks. **It fails the frozen charged instruction/fill screen.**
No production change, elapsed-time claim, broader impossibility claim or i9 queue.
The post-wiring packer was not executed. T113 and T117 remain closed.

## Matched six-block result

895,391 retained visits; unchanged rank order, retained set, word dictionary,
four lanes and sixteen original anchors. GCC 14.2.0, Skylake instruction target.
Counts include anchor conversion, forced escapes, tag installation/restoration,
word emission, slab handling and scalar assembly. Every ordinary and packed
output is byte-identical; CRCs are in `instructions.csv`.

| Counted C++ instructions | Ordinary | Direct packed |
|---|---:|---:|
| Band formation | 2,074,551 | 54,804,267 |
| Same Open walk | 28,032,337 | 35,048,715 |
| Assembly | 65,153,692 | 65,153,692 |
| Total | 95,260,580 | 155,006,674 |

Basic-block and per-instruction instrumentation agree on every CSV field for
all six blocks. These are dynamic machine instructions, not cycles or Rust costs.
The formation difference is 52,729,716 instructions; the walk adds 7,016,378.

Separately, cold-per-block 1,024-set, four-way, 64-byte LRU, carried from the first
formation access through assembly:

| Edge-base offset (lines) | Ordinary fills | Packed fills | Saved | Extra instructions / saved fill |
|---|---:|---:|---:|---:|
| 0 | 773,114 | 628,362 | 144,752 | 412.75 |
| 341 | 769,602 | 621,368 | 148,234 | 403.05 |
| 683 | 771,018 | 621,809 | 149,209 | 400.42 |

The pre-data exploratory ceiling was 128 extra instructions per avoided modeled
fill, explicitly not a fitted conversion to elapsed time. Even the best alignment
would require removing another 40,647,342 instructions (68% of the increment).
This implementation has no margin under that screen. Do not queue it. A later
constructor would need a substantially cheaper grouping/encoding mechanism;
this receipt does not reject every possible direct representation.

## What is actually tested and charged

`direct.inc` consumes the checked existing dictionary generator's disjoint bands,
in original order. Each band names a contiguous destination span and one code;
target ranks come from the checked graph. Ordinary and packed formation consume
the same supplied targets. This is a fused **band-store replacement prototype**,
not a patch to Rust's queue reader. Common upstream induction, dictionary building
and acquisition of queued target ranks are outside both arms. The extra cost of
integrating this replacement into that reader remains unmeasured. No source-rank
permutation, new spelling, new retained set or schedule change is introduced.

Complete groups use seven local values; split fragments use a zero-initialized
16-bit group directory and a recycled 2,048-slot pool. Formation counts include
that directory initialization, rank-to-slot division, group mode selection,
anchor escape forcing, capacity guards, side-array stores and anchor conversion.
The target input, bands (including records crossing lines), main/escape stores,
directory initialization/accesses, pending/free-list traffic and local group
scratch are charged in the fill model. The existing mixed replay supplies the
same dictionary, control, slab and assembly traffic. Tag read-modify-write hits
the line just loaded; the side lookup is charged separately.

There are 39,245 split fragments, at most 1,146 live pending groups, and 21,687
escapes across six blocks. Packed payload including main-array line padding is
2,133,532 bytes versus 3,581,564 ordinary bytes. Reserved formation arrays per
block are padded main + 131,072 escape bytes + 2*ceil(m/7) directory bytes +
73,728 pending/free-list bytes. `fills.csv` reports this per-block reserved peak;
it is not just live payload. The live staging pool needs 36*peak bytes, with a
32-byte pending record and four-byte recycling ID. There are also 28 local group
bytes and the 80-byte Formation descriptor, plus compiler stack/register state.
Allocator metadata is not measured. Fallback peak additionally retains the
ordinary 4*m-byte output while the candidate allocation is live. The audit
harness also owns full oracle/reference copies, excluded from candidate footprint.

Candidate arrays are allocated without value initialization in the counted
harness. Only the directory needs blanket initialization; counts and pending
values are initialized on use, output and escapes on write. Allocation/deallocation
system calls, executable fetches, stack spills outside the explicit group buffer,
writebacks, hardware prefetch, downstream decoded-destination stores and other
workers are outside the fill model. Allocation calls are also outside the sealed
instruction count. These omissions cannot certify a speedup; this candidate
already fails the deliberately favourable screen without them.

## Correctness and failure receipts

* Every reconstructed edge is checked before the walk and after tag restoration.
  Both ordinary and packed assembly are checked against an independent byte
  oracle. Packed CRC matches the ordinary LF/RLE1 reference on all six blocks.
* `boundaries.cpp` checks 768 ordered/shuffled one-entry-band cases, lengths 16
  through 399: group seams, short final groups and forced anchor escapes.
  Two 40,000-entry cases reach 32,768 and 32,767 escape limits, refuse the next
  escape, and preserve sentinels after the allocated arrays.
* Each real block forces staging-capacity, escape-capacity and encoding-width
  rejection. The partial candidate is discarded and ordinary band stores replay
  from the beginning, followed by the ordinary walk and exact byte assembly.
  Those complete-path instruction costs are separate columns in `instructions.csv`.
  Fill modes 2/3/4 charge the same failure/replay paths, including the separate
  ordinary output allocation; mode 0 is ordinary, mode 1 successful packed.
  These forced failures are boundary tests, not observed fallback frequencies.
* AddressSanitizer and UndefinedBehaviorSanitizer pass the six-block harness and
  the synthetic boundary suite. This trusted-graph probe is not a malformed-bzip2
  parser qualification or a production memory-safety acceptance.

During development a trace macro accidentally contained the free-list decrement;
its no-observer build omitted that operation. The exact-edge check and sanitizer
caught the defect before any accepted instruction result. The decrement now sits
outside the observation hook. No failed-run counts are used here.

## Reproduce

From the repository root (Python 3, g++ 14, GNU binutils; assertions enabled):

```sh
p=research/composition-probes/direct-seven-edge-shared-header
work=$(mktemp -d)
git fetch origin data/admitted-bwt
git archive 41c03a5b22d630adb171231f5225da348b8055af admitted-bwt | tar -x -C "$work"
python3 "$p/run.py" "$work/admitted-bwt" "$work/build"
python3 "$p/model.py" "$work/admitted-bwt" "$work/build"
g++ -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer "$p/boundaries.cpp" -o "$work/boundaries"
"$work/boundaries"
b=docs/journal/2026-12-08-routing-and-spelling
g++ -O1 -g -march=skylake -fsanitize=address,undefined -fno-omit-frame-pointer \
  -I"$work/build" -I"$b/bwt_surface_and_output_cuts/grammar" \
  -I"$b/open_walk_skip/instruction" -I"$b/open_walk_skip" \
  "$work/build/kernel.cpp" "$work/build/driver.cpp" -o "$work/asan"
"$work/asan" "$work/admitted-bwt"
(cd "$p" && sha256sum -c SHA256SUMS)
```

`run.py` verifies all six raw-column SHA-256 values against the pinned manifest.
It generates scratch copies of the audited lane harness; it imports the existing
price generator but replaces the entire post-wire packer before compilation.
No call to that packer is compiled or executed. The scripts overwrite only their
own result CSVs; compare with Git to check reproduction. `PROTOCOL.md` was written
before the measured comparison. Data remain on the existing data branch.

At publication, master `1eb714a3b` added an independent shared-header walk
receipt (`2026-12-10-header7-claude.md`). It reports +7.54 instructions/visit
with formation free, consistent with this walk delta. It does not measure this
constructor. Its proposed hardware-counter interpretation is not used as an
elapsed-time result or as permission to queue hardware. The imported replay and
counter sources used here are unchanged by that master refresh.
