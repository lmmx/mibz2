# Which address operation is expensive?

**Changing direction alone is unresolved. Both the location of the
instructions and computing the deferred destination are expensive on
this VM.** The [price gate](LOOKUP-PLAN.md) compares M with F. All four
controls were fixed before timing.

## Exactness and coverage

[Source export](export.py) checks v0.5.42 and py-0.5.42 against
139e39d32f452fc86df4fcc0b93f2b9b2301da32. The disposable build copies
the previous direct whole-output probe, records the block index, exposes
the existing test reader for the rank queues and calls a read-only
[hook](observe.rs) before command edits. The release's own graph supplies
check totals only. The [reference](geometry.rs) uses the observed thin
letters, thick strips, counts and mark. It constructs an independent
dense last column and LF, verifies the returned bytes after RLE1 against
the independently decoded reference at each original block offset, and
checks every translated position. No change to a shipped decoder.

* [All nine pairs](data/inputs.tsv) matched their original compressed
  and reference hashes. A fresh forced direct call with four workers
  returned exact bytes for each under D and J. The ×4 input was consumed
  as one 838,800,784-byte call in each layout. The 1,724 original jobs
  include 928 observed rank blocks. All 232 corresponding ×1 and 136
  h06 rank blocks were observed separately. Equality across copies is
  used solely to audit the results and store each family trace once.
* Six other controls cover text, runs, pattern, records, random and
  onebyte. These have no captured rank columns. Three pressure calls
  per layout on text, runs and h06 exercise growth, limited capacity
  and refusal with exact completed bytes. The latter two signal
  refusal and complete via the release fallback. All 36
  [calls](data/calls.tsv) include observation overhead. They cannot
  measure product speed. Guards here cover the actual observed
  release and the diagnostic's domain.
* In each layout the observer matches all 30 accepted cases and all
  63 error strings in the prior suite. These include the precise error
  kind, parameters, block and bit. The [first interrupted
  observation](data/first/error.txt) and [final results](data/parity.tsv)
  matter because a CRC failure can coexist with missing graph mass.
  See the [proof and counterexample](FORM.md). The finite model checked
  403,396 sections and 1,676,973 marked cases. A diagnostic has no
  decoder API, so this makes no candidate error-parity claim.
* [The two clean exports](data/build.txt) and [diagnostic
  builds](data/lookup-build.txt) use Rust 1.99.1. The observer, reference
  and timing binary forbid unsafe code. The only changes in the exported
  crate are observation seams. [The pinned audit](data/pinned.txt)
  verifies their hashes and unchanged unsafe lines.

## Address controls

The [offline question generator](query.rs) receives verified LF,
terminal translations and prefix identities. Both layouts' column and
interval digests must match, independently of timing. It assigns a
distinct name to each word and terminal letter, and exports one query
for each thin source. At that source r, let b denote its image-section
site, z the source's actual row and r′ the rank of the next thin row.
The four queries share the same cyclic neighbourhood. F reverses it.

| Arm | Indexed by | Next address | Timed operation |
| --- | --- | --- | --- |
| F | compact thin rank | inverse permutation of r → r′ | direct |
| R | compact thin rank | r′ | direct |
| A | absolute image site b | f(z) | direct, supplied for free |
| M | absolute image site b | ordinal + base[name] | dependent correction |

R/F changes direction. A/R changes coordinates, including the placement
of relocated terminals and the holes. It cannot separate those changes
from each other or attribute time to a particular cache or TLB.
M/A changes to 19-bit ordinals and 13-bit names and performs the
additional table access, addition and mask. M/F is the complete
address comparison. F, R and A use one compiled function with the low
12 tag bits. Information in the discarded bit would still be required
for actual decoding on over-cap blocks. M checks all 13 bits.

The [timed loop](lookup.rs) takes eight evenly spaced starts. It
performs 8 floor(m/8) visits and writes a u16 tag per visit. Each
active slot is prepared and read before entry. The code checks every
returned tag and all eight end states independently of the packed
encoding. The small base array has no separate guaranteed cache state.
The [D](data/loop-D.asm) and [J](data/loop-J.asm) back edges enclose
eight stores and eight direct loads or eight stores and sixteen loads.
No call or stack reference occurs in either inner loop. The safe bounds
mask and tagged ordinal access are paid. The omitted work includes
forming slots and names, finding starts, joining partial segments,
settling lengths, expanding them and obtaining and writing the final
output. The test never constructs new return-word packets.

## Paired VM evidence

[Host](data/host.txt) was a Xeon Platinum 8573C KVM guest, five
visible CPUs, four CPU quota, one timing worker pinned to CPU 2.
D is the ordinary layout. J aligns fused branches, conditional jumps
and jumps on a 32-byte boundary. Every process used the same 2²⁰-entry
address table, buffers and input questions. An assembly extraction
pattern initially missed the nested Rust symbols. The [failed
extraction](data/symbols/lookup-build.txt) and [one-line
repair](data/symbols/reverse.diff) show the issue. Each executable
kept its original hash through the repair, before any timings.

The [process ledger](data/processes.tsv) has all four processes and
zero major faults. Its RSS and minor faults include the entire in-memory
question set, tape checks and parsing. The clocks include preemption.
The ×1 geometry covers each distinct position of ×4 exactly once per
round. Counting the four copies as independent would overstate precision.

