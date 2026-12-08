claim: permutation-product-discovery--derived-acquisition-by-composition
by: claude-code
outcome: done
evidence: frontier/atlas/products/2026-12-06-derived-acquisition-by-composition.md; research/permutation-product-probes/derived-acquisition-by-composition/INVESTIGATION.md; research/permutation-product-probes/derived-acquisition-by-composition/data/SHA256SUMS; registration cc82c948

**What was asked:** Campaign lead 4. Does composition `D_v∘D_w = D_{η(v)w}` make deep derived columns cheaper to acquire, by deriving inside a shallow derived column rather than from `L`, along an 8-level context path and over a 16-target trie, with each level cheaper than the last?
**What I found:**
- Exact on 116/116 held-out Wikidata blocks (E0 exact, 0 mismatches across every product in both metrics).
- D1 FAIL: chain to depth 8 costs `0.9818×` direct in `E_sub` (`0.1465 n` vs `0.1492 n`); `0.4834×` in `E_hop`, whose best arm (`0.2351 n`) is still dearer than direct `E_sub`.
- D2 FAIL: the first level is 83% of the chain; levels 2–8 together cost `0.0245 n` but follow rows dropped, not a geometric law.
- D3 FAIL: the trie over the 16 widest 4-grams costs `0.7825×` the direct sum in `E_sub` and equals first-letter factoring (`0.9966×`).
- Mechanism: eliminating the target's complement costs `1.7–2.1` steps per `L` run whatever the target's depth, so composition removes everything except the first derived column.
**What changed:** frozen registration, probe crate (engine copied verbatim from depth-one-routing-acquisition), raw per-block TSV, summary and manifest, INVESTIGATION.md, Atlas product receipt, dead-ends row.
**What's next:** The first derived column is the whole acquisition cost; obtaining it without eliminating `L` is the open item (composition note §3; leads 2–3). Untested: a target-driven union root `A_U` eliminated once, then split; under the 6 December amortisation-barrier direction, leads 0 and 0b come before any such constructor variant.
**Caveats:** Exact operation counts in the registered band-elimination model; context intervals and spelling uncharged; steps are not time; not a lower bound for other constructors.
**Incidents:** none
**Utility:** 3 | Settles lead 4 in the band model: composition makes deeper columns nearly free but cannot touch the first level, which carries 83% of acquisition.
