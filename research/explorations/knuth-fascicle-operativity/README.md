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
