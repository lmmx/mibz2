claim: instruction-count-ideation
by: claude-code
outcome: done
evidence: docs/journal/2026-12-18-instruction-count-ideation-round3.md; research/explorations/instruction-count-ideation/ (harness/, census.patch, census/, elim-screen/, screen/, results/) at master ebe048eaf6; corpora/wikidata.bz2 SHA-256 82f65ace (built from bench-data windows; the dump URL now answers 404); frontier/dead-ends.tsv row

**What was asked:** one bounded ideation round on instructions per output byte in induction, spelling and evacuation, the MTF front and pass 1. At least fifteen ideas, each against its nearest dead end, screened with the compute projector, with the four blind-spot checks (emission order, register pressure, exactness, and branch-misprediction exposure) on survivors, and a registration PR per survivor.

**What I found:** Callgrind on one warm `decode_block` puts block 85 at 11.48 Ir an output byte (blocks 81–99: 12.37). Induction is 3.11 (elimination 1.85), the front 2.05, pass 1 1.92 and spelling with evacuation 1.97, so the 8.5% floor is about 0.98 Ir a byte. A census of all 233 Open blocks found 2.67M elimination steps: 37% equal-width, 27–28% with an empty word, and 47% of same-type steps in runs of five or more. Sixteen ideas and one bundle went through `projectors compute`, at block 85's stage counts, 3.0 IPC and 4.9 GHz. The best single idea projects 0.68 of the floor at full conversion. `model-calibration` had not landed, so every projected gain is provisional.

**Blind-spot micro-screen:** a copied kernel of the shipped elimination step ran with arms checked exact against a verbatim copy on all 233 blocks. Unchecked indexing cuts its instructions 35.6%, and its time ratio is 0.999 (default) and 0.994 (32B-aligned). Zorich batching of same-type runs gives 1.27 and 1.25. A branchless step removes 45% of the modelled mispredicts and gives 1.46 and 1.49. Tails carried in registers give 1.05 and 1.04. The step is bound by its dependent link chain. Instruction cuts there do not convert, and branch prediction helps it.

**Verdict:** zero survivors, each recorded with its reason in the journal's table. Four were killed by measurement (I1, I2, I3, I7) and eight on the floor at full conversion (I5, I6, M2, M3, M4, P1, S1, S2). Three were killed by existing rows that had already measured them (M1: row 57; I4: rows 158 and 171; S3: rows 34 and 176), and one (P2) because its work only moves into wiring (row 141). The bundle is not a mechanism. One dead-ends row covers the measured family. No registration PR, no prototype, no i9 recipe.

**For model-calibration (its holder owns research/projectors):** at a fixed issue rate the compute projector gives −5.75% of a decode for the unchecked step, which is measured at zero. A stage whose critical path runs through stores that later loads read is invisible to `t_issue`. Treat instruction cuts in Open's elimination as zero until a chain term exists.

**What would reopen it:** fewer steps or fewer link round trips a step in the elimination, or a mechanism that removes most of a stage. Only induction (17%) and spelling (17%) are large enough in time for part of them to clear 8.5%. The front and pass 1 fusions are recorded dead, and pass 1's measured lever waits on row 101's owner decision.

**Authority:** research only under the claim's hold (session 6fb5da438ecf). The census and the arena dump ran in a scratch worktree that was never pushed. The copied-kernel screen settles only the blind-spot sign, as the stop test allows.

**Incidents:** none. (`bench/wikidata.py fetch` fails because the dump has gone from Wikimedia, a 404; the bench-data branch holds the windows, as bench.yml already uses. The `windows` example needs `lbzip2` installed.)
**Utility:** 3 | Closes instruction-count work on Open's elimination step with a measured mechanism rather than a projection, gives the next ideation round per-unit costs and a census to price against, and hands model-calibration a concrete case where the projector's issue bound is wrong.
