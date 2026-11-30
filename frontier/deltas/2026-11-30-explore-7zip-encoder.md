claim: explore
by: claude
outcome: done
evidence: docs/notebook/2026-11-30-explore-7zip-encoder/ (rule.txt frozen before data, harness.py, analyse.py, table.txt, slots.py, slots.txt, census/, sha256.txt); rows.jsonl sha256 21244a86a88c0faa0026a29eb50e9860a701e24cb01e9d02951dc5acb920b444; master 78ce5166

**What was asked:** take one. `frontier-damage-hardening` was acquired by a sibling seconds before me, and only explore was takeable. I probed encoder provenance that is not on the map: 7-Zip 23.01's BZip2 encoder (`-mx=9` splits blocks when the halves compress smaller), beside bzip2, lbzip2 and pbzip2, on 48 MiB text and binary tars.
**What I found:**
- *Correctness:* 20/20 cells (2 corpora x 5 encoders x t = 1, 4) are byte-exact. lbzip2 writes 18-19-bit codes, beyond libbzip2's 17-bit cap, and they decode exactly through the 2nd-level SubLut. 7-Zip writes blocks with 2-5 tables.
- *Shape:* 7-Zip `-mx=9` turns `bin` into 333 blocks, 265 of them split pieces of ~14 KB that come in consecutive runs. lbzip2/pbzip2 put a ~600 B runt after nearly every full block (44/100), so they alternate.
- *Frozen verdict:* both 7-Zip settings are null everywhere. MATERIAL only for `bin` lbzip2 at t = 1 (1.327 [1.219, 1.330]) and t = 4 (1.144), and `bin` pbzip2 at t = 1 (1.241). Text is null for every encoder.
- *After the data, descriptive (7 rounds, medians):* the t = 1 penalty is a harness artefact. `bzcat` defaults to 2 slots/thread; at production's 4, lbzip2 is 0.975x. At t = 4, s = 16 (production) lbzip2 is still 1.158x, and at s = 32 it is 1.005x. 7-Zip is 0.987x at s = 16.
**What changed:**
- *New:* notebook note `docs/notebook/2026-11-30-explore-7zip-encoder/`, with scripts, rows and the census crate.
- *Claim:* an "Observed" paragraph in `runt-exempt-window-rows`. Runt alternation, not runt count, sets the dilution, and the claim's `RUNT_ROWS = 1_200` rightly leaves 7-Zip's grouped 14 KB pieces unexempt.
- No new claim, because consolidation pressure is elevated. No code was touched.
**What's next:** `runt-exempt-window-rows` has a second, sharper corpus: a binary tar re-encoded by lbzip2, at about +16% at production t = 4 on the VM against Wikidata's 3-5%. Whoever admits it can use that as a guard or headline cell.
**Caveats:**
- VM only. The frozen CIs are wide (VM noise). The slot table has no CIs.
- The 7-Zip null is for one-thread encoding of these two corpora.
- When timing with `bzcat`, pass `SLOTS = 4 x threads`. No bench or `.just` recipe calls it.
**Incidents:** none
**Utility:** 2 | a sharper runt-dilution corpus for the waiting claim, 7-Zip provenance cleared for correctness and cost, and a timing pitfall in the `bzcat` example named.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** five times the blocks for no cost, while 44 tiny runts cost 16%. **Friction:** none.
