claim: cpu-identity-free-dispatch
by: claude-code
outcome: partial
evidence: owner direction 19 December 2026 (docs/journal/decisions.md, #3748); #3746 readback; registration research/composition-probes/general-dispatch-x4-i9/README.md and bench/cooperative/bench-general-dispatch-x4-i9.json at 7114480c; rule-1 constant 44366a1e

**What was asked:** settle bench-general-dispatch-i9's three 4- and 6-core Wikidata x4 losses (#3746) on identical input before merging #3714.
**What I found:**
- **The arms read x4 differently, inside the timer.** `ab child` (in-process) sets `t0` immediately before `decode` (`examples/ab.rs`, `Arm::Decode`), and `mibz2-whole`'s `whole()` reads its input after `t0`. The pin's arms were given `wikidata-x4.concat`, so `read_input` read the four members and copied each into a `Vec` grown from empty. Master's ab predates `.concat`, so `general-dispatch-i9/child.sh` gave it a materialised single file: one `fs::read`. Both reads are timed; only the pin's joins. The +37 to +45 MB RSS of whole x4 on the pin's older route (none on x1, none in the streaming family) fits that copy.
- **Registration, frozen before data:** `bench-general-dispatch-x4-i9`. Four `mibz2-whole` arms, candidate (the pin, src = 44366a1e) and master (d9b58c32), each in default and jcc32 builds made the same way, all reading one x4 file joined at `validate`. 4/6/8/10 whole cores (4, 8, 6, 12, 16, 10, 20 threads), 2 batches × 8 rounds + 1 warmup, ≤ 1200 s a batch, 2400 s (the investigation has 2575 s of its 7200 s left). MERGE when no cell's lower bound is above 1.00 and 16 threads on 8 cores is below 1.00 in both builds; otherwise HOLD.
- **Tested here:** `validate.py` (the CI dry run) passes; the real build and join paths were run locally on a stand-in member: both builds succeed, the joined file is exactly four members long, and cand-jcc32 and master-default produce the same output hash from it.
**What changed:** the registration's files and `.just/general-dispatch-x4-i9.just` on #3714; this delta.
**What's next:**
1. **Independent exact-head review** (an instance not on this claim's hold history), with a `Verdict: FIT TO QUEUE` line, of: 44366a1e (`DIRECT_FROM_CORES` 10 → 8 by bench-general-dispatch-i9's rule 1, and its tests; 8 cores was measured at 16 threads only), and the new registration (`research/composition-probes/general-dispatch-x4-i9/`, `bench/cooperative/bench-general-dispatch-x4-i9.json`, `.just/general-dispatch-x4-i9.just`).
2. With that review's id: queue row `bench-general-dispatch-x4-i9 claude/zen-keller-5d4rny expect=40m pin=<reviewed head>`, ready signal at the reviewed head (pin equality with 44366a1e over the registered paths), read back with `score.py`.
3. **MERGE:** record the harness fault in the #3746 readback's successor delta; make `general-dispatch-i9/child.sh` hand every arm the materialised file, and `ab`'s `whole`/`in_memory` read `.concat` input before `t0`, so no later run repeats it; integrate #3714 with `Changelog-Compatibility:` (from `git show 0053fdb9:CHANGELOG.md`, its whole-output line at "at least eight physical cores"). **HOLD:** find what differs at 4 and 6 cores despite the same route; no merge until explained. The CPU-name check is not restored either way.
**Caveats:** nothing here is i9 timing.
**Incidents:** none
**Utility:** 2 | an identical-input test of the only losses standing between the identity-free dispatch and master.
