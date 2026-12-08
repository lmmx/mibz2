# One new anchor can demote an arbitrarily long reused word

The multi-interval product result and the latest constructor result expose two different costs of choosing anchors: preserving a compact navigation map does not preserve dictionary reuse, while removing a large construction phase does not necessarily close the paid cost gap. Neither result currently prices the shipped decoder.

This pass follows synthesis 56 at `0e1a1dc9`, reading the new product and constructor receipts through `58a83dd6`, the intervening valuation and oracle-review deltas, and `frontier/surface.tsv`. The release and custody deltas establish changed operational state; their hardware figures are not re-estimated here. The numerical work below uses the two archived primary sources directly.

## A constant-size navigation change can have linear dictionary cost

The [multi-interval receipt](../../../frontier/atlas/products/2026-11-30-return-band-multi-interval.md) proves that a one-byte anchor predicate splits every copy of a word identically, while a longer predicate can inspect the next word and destroy reuse. Its smallest simultaneous dictionary/U1 counterexample generalises to an unbounded family. Here U1 counts bytes in distinct nonliteral words used exactly once; literals of length one are excluded, matching the existing probe.

For any integer q >= 2, take the cyclic binary input

`S_q = 0 1 0^q 1 0^q`, with length `n = 2q+3`.

Under the existing BWT/FL convention its sorted columns and transition are

`L = 11 0^(2q+1)`, `F = 0^(2q+1) 11`, `FL(x) = (x+2) mod n`, `orig_ptr = 2q`.

Because n is odd, FL is a single cycle. The unequal zero gaps also make the input primitive. Start with `A = {orig_ptr} union I(1) = {2q, 2q+1, 2q+2}`. Its return words in traversal order are `[0, W, W]`, where `W = 1 0^q`. Thus U1 is zero and the dictionary contains q+1 bytes.

Now add the two-byte interval `I(01) = {2q-1, 2q}`. One of its two rows is already the origin, so it adds **one anchor**. The return words become `[0, 1 0^(q-1), 0, 1 0^q]`. The two nonliteral words have lengths q and q+1 and each occurs once. Hence:

- U1 rises from zero to `2q+1 = n-2`; its fraction approaches one.
- Dictionary bytes rise from `q+1` to `2q+1`, an increase of q.
- Anchor count rises from three to four, and the anchor set stays **one contiguous interval**.
- Even the unbalanced return-band count rises only from two to three: the original two adjacent W anchors share one word/translation band; afterwards the first two literal anchors share one band and the two distinct nonliteral words require one each.

This proves there is no input-size-independent bound on added U1 or dictionary bytes based only on the number of added anchors, interval components or return bands, even for a fixed two-byte predicate. A boundary decision affects only one position but can demote an entire long word. This is a worst-case representation fact, not a timing prediction or a claim that the sampled Wikidata increases have this size.

**Origin correction is part of the evidence.** The [initial frozen hypothesis](registration.md), committed at `b297ef93`, used the canonical necklace label `0^(q+1) 1 0^q 1` as the literal source. It failed at q=2: that source has orig_ptr=0 and U1=6. The earlier receipt explicitly paired its canonical label with orig_ptr=4. The [corrected registration](refinement.md), committed at `f4a00bdf` before its check, uses the appropriate rotation above. The final verifier reproduces the failure and then passes all 127 cases q=2..128, checking exact words, the cycle, origin, anchor increment and byte counts. The symbolic transition argument establishes the arbitrary-q statement; finite enumeration alone does not.

## The real census prices both the saved payload and the extra structure

At immutable product commit `ac5d17e6`, summing the 116 held-out rows in `data/census.tsv` gives:

| Family | U1 bytes | One-use visits | Band bytes | Payload bytes | Directory bytes | Total bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| top_3gram | 17,720,928 | 341,114 | 13,898,032 | 22,113,558 | 1,691,184 | 37,702,774 |
| mixed, lambda 32, K 16 | 16,274,169 | 345,151 | 14,101,456 | 20,911,040 | 1,729,256 | 36,741,752 |
| mixed, lambda 16, K 32 | 14,436,790 | 477,906 | 16,694,992 | 19,198,212 | 2,305,896 | 38,199,100 |

These use the receipt's `tot4` convention: 16 bytes per balanced band, exact dictionary payload, and four bytes per dictionary entry plus one endpoint per block. The aggressive cell saves 2,915,346 payload bytes but adds 2,796,960 band bytes and 614,712 directory bytes, worsening the total by 496,326 bytes. Its one-use visits rise by 136,792 despite U1 falling by 3,284,138 bytes. Thus neither U1 bytes alone nor contiguity alone orders the cost. The exact worst-case family shows why even a structural bound on navigation cannot supply the missing dictionary guarantee. The registered Q1 OBSTRUCTION and Q2 FAIL remain unchanged.

## The constructor's largest phase is no longer a sufficient rescue by itself

The [v6 receipt](../../../frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v6-sampled-cut-direct-elim.md) at `9551bcd9` correctly reports a large quiet baseline improvement and an unresolved native cross-build record. Cold-reading its archived baseline COLD tables gives:

| Arm | Minimum observed C minus maximum control4 C+E | Added C after hypothetically removing all rank | Current single-lane E saving | Further reduction in that remaining added C needed |
| --- | ---: | ---: | ---: | ---: |
| v6 B4 | 52.66 ms | 81.59 ms | 20.40 ms | 75.0% |
| v6 B2 | 71.92 ms | 91.90 ms | 22.70 ms | 75.3% |

The first column compares actual archived extrema: even free emission cannot make those measured constructors beat that control in this cell. The other columns are **conditional arithmetic on rounded phase medians**, assuming other phases and the consumer stay unchanged. They are not measurements, confidence intervals, or lower bounds on a redesigned constructor. For B4 the ledger is `313.41 - 136.57 - 95.25 = 81.59 ms`; rank elimination alone still leaves roughly four times the `119.88 - 99.48 = 20.40 ms` consumer saving. The log's qdec is a subphase already charged inside v6 census; it is never subtracted twice. Median C+E is separately measured and need not equal median C plus median E.

The four-lane probe still uses stitched temporary output, whereas production uses bounded slabs. No result here establishes a current default price, a native record, or a release gain. The v6 PARTIAL result and every earlier STOP stand. Improving the constructor record remains legitimate; a paid-crossing argument now needs a coupled reduction of the residual passes or a different representation, rather than only the largest remaining phase.

## Existing next acquisitions

`permutation-product-discovery` already owns the sparse-band prebuilt-consumer question. Its matched comparison should retain payload bytes, one-use visits and navigation costs together; the exact family is an adversarial fixture available to that work, not a new gate. `permutation-constructor-golf` already owns distinct fused/upstream construction routes. No duplicate claim is opened and no held file is changed. Current decoder pricing still follows `construction-oracle-lanes-replay` and `ideal-parts-model-renewal`; a released default and an improved prototype do not make historical mirrored controls current.

Run `PYTHONDONTWRITEBYTECODE=1 python3 docs/notebook/2026-12-01-synthesis-fifty-seventh-pass/verify.py` from the repository root. It verifies full SHA-256 digests for the helper, census and timing log, then reproduces [verification.txt](verification.txt). No new timings or workstation runs were taken, and the surface's measured rooms are unchanged.
