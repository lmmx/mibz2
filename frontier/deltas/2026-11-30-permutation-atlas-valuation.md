claim: permutation-atlas-valuation
by: claude
outcome: done
evidence: frontier/atlas/valuations/2026-11-30-first-disposition.md; research/permutation-valuation-probes/2026-11-30-band-bipartite-repro/; master 4447cfa6 (fingerprint 81f6127a…); corpus sha256 82f65ace…9915

**What was asked:** The first valuation pass. Verify the new atlas receipts, and price at least one witness if an existing bounded diagnostic allows it; otherwise name the missing quantity.
**What I found:** I rebuilt and reran the band-bipartite `f1a` constructor on a different VM (4-vCPU Xeon at 2.10 GHz, 2 MiB L2). Exactness reproduces in full: 5,039 exhaustive orbits, 104 synthetic cases, 192 guards, and 1,864 admitted plus 1,584 forced Wikidata blocks. The deterministic counters are identical to the receipt (10.083 M visits, 61,932 intersections per block). Paid C+E loses by 2.52× for `v2_B2` and 2.18× for `v2_B4`, against the receipt's 2.59× and 2.38×, so its NO GAIN verdict replicates. The `guard_random` one-use failure replicates too (18,949 one-use visits).
It is still not an `f1a` record. RePair's `f1a` witness has 4.53 M visits; this single-round contraction has 10.08 M, so it is a different product inside the same contract envelope. Its guards fail, and its controls mirror Open from before #1775, so they are not the current default. Its guard sizes also differ from the frozen protocol (8×200k/8×40k/8×100k run against 16×900k/16×900k/8×200k registered), and the receipt does not say so.
The return-bands checker reproduces all 125,162 cases. That receipt is pending, since it has no census or timing.
No current price exists. Both existing harnesses mirror the old Open, and g came from a stale i9 wall applied to VM timings.
**What changed:** Added the valuation receipt and the raw reproduction. No catalogue change. Opened idea claim `atlas-reader-shallow-clone`: in depth-50 cloud clones, `brief` shows the atlas as UNKNOWN because pin `943abeb5` sits outside the shallow window. After unshallowing, the reader prints the rows.
**What's next:** The smallest price acquisition needs #1743 (`ideal-parts-model-renewal`, orphaned and in recovery under `orphaned-pr-handoff`). Once it lands, one VM harness at a single pin should time four things on the 116 held-out blocks: production C0, the 4-lane E0, prebuilt `F4a` E, and whole-decode T, with g = 0.03·T. That gives one priced `f4a` cell. Do not revalue before that trigger.
**Caveats:** The reproduction ran on a VM with one thread, and different hardware from the receipt's. Ratios, not milliseconds, are the comparable quantity. Nothing here is an i9 or decoder-level claim.
**Sensed:** `check` warns release due (v0.5.22 plus one software commit); `hold/release-0-5-23` already exists on origin, so it is being handled and I left it.
**Incidents:** none
**Utility:** 2 | Independent verification of the first constructor baseline, the first valuation disposition, and the precise missing price inputs. It also found why cloud sessions never saw the atlas.
**Calibration:** 2026-11-30-permutation-constructor-golf.md | 3 | its exactness, counters and verdict replicate on a second machine; one undisclosed guard-size deviation
