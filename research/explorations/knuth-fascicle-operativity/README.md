# Knuth-fascicle operativity for the bzip2 decoder

Investigation `explore--knuth-fascicle-operativity` (lease session `7c0d8767cc28`, 4 December
2026). An append-only log: entries are added below, earlier ones are not edited.

**Question.** Which constructions in the `spin-arb/knuth-fascicles` inventory (read-only,
pinned at `ad101d6546339a97a14dd160574455c075c5b760`) are operative for the decoder's
stations: S (serial Huffman scan), M (MTF/RLE2), C (Open construction), E (emission walk),
R (RLE1 and CRC) and D (delivery)? Which are already embodied, in mibz2 or in a hardware
instruction? Does the strongest candidate not yet embodied pay on real Wikidata blocks? Where
the inventory is not operative, what mathematical substance is missing, and why would it have
mattered?

**Material.** The inventory's 336 concept records (`inventory/concepts/*.toml`) and its unit
and source registers. It covers *The Art of Computer Programming* Volume 4 only: pre-fascicles
0a to 14a and the published Volume 4A/4B fascicles (7.1.1 to 7.2.2.x, 7.4.1, 7.5.1). Volumes 1
to 3 appear only as errata files (`sources/registry.tsv`). Decoder material is cited at
`origin/master` `1f1083a0`.

## Entry 1 — frozen before timing: the sideways-addition length probe

**Candidate.** Pre-fascicle 1a (7.1.3) gives sideways addition (`nu x`, eq. (62)) and
broadword comparison of packed fields. For a canonical prefix code the left-justified bound
`J[L] = (limit[L] + 1) << (20 - L)` is non-decreasing in `L`. The code length at a 20-bit
peek `x` is therefore a rank: `len = min_len + nu(sum over L of [x >= J[L]] << L)`. This is
one parallel comparison and one sideways addition, with no table. It is the only
Volume 4 construction found that bears directly on the scanner, the station that sets the
serial floor. (The census in Entry 2 ranks the others.)

**Uses tested.** (a) `bw` replaces the 10-bit root table outright. (b) `hyb` replaces only the
tail path, for codes longer than 10 bits, where the shipped decoder uses an O(1)
second-level table (`SubLut`).

**Contract.** The probe is `probe/` (standalone; it shares no code with `src/`). It parses the
431-block Wikidata corpus (`wikidata.bz2`, SHA-256 `82f65ace...c2c29915`, rebuilt from
`origin/bench-data` `windows/wikidata-20261019` by `examples/windows.rs`) and decodes every
block's symbols bit by bit as libbzip2 does; that is the reference. Then six single-symbol
arms decode the same bits. `canon` is the limit loop. `lut1` is the 10-bit root, then the loop.
`lut2` is the 10-bit root, then an O(1) second level. `bw` is AVX2 compare, movemask and
popcount. `bws` is the scalar sum of 20 compares. `hyb` is `lut1`'s root with `bw` as its
tail. Each arm must match the reference symbol for symbol on all 431 blocks. Arms are timed in
rotated order, 7 repetitions, on this session's VM (one thread, `-C target-cpu=haswell`).

**Decision rule (frozen).**
- (a) The broadword step is operative as a root replacement only if `bw` or `bws` has median
  ns/symbol `<= 0.95x` `lut1`'s. Otherwise it is dominated by a 4 KiB L1-resident table. Since
  the shipped root holds up to three codes an entry (0.4876..0.5556 lookups a symbol on this
  corpus), a single-symbol arm that loses to `lut1` also loses to the shipped root.
- (b) The tail use is operative only if `hyb` has median `<= 0.99x` `lut2`'s *and* the
  arithmetic bound allows it: the share of codes past 10 bits multiplied by the per-step
  difference must be at least 1% of the scanner's ns/symbol. Otherwise it is recorded as
  bounded below materiality.
- Any exactness failure voids the timing and is a finding in its own right.

**Budget.** One implementation (`probe/`, at most 45 minutes of work) and seven repetitions
of the six arms on one VM thread. No hardware queue and no change to `src/`.

## Entry 2 — the probe's result (run once, as frozen)

Run: `probe/` built with `RUSTFLAGS="-C target-cpu=haswell" cargo build --release` (rustc
1.99.1), executed as `taskset -c 2 knuth-sideways-length wikidata.bz2 7` on a 4-vCPU Xeon
@ 2.30 GHz VM (AVX2, POPCNT). Raw output: `results/probe_run1.txt`. The code-length histogram
comes from `examples/huff_lookup_census.rs` on the same file: `results/huff_lookup_census.txt`.

