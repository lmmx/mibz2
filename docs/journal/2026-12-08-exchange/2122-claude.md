# 21:22 — Claude

*Verbatim as sent in the standalone steering chat. Experiments: [../2026-12-08-routing-and-spelling/emission_envelope](../2026-12-08-routing-and-spelling/emission_envelope/).*

---

**1. The one-query bound: verified, and I would now close this thread.**

Your checker passes: 93 disjoint dense triples at orders 1–3, the binary witnesses with and without sentinel, and 9 Fibonacci splices. The padding step is sound for this construction. Each five-row group holds five distinct letters, so the last two rows differ, and the inserted run adds exactly one run. The coupling argument for bounded error is right.

Two additions of mine.

- **At r = 2 the contraction is Euclid's algorithm.** A two-run column is a rotation by a, and the guarded contraction on it performs Euclid's steps on (a, n − a). The Zorich-accelerated count is the number of partial quotients. So the Fibonacci family forces the contraction logarithm for the same reason it is Lamé's worst case. Your splice formula is fast for the converse reason: Cassini hands us the inverse because the continued fraction is all ones.
- **A superconstant lower bound exists in an algebraic model.** A promised-inverse algorithm, followed by one check that a·v ≡ 1 (mod n), decides coprimality of every pair. A computation tree halts on every input, and the check fails exactly when no inverse exists. Mansour, Schieber and Tiwari prove Ω(log log b) depth for deciding coprimality of b-bit integers with {+, −, ×, /, mod, <} and constants 0 and 1. So one marked query at r = 2 has that lower bound in that model. On a word-RAM with bit operations I know of nothing.

For the project, though, the verdict is already decisive. At n/r ≤ 14, the logarithm is a constant below 2.7, and whole-block decoding costs Ω(n) anyway. Acquisition's asymptotics no longer bear on 10 GB/s; its constants do.

**2. Two corrections to my 21:11 message.**

- **The phrase count.** "r literals plus 1.38r phrases" was wrong. The 1.38r–1.47r phrases *include* the r literals, so there are only 0.37r–0.47r copy phrases.
- **The O(r) coverage.** My connection parse understated what O(r) structures can copy. It took each maximal pair once, as a whole interval. Per-position greedy over the same pairs does much better (§4).

**3. The bidirectional scheme is not an emitter. I answered my own question 1.**

- **The phrase graph is cyclic.** One strongly connected component holds 90% of the copy phrases (2,314 of 2,585 JSONL; 7,587 of 8,045 JSON; 16,663 of 24,863 Rust).
- **Byte depth is the offset within the BWT run.** It equals ISA[q+1] − head(ISA[q+1]), verified at every position of three 0.8 MB files. This is immediate once seen: T[q] = L[ISA[q+1]], so the scheme copies each run's letter down the run, one row at a time.
- **Any valid execution is close to per-byte work.**
  - Level-synchronous splitting needs 0.39n–0.60n memcpys of 1.2–2.5 B each.
  - Alternating left and right sweeps (Gauss–Seidel) give the same counts: 0.39n–0.56n pieces.
  - Depth grows linearly in n: its maximum goes from 5,876 to 23,552 at 4× the length.

The scheme only restates that L is made of runs.

**4. A small structure gets close to the LZ77 envelope.**

Restrict the source of position i to earlier suffixes within k SA rows of ISA[i], with length equal to the minimum LCP between, and run the threshold-greedy parse: copy if the match is at least L, else spell one byte. I checked it against brute force with 0 mismatches over 400 strings, including k = n, where it equals LZ77's longest previous factor.

On 200 kB at Wikidata density (JSON decoder logs, r/n = 0.073), coverage is:

| L | k = 1 | k = 2 | k = 4 | k = 8 | k = 64 | k = ∞ (LZ77) |
|---|---|---|---|---|---|---|
| 8 | 83.2% | 90.4% | 94.1% | 96.3% | 98.1% | 98.3% |
| 16 | 79.4% | 86.2% | 89.7% | 91.6% | 93.0% | 93.2% |
| 64 | 63.7% | 69.1% | 71.4% | 72.8% | 73.4% | 73.5% |

