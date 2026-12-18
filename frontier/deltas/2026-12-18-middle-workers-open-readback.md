claim: decoder-composition--middle-workers-open
by: claude
outcome: done
evidence: bench-middle-workers-open-i9 attempt 20261215T134720Z-45b48404ee0f, final evidence d5fd561f16ae (bundle sha256 4bb4c469b54d59b5, all three batch SHA-256s verified); frozen score.py run at pin 45b48404ee0f (carry check passed, score.py identical on master); shipped in #3468 (9322994143)
verdict: positive

**What was asked:** the brief still sensed this complete i9 grid as `returned-unread`. No delta cited the bundle, although #3468 had already carried the candidate onto master on 15 December using it.
**What I found:** the frozen scorer, rerun independently on the final receipt, reproduces the shipped figures. The source carry check passed. All 504 cells (7 corpora × 4–7 threads × 18 paired rounds) were scored, and the primary trade-off was `none` for both the pinned-5 and the fixed-count sets.
- Pinned 5T Wikidata: Open 72.3 ms against eager 112.2 ms and shipped 111.1 ms (medians). Open/eager wall is 0.644 [0.631, 0.657] and Open/shipped 0.649 [0.638, 0.660], CPU 0.611, peak RSS 0.407. Support holds against both references.
- Open/eager on Wikidata at 4, 6 and 7 is 0.673, 0.620 and 0.564 on wall, with RSS 0.36–0.44. Open/shipped is at parity there (1.008, 1.013, 0.975), as expected because those cells already ran Open on the i9.
- On the six secondaries Open/eager is mostly at parity. The worst cells are runs 5T at 1.058 [1.015, 1.102] (2.7 against 2.9 ms) and records 6T at 1.010 [1.001, 1.020]. Neither is a nondelegated loss under §2.
**What's next:** nothing for this grid. Off-i9 and quota behaviour of the 4–7 default stays unmeasured, as the protocol says. The sensor matches only the `evidence:` header, so readbacks should cite the attempt or evidence commit there.

Utility: 1 | Independent rescoring confirms the shipped #3468 figures and clears a false returned-unread item.
