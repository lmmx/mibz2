# Zorich step counts of integer exchanges (journal task T21)

Investigation `grothendieckian-synthesis--zorich-step-counts`, run 20261208T181813Z-ab99f2. Source task:
[T21](../../../docs/journal/2026-12-08-routing-and-spelling/README.md) (18:01Z entry), which asks whether
Rauzy induction with power rules (Zorich steps) on integer exchanges with d reduced bands stays within a
bounded multiple of d log₂ n, or grows. The 18:25Z entry has since cited the worst-case bound (Inenaga–Köppl,
arXiv 2612.07135, Lemma 20: O(d log n) same-winner phases and fewer than d ties), so this record is the
measurement: the constant, where real data sits under it, and what reaches it.

## Verdict

**Bounded, with a lot of room on real data.** Nothing measured exceeds Z / (d log₂ n) = 0.72, where Z = phases +
ties + closures and d is the reduced band count. The largest values come from Fibonacci rotations and
splices of them, approaching 1/(2 log₂ φ) ≈ 0.720 (Lamé). Random integer exchanges level off near
0.40–0.45, and exhaustive search over small exchanges reaches about 0.70. On real BWT exchanges the log n
factor is absent. Every Wikidata block has **Z ≈ 1.18 d**, made up of the d − 1 ties and about 0.18 d phases.
That is **Z / (d log₂ n) ≈ 0.06**, and phases alone are **≈ 0.009 · d log₂ n**. Power rules almost never fire
(at most 3 full rotations in any phase across 233 blocks). On BWT exchanges the acceleration buys nothing over
plain Rauzy induction. The step count is linear in d with a small constant, not d log n.

## Counter

`zorich.py` runs right-end Rauzy induction on (lengths, top order, bottom order), with both orders kept as
linked lists. A tie is O(1). A phase walks back from the tail only while the losers' mass stays below the
winner, so its cost is bounded by the single moves it makes, plus one power rule. It counts phases (maximal
same-winner runs), ties, closures (last band equal in both orders, so reducible parts close), full rotations,
the largest power, and the unaccelerated elementary step count. Regular cuts are merged before counting
(`reduce_bands`: neighbours on top that are neighbours in the same order on the bottom).

Checks:
- `python3 zorich.py`: Euclid on rotations; 400 BWT exchanges agree with `rauzy_sample_check.induce` (phases,
  ties, rotations); reduction leaves the row permutation unchanged; an unaccelerated one-loser-at-a-time oracle
  agrees on (elementary, phases, ties, closures) for those 400 and for 400 random, partly reducible IETs.
- `python3 crosscheck.py`: identical (steps, phases, ties) to the 18:25Z `zorich_phase_count_check.right_end`
  on all 5,350 single-cycle columns (binary ≤ 12, ternary ≤ 8, quaternary ≤ 7) and its 8 named inputs.
- On all 233 Wikidata blocks, the elementary Rauzy step count equals the shipped kernel's recorded step count
  (`irec` `steps`) exactly, so the counter and the kernel's lazy Cells induction run the same move sequence.

## Inputs and pins

- Code: this directory at the commit that adds it, on master `c3f6f0b5fb`.
- Real data: the induction recorder's initial exchanges (`bench/irec.py`, `Orders.run_to(0)`).
  - All 233 Wikidata blocks: rebuilt here with `examples/induction_trace` (`--features induction-trace`), from
    `corpora/wikidata.bz2` built by `bench/wikidata.py build` out of the `bench-data` windows (`a0692452`).
    The corpus SHA-256 is `82f65ace…c29915`, checked against `bench/wikidata.json`.
  - The six prose blocks: from `data/induction-records` @ `2e4b34e0`. The ten committed Wikidata sample
    blocks give identical rows to the rebuilt ones.
- Synthetic (`synthetic.py`, seed 20261208):
  - random IETs, d ∈ {2…128} × n ∈ {2¹²…2⁶⁴}, 30 each, any permutation;
  - BWT exchanges (LF with sentinel) of Fibonacci, Thue–Morse, periodic + noise and random 2/4/16/256-ary texts,
    of lengths 2¹⁰–2¹⁶;
  - the spliced Fibonacci rotors of `rauzy_sample_check.spliced_rotors`;
  - a hill-climb on lengths and permutation for d ≤ 8.
