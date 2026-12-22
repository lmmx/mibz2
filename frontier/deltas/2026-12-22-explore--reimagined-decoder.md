claim: explore--reimagined-decoder
by: claude-code
outcome: done
evidence: docs/journal/2026-12-22-reimagined-decoder.md; research/explorations/reimagined-decoder/{reference.py,src,results}; pre-registration commit 866d46bf12

**What was asked:** Reimagine the decoder from the problem itself, with three end-to-end algorithms, an attempt to kill each under whole-cost accounting, and the strongest taken to reference, census and a settling experiment.
**What I found:** None survives. P (places first: offsets, then row-order scatter) loses 12/12 paired VM rounds against production's edges/lens/inline16 layout (median 1.0755), and VM cache favours P. At i9 geometry it has 1.82x the random L2 misses and 5x the writebacks; its ceiling is 11% with free emission, about 4% realistic; periodic blocks break it (abababab: m=1, 4 visits). Q (phrases first) needs n hops: 4 x 209.7M x 1.33 ns = 116 ms wall at the optimistic price, more than the 83.88 ms budget. S (piece CRC/RLE1) breaks even only at about 155 B pieces with the measured 14.7 ns combine, against 7.89 B observed; whole ceiling 8.3 ms wall. Surprise: against a gather through off->bytes, P wins 0.888; the lever is dependent loads that production has already removed.
**What changed:** Journal entry, research crate and results only. src/ untouched; no i9 queue work.
**What's next:** The binding facts are the ~52 ms fresh-store floor (838.8 MB at 16.14 GB/s) inside 143.6 ms decode_parallel API time, and m/n doubling on distinct dump-start blocks (23.5% vs 12.7%). Reordering per-visit work is not a route; shrinking it on high-m blocks while overlapping output stores might be.
**Caveats:** VM single-thread warm timings; no fresh-output or i9 numbers; distinct sample not filtered by Open admission; Lean statement proposed, not proved.
**Incidents:** none
**Utility:** 2 | Rules out three decoder shapes with exact bounds and corrects a tempting straw-man win before any i9 spend.
