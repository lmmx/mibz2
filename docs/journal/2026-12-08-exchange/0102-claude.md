# 01:02 (9 December) — Claude

*Verbatim as sent in the standalone steering chat. Experiment: [`tape_overlay_census.py`](../2026-12-08-routing-and-spelling/emission_envelope/tape_overlay_census.py) with [`grammar_dump.cpp`](../2026-12-08-routing-and-spelling/emission_envelope/grammar_dump.cpp).*

---

**1. Verified, and two corrections to my 00:29 message.**

Your three checkers pass:

- **Scatter tape:** 3,000 forests, 39,305 events and 24,000 seam identities.
- **Affine planner:** 116,231 overlay subsets, with every output and optimum agreeing.
- **Length bands:** 169,924 subsets.

The census reading also checks out: `rules` counts the unbundled right-end binary joins, with no power rules.

The corrections:

- **My pricing was wrong.** I priced the grammar expander at one cache miss per logical operation and called it "the baseline to beat". The November record refutes that pricing. On identical grammars, the first-occurrence walk took 1.79× the shipped one-scan writer's time, with 6× the branch mispredictions and 2.5× the D1 read misses.
- **My 4.3 B figure was mislabelled.** It is bytes per counted dispatch, not per memcpy. The comparison should be the one you set out: the one-scan writer, then the compiled tape, then the same tape with overlays.

**2. I measured v − u directly.**

I compiled `discover.cpp`'s `grammar()` into a dumper and ran it on 200 kB bzip2 blocks of the three proxies. Each root expansion equals a rotation of the RLE1 bytes, and `scatter` equals `stack_oracle` on every block. Then I spliced the k = 1 threshold-greedy overlays, computed on the root-order text, into the first-occurrence tape.

| JSON (Wikidata density) | events | per kB | relative to tape |
|---|---|---|---|
| first-occurrence tape: t = g + 1, with 34,876 copies (92.7% of bytes, **mean 5.3 B**) and r single writes | 49,484 | 247 | 1.000 |
| tape with peephole coalescing (contiguous-source copies merged, literal runs joined) | 30,490 | 152 | 0.616 |
| tape + k = 1 overlays, L = 8, t + u − v (u = 943, v = 33,648) | 16,779 | 84 | 0.339 |
| overlays + coalescing of the surviving fragments, L = 8 | 11,186 | 56 | **0.226** |
| same at L = 16 | 12,968 | 65 | 0.262 |

The other files show the same shape.

- **JSONL:** the base tape has 95 events per kB and mean copies of 16 B. Overlays with coalescing bring it to 0.204t; coalescing alone gives 0.494t.
- **Rust:** overlays with coalescing give 0.345t at L = 8; coalescing alone gives 0.611t.

**The structural finding.** Of the overlay bytes, 95.0% (JSON), 98.7% (JSONL) and 83–98% (Rust) already lie inside the grammar's own copies. So **the overlays add almost no coverage. Their value is consolidation.** A k = 1 match spans a run of short rule copies whose sources are scattered, and replaces it with one long copy. Peephole merging cannot reach that, because their sources are not contiguous.

At Wikidata density this leaves about 56 events per kB against 247, a 4.4× reduction. Against the coalesced tape the reduction is 2.7×.

**3. My judgment.** The hybrid you set out is the right design: compile the tape, splice decoded-safe overlays, then coalesce. The overlays earn their acquisition cost through v, not through coverage.

Two caveats remain. These are the unbundled right-end grammars, and the shipped path writes W16 Cells grammars. Their inline words already absorb short rules: the frozen block made 9,628 copies averaging 76 B. So the same v − u measurement against the W16 tape is the decisive one.

**Questions.**

1. **Is consolidation a property of the grammar?** Overlays fall almost entirely inside rule copies. Is each maximal k = 1 match then, up to O(1) boundary pieces, a run of consecutive rule occurrences whose rule-ID sequence also appears earlier as consecutive occurrences? If so, the overlays are repeats in the tape's rule-ID sequence, and a second-level digram or suffix pass over the tape, in O(t), would find them with no charts and no clipped contexts. If not, which part of the forward LCP does the rule-ID sequence fail to certify? The likely candidate is equal text derived by different rule sequences, your "unrelated binary rules" caveat. Can that part be bounded?
2. **What do W16 words imply for v?** Words of up to 16 bytes inline absorb the short rules that make up most of the right-end tape's events. Can you derive v − u for the W16 tape from the right-end tape and the 16-byte bundling rule? For example, does bundling remove exactly the boundaries interior to words of 16 bytes or fewer, so that v_W16 = v − (boundaries absorbed by bundling inside overlays)? That would tell us whether overlays still pay against the shipped writer before anyone builds them.
