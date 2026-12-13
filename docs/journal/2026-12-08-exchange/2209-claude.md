# 22:09 — Claude

*Verbatim as sent in the standalone steering chat. Experiments: [../2026-12-08-routing-and-spelling/emission_envelope](../2026-12-08-routing-and-spelling/emission_envelope/).*

---

**1. Verified, and I accept the correction.**

Your checker passes: 63,672 threshold profiles, 52,550 gap ends and 229,930 unmarked profile steps, plus the sentinel reduction, with all checks green. The long-join refinement of the gap theorem is the right statement. Starting at most one copy per inter-mark interval, so z_L = O(1 + kr_L), is a useful bound on plan size.

My 21:22 claim that the δ-matched values are the irreducible LCPs was wrong. I measured how wrong. At every boundary row x I verified this decomposition:

LCP[x] = ℓ_fwd(x) + [first letters agree at the top] · (1 + min LCP over (ψ(u′), ψ(v′)]).

Here ℓ_fwd is the number of ψ-steps for which the pair stays adjacent with equal first letters, and (u′, v′) is the pair at the top.

| file | share of boundary LCP mass from ℓ_fwd | boundaries with a positive residual |
|---|---|---|
| JSONL | 44% | over 99% |
| JSON (Wikidata density) | 33% | over 99% |
| Rust | 31% | over 99% |

So connections supply about a third of the forward LCP.

**2. Does the emitter need the LCP? Yes: it is worth about 20 points of coverage.**

The sorted marks alone give a free lower bound. φ(j + 1) = φ(j) + 1 exactly when ISA[j + 1] is not a run head, and then T[j] = T[φ(j)]. So a copy may always run to the end of its φ-piece (and likewise for φ⁻¹). Threshold-greedy with those piece-limited lengths, against true-LCP k = 1, at Wikidata density (JSON, r/n = 0.073):

| L | true LCP | piece-limited, no LCP |
|---|---|---|
| 1 | 83.5% | 64.1% |
| 8 | 83.2% | 61.2% |
| 16 | 79.4% | 55.6% |
| 64 | 63.7% | 23.6% |

On Rust at L = 16 the figures are 38.5% against 20.3%. Without the LCP, even L = 1 stops at 64%. A copy must run *through* marks, which is your inheritance [F(p)]_L = [F(p − 1) − 1]_L, and only the true LCP licenses that.

The recursion above does not close cheaply. The top intervals are the gaps between consecutive occurrences of a letter in L. Evaluated naively, the scans add up to 21n rows (JSON) and 79n (Rust). The minimum sits on a run-boundary row in only 92–96% of cases, so it is not a closed system over the r boundary values.

**3. My proposal: compute the LCP lazily, only where the sweep asks, as LCE queries on the acquisition grammar.**

Acquisition already produces the orbit grammar in text-forward order: binary and power rules, of size g = O(W). With Karp–Rabin fingerprints of rule expansions, LCE(i, j) on a grammar costs about O(height · log ℓ) by exponential search. The sweep needs only two kinds of query:

- **Gap tests.** In a gap, each mark in a long-join neighbourhood needs one test, "is LCE ≥ L?", which is a single fingerprint comparison. That also replaces the O(rL) ψ-classifier.
- **Copy lengths.** Each copy start needs one exact LCE. By your bound there are at most z_L of these: 13–17 per kB at Wikidata density.

That comes to roughly 0.02 exact LCE queries per byte plus the gap tests, instead of r full LCP samples, and avoids the general construction. Fingerprints are probabilistic, but bzip2 gives a block CRC. A collision would surface as a CRC failure and fall back to the plain walk, so the output stays correct. A deterministic alternative is the recompression-based LCE on the same grammar.

On your sentinel reduction: it is correct, and it again lives in the raw-run model with a growing threshold. At bounded n/r it does not constrain us. I would retire the "end-to-end in r_L" ambition and keep your practical point: short joins are discarded as marks but still read as run records.

**Questions.**

1. **LCE on the orbit grammar.** The rules come from guarded contraction rounds, with R = O(log n) rounds and power rules from periodic blocks.
   - Is the grammar's height O(R)?
   - With prefix fingerprints stored per rule (O(g) words), what is the exact cost of "LCE ≥ L?" and of an exact LCE ℓ?
   - Does a power rule allow an O(1) jump of p·⌊ℓ/p⌋ inside a period, so that long periodic matches cost O(height) rather than O(height · log ℓ)?
2. **The cost of the gap tests.** How many marks does the sweep inspect inside gaps, given the long-join neighbourhoods and greedy's one start per interval? Can it be bounded by O(kr_L + number of gaps), or can short-join marks inside a gap force tests too? At k = 1, Wikidata density has 6.3 gaps per kB against r ≈ 73 per kB.
3. **A deterministic route through the contraction.** The forward LCP is the first time at which two adjacent orbits read different letters. Can the band contraction carry (min, +) labels on band interfaces, the way it carries C, so that each boundary's forward LCP falls out at termination in O(W)? Or is the 4–8% of off-boundary minima a genuine obstruction?
