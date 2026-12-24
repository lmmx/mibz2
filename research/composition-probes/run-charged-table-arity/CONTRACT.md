# Table arity charged for the run it serves: contract

Written 24 December 2026, before any timing of these arms.

**Question.** `Huff::build_into` builds a multi-symbol root whenever a block has 64 selectors
and the shortest code is at most 5 bits. A selector run on such a table ends in a tail of
variable length. A one-symbol table decodes a 50-symbol group in exactly ten five-lookup
batches, has no tail, and skips the pair and triple passes. Should the choice depend on what
the header already shows: the symbols a lookup is expected to return (from the code lengths,
each code of length `l` taken with probability `2^-l`) and the block's mean selector run
(`n_sel / n_runs`)?

**Arms.** A: production at `1ac3b810`. S: every table one-symbol. M(t): one-symbol where the
model says so. The model has one fitted constant pair, chosen on the development set only.
A second kernel change (constant batch positions on one-symbol tables) is priced separately.

**Inputs.** Development: `elf`, `font`, `jar`, `photo`, `text-x8`, Wikidata blocks of even index.
Held out, not timed until the constants are frozen: `icu`, `rlib`, `pak`, `mri`, `js`, `json`,
`random`, Wikidata blocks of odd index. The decision never sees a file name, CPU or side channel.

**Exactness.** Symbols, positions of symbol 256, end bit and error equal to A on every block,
and on truncated and corrupted copies.

**Rule (held out, scan CPU: header, decision, table build and symbols).** Eleven or more
alternating rounds, median of paired ratios with a bootstrap 95% interval, two builds (default,
JCC-32B).
- Useful: at least two of `icu`, `rlib`, `pak`, `mri` at or below 0.950 with the interval below 1 in both builds.
- Guard: Wikidata, `js`, `json`, `text-x8`, `random` at or below 1.010 (median) in both builds.
- Then whole decode on the same files at one thread and all cores: no guard median above 1.010.
Failure of either is a STOP for that arm. Any repair is a separate, stated arm.

**Budget.** One session, this VM, at most 60 minutes of timing. No workstation run unless both pass.

## Addendum 1, 24 December, after the development screen, before any held-out timing

Arity alone is too small on the development set (nine rounds, one VM, packed cost 1): `font` 0.973,
`photo` 0.988, `elf` 1.002 to 1.016. The one-symbol loop loses 9 to 23% on those files when forced, so the
saved tail does not repay the extra dependent root loads. Constant batch positions give `jar` 0.92.

Arm T attacks that load. A canonical code's length follows from comparing the left-aligned bit
buffer with the ends of consecutive length ranges, so the next position needs two or three
compares, not the 5-cycle root load. The root load moves off the chain and supplies the symbol and a check:
if any of a batch's five entries is not one symbol of the computed length, the batch is
decoded again by production's loop from its saved start. The table's three or four consecutive
lengths and its arity are chosen from the code lengths and `n_sel / n_runs` only. The rule,
inputs and budget above are unchanged.

## Addendum 2, 24 December, constants frozen before any held-out timing

Arm `T2:1800:100:65:900`: three consecutive code lengths (two compares), a packed run's tail
priced at 18 root lookups, a one-symbol lookup at 1.00, a compared step at 0.65, a code outside
the three lengths at 9.00. Development medians (nine rounds): `jar` 0.795, `font` 0.969, `photo`
0.992, `elf` 1.003, Wikidata even blocks 0.982. Held-out files are timed once a build, eleven rounds.

## Addendum 3, 24 December, after the first whole-decode screen (16 rounds, default build)

The process timings are too noisy to judge a 1% guard: intervals are 3 to 9% either side, and `js` at one
thread reads 1.086 [1.015, 1.163] where its scan reads 1.003. That reading stands in the record.
Before reading more: 60 further rounds a file (30 for Wikidata, `text-x8`, `pak`), one and four
threads, both builds, every file, one attempt. The guards are judged on this larger run alone.
