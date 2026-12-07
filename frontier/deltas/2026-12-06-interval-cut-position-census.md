claim: grothendieckian-synthesis--interval-cut-position-census
by: claude-code
outcome: done
evidence: research/synthesis/interval-cut-position-census/README.md; research/synthesis/interval-cut-position-census/checker/{prep.cpp,cut_census.cpp,cut_select.py}; research/synthesis/interval-cut-position-census/data/{census-train.tsv.xz,census-heldout.tsv.xz,selection-train.txt,verdict-heldout.txt,half-cut-heldout-reproduction.tsv,SHA256SUMS}; frozen protocol 9456eec6, training selection committed 95ccb536 before held-out

**What was asked:** The census that the interval-cut lead requires before any emitter work. Over cut positions and nested cuts, choose a cut by a rule using run-pass features only, frozen on the 117 training blocks. Judge it once on the 116 held-out blocks under the guards: absolute displaced Open visits and strip visits side by side, every nested level charged against the original Open baseline.
**What I found:**
- **Verdict: EARNS EMITTER TEST.** The chosen `fixed:GF:1:4` keeps rows [n/16, 4n/16), snapped to F-bucket boundaries. On held-out it displaces **9,742,899 of 13,525,480 Open visits (72.0%)** at **8,870,593 strip visits (0.910 per displaced visit)**. All 116 blocks displace at least 64.5%. Training gave 71.4% at 0.929. Thresholds: 20% of V0, S ≤ Δ, and 90% of blocks at ≥ 10%.
- In every block the chosen interval is exactly the rows whose **first byte** is `"`…`0` or `"`…`1`: quotes, punctuation and low digits. It is a union of single-byte context intervals, read from the histogram alone.
- At equal displacement, the arbitrary half cut of #2597 costs 13,341,433 strip visits (1.476 per displaced visit). The census cut needs **33.5% fewer**.
- Side by side: residual Open visits plus strip visits come to 12,653,174, only 6.4% below Open. The cut changes the **shape** of the dependent reads, from four long lanes to 3.78M residual visits plus about 1.5M independent short paths (mean 5.74 steps). It does not change their number.
- GUID region, as the lead requires: the hyphen and the digits 0/1 are kept, so GUIDs are fragmented, not bypassed. GUID Open visits fall from 4,193,211 to 836,223 at 3,524,254 GUID strip visits (1.050 per displaced visit), against 0.837 outside GUIDs. The half-cut anchors of the lead are reproduced to within 0.01%.
- Neither the proxy scores nor the nested suffix chains reached the admissible frontier. Nested exit names refine the direct residual's runs (small-case finding, Amendment A1), so nesting also pays a finer alphabet.
- Checks: C1 22.4M small-case comparisons, 0 mismatches. C2 reproduces all six per-block fields of #2597's half-cut table on 116 blocks (4,486,215 / 13,341,433). C3 every candidate on 6 blocks, 0 mismatches.
**What changed:** Record, checkers and data under `research/synthesis/interval-cut-position-census/`. The programme lead now names the chosen cut.
**What's next:** The emitter consumer test for **this cut only**, registered before timing per the lead: the prebuilt exit-named residual of `fixed:GF:1:4` (9k–31k letters per block, 10.4 MB spelling pool on held-out) fed into the actual slab emitter, paying placement, mark transport, word expansion, RLE1 and CRC, with no free offsets. No saving closes the form. A saving bounds the builder's 8.87M visits on about 1.5M independent paths.
**Caveats:** Structural counts only. No timing, constructor cost or decoder claim. Comparing a strip visit with an Open visit is a structural admission, not a cost equivalence.
**Sensed:** none
**Incidents:** none
**Utility:** 3 | Replaces the arbitrary half cut with a census-chosen, held-out-confirmed cut, the punctuation context interval, at a third fewer queue-building visits for slightly more displacement. This earns and scopes the emitter test.
