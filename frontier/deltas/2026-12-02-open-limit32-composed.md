claim: decoder-composition--open-limit32-composed
by: claude-code
outcome: done
evidence: research/composition-probes/open-limit32-composed/README.md; research/composition-probes/open-limit32-composed/findings.tsv; research/composition-probes/open-limit32-composed/results/

**What was asked:** whether the explore probe's Open-kernel lever, thin-strip `LIMIT` 16 -> 32 with a `w <= 32` `OutQ16::push` fast path and `Cap::dense` recalibrated (288,000 / 0.30), survives in the whole decoder on real `wikidata.bz2` (431 blocks, 209.7 MB). Branch-only: `limit32.patch` on master `f9113c95`, no `src/` change on master.
**What I found:**
- **The Ir saving composes:** Callgrind of one lazy (OpenCells) worker over all 431 blocks, byte-exact: whole-decoder Ir 4,215.1M -> 4,169.8M (**-1.08%**, -45.4M), the same as the probe's kernel-local matched-codegen saving (-48.5M). No other station gives it back.
- **Measurement trap:** `ab`'s default `mibz2` arm, `BzReader::parallel` and `bzcat` run the open kernel only from `LAZY_FROM_THREADS = 8` workers (or the i9's trimmed plans). My first frozen comparison (1T/4T on a 4-vCPU VM) therefore measured `Cells` alone: Ir +0.065%, every hot function unchanged. It returned NO WHOLE-DECODER GAIN with zero exposure. Below 8 CPUs, measure Open levers on `mibz2-workers-lazy`.
- **Wall on this VM is unresolved:** the frozen comparison on the lazy arm (12 paired rounds, 7 corpora) also returned NO GAIN by its rule. Wikidata 1T is 0.958 [0.874, 1.050], against a required upper bound below 1.000, and some non-Open corpora have point ratios above 1.02. Wikidata 4T is disjoint faster, 0.900 [0.834, 0.970], with RSS 39/39 MB. The CIs are 8-20% wide against a ~1% effect.
- **Production costs found:** four kernel tests are fixtured to LIMIT 16 (exactness holds in all four), and run-heavy synthetic full blocks spill 888 queue chunks to `Spill::ovf` at LIMIT 32.
**What changed:** `research/composition-probes/open-limit32-composed/` (patch, frozen rules, raw ab JSONL and summaries, Callgrind logs, findings.tsv) and this delta. Earlier the same session published incident `2026-12-02T165648Z-83fa67.md` (`swarm/incidents`): `pressure_relief.integration_action` reports programme-investigation PRs as "claim not on master", inflating the CODE RED (13 of 17 at 17:00Z).
**What's next:** whoever next holds the open-kernel surface (`src/open.rs`, `src/open/outq.rs`, now `default-a5a6a-fast-build`) can carry `limit32.patch` as one arm. Re-fixture the four tests, price the overflow spill on run-heavy inputs and judge wall on the i9 at the shipped 8T/10T plans. Expect about -0.2..-0.5% of i9 worker time under the compute-lever transfer prior: a small composable lever, not a 10 GB/s step.
**Caveats:** 4-vCPU shared cloud VM, default codegen, no PMU; Callgrind counts instructions, not time.
**Incidents:** 2026-12-02T165648Z-83fa67.md (protocol-ambiguity, published).
**Utility:** 2 | Confirms the kernel-local Ir saving composes exactly, names the < 8-worker exposure trap for every Open-lever measurement, and leaves an exact patch and priced follow-ups for the surface owner.
**Enjoyment:** n/a. **Strain:** n/a.
