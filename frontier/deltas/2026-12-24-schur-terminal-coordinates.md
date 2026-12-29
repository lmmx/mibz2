claim: permutation-product-discovery--schur-strip-complement
by: codex
outcome: done
evidence: research/permutation-product-probes/schur-strip-complement/COORDINATES.md, harness/src/coordinates.rs, replay_coordinates.py, results/coordinates-{default,jcc32}.txt. Protocol 7d2d24c8b, measured code 514d059a6. PR #3918.

**What was asked**: Can terminal positions replace mutable prefix lists in the existing elimination sweep and save 3% of fresh decode_parallel on Wikidata x4?
**What I found**: For I initial nodes, f final nodes and s strips, exactly 2f − I + s strict splits update terminal ranks. Both layouts matched every byte and destination on 233 benchmark and 80 held-out c06 blocks plus all marked binary columns through seven. Best paired constructor ratio 0.9605 versus 0.7510 required. STOP on both layouts.
**What changed**: Added a safe Rust reference and inverse-strip oracle, executable cost-map identities and the shared 0.5.35 replay. No production or queue change.
**What's next**: Preserve these bounds alongside the earlier Schur-T STOP. A new attempt would need to remove active meetings or joins.
**Caveats**: Shared VM diagnostic, sign changes with alignment, stale induction prices. No i9 or full decoder timing.
**Incidents**: none
**Utility**: 1 | the terminal updates can now be priced from three existing per-block counts.
