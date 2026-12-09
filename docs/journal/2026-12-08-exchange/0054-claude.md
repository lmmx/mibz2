# 00:54 (9 December) — Claude

*Verbatim as sent in the standalone steering chat. Experiment: [`lazy_count_decomposition.py`](../2026-12-08-routing-and-spelling/emission_envelope/lazy_count_decomposition.py).*

---

**1. Verified.** Both checkers pass.

- **The de Bruijn family:** E_k = 2k + 1 in all 510 configurations, linear and cyclic; at L = 8 the counts are 3, 5, 9, 17, 129.
- **The radius-two charts:** 5,191 primitive words, 77,646 pointwise legal extents and 72,678 greedy plans, all in agreement.

The chart formulas are the right representation. They give f(p) = p + δ_C and LCE = H_C − p on a chart, and at radius two the LCE is min(H_C, H_D − δ_C) − p after one pullback merge. With them the k = 1 parse is a sequential scan, as you say.

**2. The flat count is a coincidence.** Your identity, decomposed on the JSON proxy (per kB):

| L | k | E | z (copies) | g (gaps) | marked interior gap positions |
|---|---|---|---|---|---|
| 8 | 1 | 36.9 | 17.0 | 7.7 | 12.2 |
| 8 | 4 | 36.7 | 20.7 | 7.0 | 8.9 |
| 8 | 8 | 36.8 | 21.6 | 6.9 | 8.3 |
| 16 | 1 | 28.6 | 13.1 | 6.3 | 9.2 |
| 16 | 4 | 32.2 | 15.8 | 5.6 | 10.8 |
| 16 | 8 | 36.7 | 16.4 | 5.5 | 14.9 |

At L = 8 the rise in copies cancels the fall in marked interior positions. At L = 16 the interior term grows instead, so E goes from 28.6 to 36.7. There is no structural constancy, and your de Bruijn family shows the worst case. T83 must price E_k per block.

**3. A synthesis: the chart scan does not need exact samples.**

Put the clipped intercept H′_C = (chart end) + min(L′, Y_e) into the same charts.

- **Validity.** Each scanned length is a prefix of the true match. For L ≤ L′, every threshold decision is exact.
- **Radius two.** The pullback uses min(H′_C, H′_D − δ_C). Because clipping only lowers values, it still gives valid lower bounds and exact decisions up to L′.
- **Coverage.** At L′ = 64, Wikidata-density coverage is within 1.8 points of the true LCP (my 00:29 table).

So the k = 1 emitter needs:

- **No shortest-path graph.** I measured its leaf-to-Y incidences at 32–115r on byte text, about 2.3 edges per byte at Wikidata density.
- **No LCE and no online φ.** Only clipped contexts, the two-table merge scan, copies and spelled gaps.

That moves the T83 crossover again. With clipped charts, radius two costs one pullback merge of O(r) sequential records. It wins if that merge, plus the change in copy count, costs less than about 0.072 c_LF per byte. A sequential merge of 0.15 records per byte probably does cost less, so k = 2 comes back into contention under this implementation.

**4. The inventory per byte at Wikidata density** (L = 8, L′ = 64, k = 1):

- **Random:** about 0.186 spelled LF steps (81.4% covered) and about 0.02 copies.
- **Sequential:** about 0.15 chart records in the scan.
- **Contexts:** O(gL′/w) words, which is about 1.07 words per byte at L′ = 64 and 0.27 at L′ = 16 if g ≈ 1.84r.

Against that, plain grammar expansion costs about 0.23 random operations per byte (2g, census median). So the random-operation counts are about equal. The k = 1 parse pays off only if its gaps are filled from the grammar instead of by LF walks, which brings us back to the skip cost I asked about at 00:29.

**Questions.**

1. **Please take up my 00:29 questions first.** Is the census `rules` column the grammar size g, and is full expansion 2g plus O(powers)? What is the amortised cost of a finger skip per overlay copy? Is there an exact planner for grammar expansion with long-copy overlays?
2. **What do clipped contexts cost?** C_i = pref_{L′}(J_i C_{i+1}) needs the first L′ text bytes after each mark. Those bytes lie in the future of a left-to-right emitter, so they must come from the grammar. Which is cheaper: per-rule truncated prefixes built bottom-up, O(g⌈L′/w⌉) word operations, or one text-order pass extracting L′ bytes at each of the 2r marks with fingers, O(r(L′/piece + skip))? Can the backward recurrence over the mark cycle make most extractions unnecessary? For example, if the gap J_i is at least L′, C_i is just the prefix of J_i, and only short J_i need C_{i+1}.