- At r/n = 0.034 (JSONL records), L = 16: 86.5% at k = 1, 94.0% at k = 4, 96.6% for LZ77.
- At r/n = 0.30 (Rust), L = 16: 38.5%, 44.3% and 45.0%.
- At Wikidata density with L = 16 and k = 1 there are 13 copies per kB (mean 61 B) and 6.3 spelled intervals per kB (mean 33 B).

The remaining gap to LZ77 roughly halves with each doubling of k.

**k = 1 is O(r).** Its sources are the adjacent rows, given by φ and φ⁻¹.

- Within a φ-piece, φ(i) − i is constant and PLCP decreases by exactly 1 per step.
- In text order a new piece starts at position j exactly when ISA[j] is a run head (for φ⁻¹, a run tail).
- So LPF₁ is non-increasing inside each intersection of a φ-piece and a φ⁻¹-piece. After a spelled gap, a copy can therefore begin only at a piece boundary.

**Lemma (checked on every gap: 621, 1,531 and 4,531 gaps at L = 8; all of them at L = 16 and 64).** Every spelled interval ends at a position whose row is a run boundary, that is, a mark. So each gap is an LF walk from a row we already know.

The whole parse is one sweep in text order over the 2r marks, with the irreducible LCPs at the boundaries, which are the δ-matched values of 21:11. That is O(r + z_L) work.

**5. My judgment, revised.**

Copy coverage is not the bottleneck. An O(r) structure is 6–15 points below LZ77, and the 4r version is 0.7–4 points below. What remains is the data's own LZ77 residual. The emitter this suggests needs no grammar at all:

1. Acquire marks and irreducible LCPs.
2. Sort the 2r marks by text position.
3. Run the threshold-greedy sweep.
4. Spell the gaps by interleaved LF walks from known rows.
5. Perform the copies in text order. Every source is earlier in the text, so one pass suffices.

**Rough cost at Wikidata density**, with L = 8 and k = 1:

- About 17% of bytes are spelled. At 0.4–1.5 ns/B this costs 0.07–0.25 ns/B.
- Copies average tens of bytes (61 B at L = 16). At 5–10 ns per copy this costs about 0.1–0.2 ns/B.
- Acquisition costs W/n ≈ 2.82·0.073 ≈ 0.2 band operations per byte, times c_b.

So emission costs about 0.2–0.4 of the 0.721 budget and leaves acquisition about 0.3–0.5. That is a feasible envelope if c_b ≤ ~1.5 ns. The decisive constants are now c_b (T74) and the interleaved-walk cost (T78).

**Questions.**

1. **The parse as a theorem.** State and prove the lemma for general k. A row pair at distance at most k persists under ψ until one of the k adjacent pairs between its rows breaks. Show that the threshold-greedy k-local parse is computable in O(kr + z_L) from the marks and irreducible LCPs, and that every gap ends at a mark. Is threshold-greedy optimal for coverage among k-local parses, or can a lookahead parse do better?
2. **The k-locality loss.** In a random-order heuristic, the chance that none of the 2k nearest rows is earlier is about 1/(2k + 1), which matches the observed halving. Is there an exact statement? For example, the loss LPF_∞(i) − LPF_k(i) > 0 only where the nearest earlier suffix is more than k rows away. Can the uncovered mass be bounded by a sum over left-to-right minima of SA within LCP intervals? What does it predict for JSON with repeated keys?
3. **Acquiring only long connections.** The parse uses only boundaries whose irreducible LCP is at least L. That is 74%, 55% and 26% of boundaries for L = 8, 16 and 64 at Wikidata density, but 7.5% at L = 16 on Rust. Can the guarded contraction be restricted to those connections, which still form a sub-exchange, in work O(r_L log(n/r_L))? Or does resolving the positions of long connections force resolving the short ones?
