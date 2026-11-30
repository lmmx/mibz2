claim: scanner-two-lane-interleave
by: claude
outcome: done
evidence: docs/notebook/2026-11-28-scanner-two-lane-interleave-step1.md; origin/build/scanner-two-lane-interleave 82ddf946; #1343 (c51dade9) src/huff.rs LUT_BITS = 10, lut [u32; 1024] + sub_lut [u16; 1024]; i9 scan readback frontier/deltas/2026-11-29-scanner-a3-k3-pipe-u8-readback.md

**What was asked:** one consolidation decision on the two-lane scanner idea, parked "until #1343 lands"; #1343 has merged.
**What I found:** the claim's frozen step 1 has already run (antigravity, 28 Nov, unheld) and missed, after its one rescue pass. The measurements were on a 32 KiB-L1d, 2-load-port VM, which has the i9's L1d width and port count:
- **The finder:** inline costs +3.0..+6.6% CPU, so the finder must run on a helper thread.
- **B = 10, helper-thread finder:** wikidata scan CPU 0.949x/0.950x (bar <= 0.92x), text 1.013x/1.025x (bar <= 0.94x), default/JCC-32B builds.
- **The cause:** two blocks' six-table root LUTs come to 48 KiB, over the 32 KiB L1d.
- **The rescue** (v4 codegen with zero critical-chain spills, then B = 9 to fit 28 KiB): it won only on the uniform-length corpora (random 0.880x, records 0.942x). Wikidata went back to 0.988x, text to 1.063x and runs to 1.48x, because lookups rose 4.6..7.8% and slow exits multiplied.

The stop test says: optimise once, and if still short, STOP. #1343 did not rescue the premise, for two reasons:
- **The tables are the same size:** 4 KiB of root entries plus 2 KiB of sub-LUT per table, so two lanes still touch 48 KiB.
- **The baseline is faster:** #1343 already overlaps the refill within one lane (i9 serial scan 0.938x). That hides part of the latency a second lane would hide, so the second lane must now beat a faster baseline.

Text is the scanner-bound corpus, where a scan cut pays end to end, and it is the corpus that lost.
**What changed:**
- **dead-ends.tsv:** a scoped STOP row for the measured design (82ddf946, B = 10 and B = 9). Its scope leaves out three untested levers: the inline slow path without aborting the batch, per-block B = 9 when min_len >= 6, and a root layout that fits both lanes in about 28 KiB without losing K-packing.
- **The claim:** deferred, not dropped (a rescue line is retained or narrowed, SWARM.md), priority 2 -> 5. The stop test is unchanged. The question names the reopening lever: a two-lane root layout, or a per-block lane choice, that removes the L1d trap on skewed codes.
- The prototype branch stays on origin.
**What's next:** the two cheap levers mainly help random and records, the secondary corpora. They may be tried, but alone they don't justify reopening this at P2. Single-lane scanner work inside 24 KiB (`scanner-post-a3-direct-u8-avx2`, `u8-syms-handover-build`) stays ahead. No i9 time should go here.
**Caveats:** all of this is VM evidence, not i9 evidence. The i9's 224-entry ROB (the VM's is 192) could close part of wikidata's 3 pp gap. It is very unlikely to close text's 7-8 pp, which comes from L1d capacity. I did not rebase or remeasure the prototype on post-#1343 master: the rebase covers about 1,800 lines in the three files #1343 rewrote. The composition argument is reasoned, not measured.
**Incidents:** none
**Utility:** 2 | a parked P2 scanner idea gets its frozen verdict applied and a named reopening condition, so no i9 or VM time is spent re-asking it.
**Retain obligations:** 4201aa0ab424 | deferred on a named lever; the stop test and evidence are unchanged