- Exhaustive (`exhaustive.py D N…`): every composition and every bottom order, for d = 3 (n ≤ 2048), d = 4
  (n ≤ 128) and d = 5 (n ≤ 48).
- Raw rows: `results/*.jsonl`. `real.py /tmp/wd/irec` regenerates `wikidata-233.jsonl` in about 90 s.

## Results

**Real exchanges** (reduced d, which drops 20 bands in total from 233 blocks):

| corpus | blocks | n | d (min / median / max) | phases / d | Z / d | phases / (d log₂ n) | Z / (d log₂ n) | max power |
|---|---|---|---|---|---|---|---|---|
| Wikidata | 233 | 899,809–900,000 | 47,936 / 56,032 / 179,972 | 0.078 / 0.178 / 0.201 | 1.08 / 1.18 / 1.20 | 0.0039 / 0.0090 / 0.0102 | 0.0545 / 0.0596 / 0.0607 | 3 |
| prose | 6 | 446,176–899,981 | 168,222–382,761 | 0.27–0.30 | 1.27–1.30 | 0.0137–0.0155 | 0.064–0.069 | 7 |

- Ties are exactly d − 1 on every block, with no closures, because a BWT exchange is a single cycle.
- Phases are 0.143 d + 1,842 (correlation 0.92).
- The elementary step count is 1.29–2.08 d, which is the kernel's own step count.

**Synthetic.** Maximum Z / (d log₂ n), with mean phases / (d log₂ n) in brackets:

| input | value |
|---|---|
| random IETs, d = 2 / 8 / 32 / 128, n = 2⁶⁴ | 0.35 / 0.43 / 0.44 / 0.43 (0.19 / 0.35 / 0.40 / 0.41) |
| random IETs, d = 128, n = 2¹² → 2⁶⁴ | mean phase ratio rises 0.18 → 0.41 and flattens |
| BWT of random texts, 2¹⁶ | 0.063 (256-ary) to 0.094 (binary); phases / d from 0.004 to 0.50 |
| Fibonacci / Thue–Morse / periodic + noise text, 2¹⁶ | 0.14 / 0.11 / 0.13 |
| Fibonacci rotation, n ≈ 2.5·10¹² | 0.716 (limit 1/(2 log₂ φ) = 0.720) |
| k spliced rotors, k = 4 / 64, n up to 1.6·10¹⁴ | 0.61 / 0.62, rising towards the same limit as k(a + b) grows |
| exhaustive d = 3, n = 64 → 2048 | max phases 10, 12, 13, 16, 19, 20; Z / (d log₂ n) ≤ 0.70 |
| exhaustive d = 4 (n ≤ 128), d = 5 (n ≤ 48) | ≤ 0.67, ≤ 0.61 |
| hill-climb, d ≤ 8, n ≤ 2⁴⁸ | ≤ 0.675 (it never beat the rotors) |

The spliced rotors realise Θ(d log n): k rotors give d = 2k + 1 and k times the phases of one rotation. So the
d log n form of the bound is attained up to its constant, and no input here exceeds the d = 2 Lamé constant.

## What this does and doesn't show

- The bound is a theorem (Inenaga–Köppl). The ≈ 0.72 supremum is empirical: exhaustive only for d ≤ 5 at small
  n, and otherwise a random and hill-climb search with no proof of extremality.
- Real exchanges are BWT single cycles of about 900 kB blocks. Their phase count is a small fraction of d, so
  for acquisition by renormalisation the Zorich step count is not where a log n factor enters. It does not
  measure depth: phases are sequential here, and the phase-round parallelisation is T26/T27.
- T28 (18:25Z) asks for exactly the Wikidata column above: phases / (d log₂ n) is 0.0039–0.0102 (median 0.0090),
  smaller than the 0.02–0.05 on text, and prose sits at 0.014–0.016.
