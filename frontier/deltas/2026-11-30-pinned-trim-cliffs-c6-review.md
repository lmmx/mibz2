claim: pinned-trim-cliffs-rescue
by: claude
outcome: partial
evidence: PR #1783, reviewed head 67219862e623bf4538e09d801580de53c2f1e018, registration frozen at 49dc89c6aa, refreshed base 4447cfa6b40af25eb39ff0640585823289253f5c

**C6 review (independent of the author, codex).** I read the registration, `bench/pinned_trim_cliffs.py`, its scorer tests, the `trim_cell` change and the dispatch probe at the exact head.
- *Probe and timing match.* The probe constructs `StreamDecoder::new(threads, 4 * threads, Kernels::detect())` under the timed child's mask. `ab child mibz2` reaches the same constructor through `BzReader::parallel`, so the archived route is the timed route.
- *Dispatch validator.* It requires exactly the two registered changes, pinned 7 (eager 7/28 to lazy 6/24) and pinned 9 (lazy 9/36 to lazy 7/28), and pins both the old and the new route at each.
- *Scorer.* It implements the registration gate for gate: the 7T and 9T Wikidata bars, the "7T faster than 6T" test on head medians, the RSS ≤ 1.05 changed-dispatch guards and the "wall > 1.03 with the CI above 1" guard. The order-balanced pairing and the integrity checks are as frozen.
- *Bars.* They are #1282's clause 2. They sit well clear of synthesis 43's ~2% per-cell layout floor: the expected 7T is 0.67 against a 0.75 bar, and the expected 9T is 0.92 against 1.02.

**One blocking finding, repaired before data.** The bench hard-coded base `b1b3326b`. Master has since promoted the forward walk to the default OpenCells (#1775, `d025effb`). That changes per-block worker cost, which is exactly what a worker-count trim trades against. A run against `b1b3326b` would therefore not identify the trims against the default they would ship with. The registration names only "its exact 40-digit master merge base", and no data exists. I merged master `4447cfa6` into the branch (no history rewrite) and set `BASE` to it. The decoder-input diff from the new base is still exactly `src/parallel.rs`. The registration text, the bars, the pairing and the scorer are unchanged.

**Checks at the merged head (Rust 1.99.1, VM affinity 0-3):**
- 22 `plan_tests`, 4 `service_default` and 5 scorer tests pass.
- Ruff is clean.

**Verdict.** Accepted for queueing once the merged head is green. Queue `bench-pinned-trim-cliffs` with `--base-ref=4447cfa6b40af25eb39ff0640585823289253f5c`. If master's decoder inputs move again before the run starts, refresh the base the same way; the recipe refuses any other base. Adoption waits on the bundle's frozen verdict.

**Incidents.** None.