One recorded warm-up and 16 measured rounds per layout and corpus.
Four orders rotate across block and round. Every arm occupies each
position four times at every block. Order by block reverses on alternate
rounds. Exactly 26,367,680 primary and 27,895,792 guard visits per
measured arm per round. [Whole-round sums](data/rounds.tsv) retain all
readings. [Ratios](data/ratios.tsv) are geometric means with two-sided
95% log-t intervals over rounds. They quantify VM repeatability only.

| Time ratio | Primary D | Primary J | h06 D | h06 J |
| --- | ---: | ---: | ---: | ---: |
| R/F | 0.903 [0.752, 1.084] | 1.061 [0.963, 1.168] | 1.081 [0.951, 1.229] | 0.999 [0.942, 1.059] |
| A/R | 1.682 [1.542, 1.836] | 1.498 [1.360, 1.649] | 1.343 [1.204, 1.498] | 1.389 [1.312, 1.469] |
| M/A | 1.408 [1.251, 1.586] | 1.498 [1.351, 1.660] | 1.316 [1.268, 1.366] | 1.426 [1.355, 1.500] |
| **M/F** | **2.139 [1.798, 2.545]** | **2.379 [2.164, 2.615]** | **1.911 [1.834, 1.992]** | **1.977 [1.881, 2.079]** |

The most generous frozen threshold is **1.13828**. Both primary
lower endpoints exceed it. M/F also rises in both held-out layouts.
The result fails the screen for the proposed route. No inference is
made about the number of nanoseconds physical hardware would spend.

### Noise and checks after the verdict

Some sweeps stalled. One D forward block took 60.82 ms and one J
ordinal block 69.15 ms. One measured D round even has M/F below one.
No outlier was dropped. Median round-average primary ns per visit for
F and M are 1.338 and 3.103 in D and 1.351 and 3.079 in J. Ratios
of medians need not equal the paired estimate above.

* [Position totals](data/orders.tsv) give M/F of 1.68–2.39 D and
  2.21–2.65 J. Increasing versus decreasing block order gives 2.44
  versus 1.75 D and 2.50 versus 2.31 J. The four initial-order strata
  are labelled by the first arm for block index zero in that rotation.
* In [descriptive paired block checks](data/checks.tsv), M exceeded F
  in 3,397 of 3,712 primary D pairs and 3,389 of 3,712 J pairs. Median
  paired block ratios were 2.194 and 2.188. These pairs share rounds
  and blocks and are not separate statistical replicates.
* A/F and all remaining-work calculations in [PRICE](PRICE.md) are
  subsequent sensitivities. The one frozen M/F decision stands.

## Space and stores

[Footprints](data/footprint.tsv) count aligned bins touched in each
block separately, summed across the stream. These address counts do
not measure cache misses or peak resident sizes. B holds the m live slots.
The union includes original thin sites reused as sources during moves.

| ×4, 32-bit slots | 64-byte lines | 4 KiB pages |
| --- | ---: | ---: |
| Compact m | 6,592,516 | 103,484 |
| B alone | 8,479,148 | 472,956 |
| B ∪ S | 10,036,108 | 539,208 |

B alone touches 1.286 times as many lines and 4.570 times as many
pages. In h06 it is 1.181 and 2.897. Doubling slot width takes B to
14,945,168 lines and 748,508 pages in ×4. The nominal maximum table
is 3,600,000 bytes at 4n or 7,200,000 at 8n. The diagnostic's mask
requires 4 MiB at four bytes per slot. Zeroing every 4n table would
add 3,340,762,592 logical store bytes over the rank blocks. The
hypothetical worker would have to reuse bounded buffers. The bytes
still owed include the final 838,800,784 output bytes. A u16 tape of
all rank tags alone takes 210,947,136 logical bytes before evacuation.

[Capacity arithmetic](capacity.py) gives one conservative bounded
payload design. It is a reservation exercise. It does not establish
that an implementation achieves its price or any measured RSS limit.

* Require n ≤ 900,000, fewer than 65,536 strips and the 19+13 caps.
  Keep a masked table, a two-byte strip locator per row, 16 bytes per
  strip plus a sentinel, one bit of membership per row, a 7,935 × 256
  matrix of u16 names, a 16,384-entry word index at 16 bytes each,
  a raw verification block and 64 KiB of controls per worker.
* A queued job can carry n−m prefix bytes, 8,192 name records at 16
  bytes each, 2m tag bytes, m literal bytes, a presence bitmap and
  16 bytes per 32-visit quantum plus 96 boundaries. Prefix storage is
  bounded because one full word from each distinct family type costs
  at most H ≤ n−m. The current word may use the free suffix of this
  pool before interning it. Check length and cap arithmetic on every
  append. Dropping a construction at its cap must keep a replayable
  source. No error may depend on exhaustion of a speculative buffer.
* Use the released W ≤ 10 and a cap of five outstanding job payloads
  per worker including the four-position window allowance. Budget
  12,445,780 bytes per worker plus 3,395,108 per live job. At W10
  the conservative gross payload is 294,213,200 bytes or 280.58 MiB
  before unchanged buffers and allocator overhead. At W4 it is
  112.23 MiB. [Full arithmetic](data/capacity.txt) also gives maxima
  on these inputs. Holding worker tables in the queue would invalidate
  this accounting. Any actual design would need explicit fallible
  allocation, bounded retirement and a fresh RSS comparison.