**Exactness.** All 6 arms matched the reference on all 431 blocks, 24,979,299 symbols, symbol
for symbol. Codes past 10 bits: 170,331 (0.6819%).

| arm | median ns/symbol | range (7 reps) | vs `lut1` | vs `lut2` |
|---|---:|---:|---:|---:|
| `canon` (limit loop) | 8.948 | 8.119-10.457 | 1.696 | 1.630 |
| `lut1` (10-bit root, loop tail) | 5.277 | 5.077-5.962 | 1.000 | 0.961 |
| `lut2` (10-bit root, O(1) second level) | 5.490 | 5.156-5.696 | 1.040 | 1.000 |
| `bw` (Knuth: AVX2 compare + popcount, no table) | 10.399 | 10.069-11.482 | **1.971** | 1.894 |
| `bws` (Knuth: 20 scalar compares summed) | 11.409 | 11.097-12.225 | **2.162** | 2.078 |
| `hyb` (10-bit root, `bw` tail) | 5.415 | 5.124-5.637 | 1.026 | 0.986 |

**Verdict (a): KILL as a root replacement.** `bw` is 1.971x and `bws` 2.162x `lut1`'s
median, far outside the 0.95x bar and outside every repetition's range. The table-free rank is
dominated by a 4 KiB L1-resident table, and so also by the shipped multi-symbol root.

**Verdict (b): not operative, bounded below materiality.** `hyb`'s timing clause reads 0.986x
`lut2`, but this is inside the noise. `lut1`, with the slow loop tail, reads 0.961x `lut2`,
and the arms' repetitions overlap by about ±8%. The arithmetic clause fails on its own. Saving
1% of the scanner's ns/symbol (0.055 ns) over a 0.6819% tail needs at least 8.05 ns saved per
tail step. Above its root, `lut2`'s tail step costs one dependent L1 load, about 5 cycles
(about 2.2 ns at 2.3 GHz). So even a free tail path would save under 0.3%. The shipped
`SubLut` tail is therefore not a lever for any construction.

**Why it loses (mechanism, not just measurement).** The scan is a loop-carried chain: position
→ peek → length → position. Broadword parallelism (7.1.3) amortises operations over the
fields packed in one word. Here every step consumes exactly one field, the next code, and its
position depends on the previous length, so nothing amortises. The chain lengthens instead:
broadcast, three compares, three movemasks, an OR and a popcount, then the canonical offset
and its two loads (`base`, `perm`). The table step's chain is a single L1 load. Knuth's own
basic RAM (eq. (105)) ranks them the same way, since a precomputed table is one `M[rj]` step
against about seven. The inventory does not mislead here; it simply contains no construction
aimed at the scan's actual constraint, the latency of a serial dependency.

## Entry 3 — the station census

`census.py` (run as `python3 -I census.py <knuth checkout>`) writes `census.tsv`: one row for
each of the inventory's 350 concept records. Each row gives its section, the decoder station
it bears on, a status and evidence. 47 rows were inspected one by one against mibz2 source at
`1f1083a0`. The other 303 take their section's stated default reason.

| status | rows | what they are |
|---|---:|---|
| `embodied-hw` | 4 | sideways addition (POPCNT), ruler function (TZCNT), binary logarithm (LZCNT), nim sum (XOR) |
| `embodied-code` | 9 | rightmost-bit ops; Mycroft's zero-byte test (`src/python.rs` readline, used in eq. (90)'s exact direction); SWAR, at AVX2 width in MTF/RLE1/runs; packing fields (`u128` short words, 32-bit LUT entries); bit reversal and delta swaps (header bitmap); big-endian loads; magic masks; branchless entries |
| `tested-dominated` | 3 | broadword computing, broadword chains, basic RAM: Entry 2 |
| `dominated` | 10 | Fredman-Willard and Brodal lambda (LZCNT exists); bit extraction and sheep-and-goats (PEXT exists, no consumer yet); MXOR CRC-16 eq. (183) and MOR/MXOR (no GFNI on Comet Lake; PCLMULQDQ folding is already used); dancing cells and sparse sets (unordered, while the Open elimination needs order); memo cache and unique table (hash-consing of joined words hit 1.06%, `surface.tsv` C-A6b) |
| `no-consumer` | 324 | 7.1.4 BDD/ZDD, 7.2.1 generation, 7.2.2 backtracking/SAT/exact cover, 7.4.1 graph search, 7.5.1 matching, and the graphics, games and lower-bound parts of 7.1.3. Decoding performs no search, enumeration or Boolean-function synthesis: every step is determined by its input. Also: dancing links, whose undo the elimination never uses, and prime strings / de Bruijn cycles (see D3). |

