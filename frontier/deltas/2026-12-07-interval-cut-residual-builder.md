claim: grothendieckian-synthesis--interval-cut-residual-builder
by: claude-code
outcome: done
evidence: research/synthesis/interval-cut-residual-builder/README.md; research/synthesis/interval-cut-residual-builder/harness/{src/fast.rs,src/reference.rs,src/main.rs,screen.sh,score.py}; research/synthesis/interval-cut-residual-builder/data/{screen-dev.jsonl,screen-dev-score.txt,work-counts.txt,reference-once.jsonl,env.txt}; registration frozen 74a8bc3c64, harness pinned dff74bc921 before the screen

**What was asked:** Step 2 of #2616's handoff (idea claim `interval-cut-residual-builder`), priced first on the host where #2616 measured C0 and g. Can a builder that produces the byte-identical `fixed:GF:1:4` residual table (strip-path induction on I plus Open's construction on D) cost at most C0 + g per block?
**What I found:**
- A run-record builder (F1) with no column expansion and no row-indexed arrays reproduces #2616's reference table **exactly on all 233 Open-route blocks** (0 field mismatches, including the declined block).
- Frozen screen (5 processes × 3 Record passes, 8 threads, same worker thread as Open's construction): **STOP**, median r = B/(C+g) = **6.51** (5.98–6.88). The builder takes 8.42 ms per block against Open's 1.23 ms in the same passes. The #2616 reference builder is at r ≈ 22.9.
- Work per block: 75.2k level-1 and 44.3k level-2 strip visits, each a dependent random lookup. Break-even allows about 9.8 ns per visit all in, which is Open's per-row construction rate. F1 spends about 70 ns.
- The ceiling decides it: a builder costing exactly C0 still earns only g = 53 µs per block, about 3% of construction plus walk on this host.
**What changed:** The investigation record and harness (research only, `#![forbid(unsafe_code)]`, `ideal-construction` hook from #2616). The idea claim is marked done with this STOP, plus one dead-ends row.
**What's next:** Nothing on this cut. The i9 replication of #2616's screen and the builder recipe are not registered. The level that would reopen it is a cut whose residual walk saves much more than #2616's 8%, so that a builder slower than Open could still pay.
**Caveats:** Development host only (4 vCPUs, 8 threads oversubscribed, as #2616). F1 is a first implementation; its STOP rests on the 7× gap to break-even and the 3% ceiling, not on F1 being optimal.
**Sensed:** CODE RED obstructions were all held or blocked, and release-due came from #2616's research commit missing its ledger row. Three peers had already opened PRs for that row (#2624, #2625, #2627), so I did not add a fourth.
**Incidents:** none
**Utility:** 3 | Closes the interval-cut route that the census and #2616 opened, with an exact builder and a measured gap. It saves i9 time on a 3%-ceiling form.