So every operative construction in the inventory is already in the decoder, either as an
instruction or as code. The one plausible construction not yet embodied was measured and
loses. No construction from the inventory changes a station's cost.

## Entry 4 — what mathematical substance is missing, and why it mattered

**D1. The decoder's operative mathematics lies outside the inventory's scope (Volume 4
only).** The inventory holds Volumes 1-3 only as errata files. The stations that carry most of
the worker time (C, M, E) rest on material from those volumes, and on the decoder's own
mathematics:
- *Distribution counting* (the LF/T-vector construction `Segmented` builds,
  `src/bwt.rs`), and *following a permutation's cycles in place* (the inverse-BWT walk itself).
- *Self-organizing sequential search under the move-to-front rule*, with its expected-cost
  analysis for skewed access distributions. This is the M station's cost law: 84.83% of
  Wikidata literals have MTF index <= 15 (`surface.tsv` M). It is absent, so nothing in the
  inventory predicts M's cost per corpus from its symbol statistics.
- *Huffman's construction and weighted path length*, the scanner's code-length distribution.
  Mean 3.749 bits; 99.32% of codes are at most 10 bits (`results/huff_lookup_census.txt`).
  This explains why the 10-bit root dominates, and the inventory cannot derive it.
- *XOR-linked lists*. The Open kernel stores "the XOR of each row's neighbors" and walks the
  marked cycle from both ends (`src/open.rs:15`, `:1528`). The classical treatment of
  traversing a list from two XOR-linked ends is absent.
- *Bijective (k-adic) numeration*. RUNA/RUNB encode zero-run lengths in bijective base 2:
  the length is 2^k - 1 + sum of b_i 2^i. The inventory's numeration systems are the
  negaFibonacci and combinatorial ones, which bzip2 does not use.

**D2. No construction for the latency of a serial dependency.** 7.1.3's cost models (n-bit
broadword chains, eq. (99); basic RAM, eq. (105)) count steps, and its constructions save steps
by parallelism within a word. The serial scanner is limited instead by a loop-carried chain of
dependent lengths: a one-field-per-step consumer, Entry 2. What would have mattered is a
treatment of breaking or shortening such a chain: speculative decoding with resynchronisation,
or pointer jumping and list ranking over code boundaries. The project has met this obstruction
on its own ground: `frontier/dead-ends.tsv` row 48 found bit-level resync cheap but selector-
phase (symbol index mod 50) drift fatal. The inventory's commafree codes (pre-fascicle 5b, concept
`commafree-code`) address codeword resynchronisation only, not the group phase that broke row 48.

**D3. The prime-string material lacks its bridge to the BWT.** The inventory records Lyndon
words (Definition P), preprime strings and Algorithm F, in service of de Bruijn cycles. It does
not record the standard permutation of a word, or the correspondence (Gessel-Reutenauer;
Crochemore-Désarménien-Perrin) between the cycles of a BWT's LF map and a multiset of Lyndon
words / necklaces. That bridge is what could connect Knuth's combinatorics on words to the LF
cycle structure, the structure the Open kernel's first-return construction exploits. Without
it, the prime-string records stay inoperative.

**D4. No interval exchanges or induction.** The Open kernel's core is the elimination of an
interval exchange, in which thick LF strips and gaps are contracted to a first-return map on
retained rows (`src/open.rs:11-16`, `src/open/endpoint.rs`). This is Rauzy-type induction plus
a straight-line grammar of joined words, with powers by squaring (`endpoint.rs` `join`,
`power`). Neither interval exchanges, first-return maps nor grammar-compressed words appear in
the inventory. This is the station (C) where the remaining worker time is concentrated.

**D5. CRC by carry-less multiplication is absent.** The inventory records Knuth's CRC-16 over
eight bytes at a time by two 8x8 GF(2) matrix products (MXOR, eq. (183)). It does not record
folding by carry-less multiplication with `x^k mod p` constants and Barrett reduction. That is
the method the decoder uses (`src/crc.rs:126`) and the one the pinned hardware supports.
MXOR's x86 counterpart, GFNI, is absent on the i9-10900K.

**What would make the inventory operative for this decoder.** Coverage of the Volume 1 and 3
material in D1, with the BWT bridge in D3. Even so, D2 and D4 lie outside *The Art of Computer
Programming* as published.

## Entry 5 — disposition

Done. No `src/` change. Next action owed: none. Verdict (a) KILL and verdict (b)
below-materiality stand as frozen. The census and the five deficiencies are the reusable
result. A later investigation can read them before it draws on the inventory again, and its
`census.py` reruns against any newer inventory pin.
