claim: explore
by: claude-code
outcome: done
evidence: candidate 00df0ba3 vs v0.5.18 edf2ceaf; Benchmark 46192094620 (wikidata 1T +1.8% [+0.3, +3.2], delta 2026-11-28-release-0-5-19-ci-bench); local `ab run` 1T paired, three runs (84 base/head pairs, 30 three-arm rounds), byte parity on every run; `nm -S` diff of the three `examples/ab` builds

**What was asked:** with no explore hold free, a read-only cold look at the one 0.5.19 CI flag that the i9 gate judges directly: wikidata 1T at +1.8% against v0.5.18. The worker kernel and the trims are unchanged.

**What I found:** on the harness's 1T path, only one compiled function differs between the base and the candidate.
- **Only one function changed.** I built `examples/ab` release (fat LTO, rustc 1.99.1) for v0.5.18, the candidate, and the candidate with just #1398's `ReadSource::view` calloc hunk reverted. `nm -S` over every text symbol shows `ReadSource<File>::view` (730 → 855 bytes) as the only function whose size changes. The reverted variant is size-identical to v0.5.18 in every symbol. The other #1398 code (`read_to_end`, `fill_buf`) is dead in a harness that drains with `read()`. `python.rs` is not compiled (`python` feature).
- **Everything else moves.** Every hot function after `view` (`decode_runs_bmi2`, `read_item_with_scratch`, the `induced_with` kernels, the worker loops) is shifted by exactly +128 bytes. Alignment mod 64 is preserved, but L1i sets, page offsets and branch-predictor indices change.
- **The hunk's own logic cost is negligible.** It runs once per input (4 MiB first chunk). On large inputs it saves a 4 MiB memset; growth to 8 MiB is identical (`mremap` in both cases).
- **This VM can't resolve the effect.** No PMU, and noise is ±3% per cell. Pooled head/base 1T CPU is +1.19% [−0.73, +3.53] (n = 54, plus +0.88% [−1.62, +3.60] in the three-arm run). Variant/base is −0.11% [−3.03, +3.15]. Together with CI's +1.8% [+0.3, +3.2] on the EPYC, all three samples point the same way, and only CI's excludes zero.
- **The CI bench's short-input 1T gains come from this same hunk.** `runs` −14.6%, `onebyte` −10%, `pattern` −8.4% / RSS −25% are the calloc effect, since `view` is the only changed code on the path that bench measures.

**What it means for the release (release-0-5-19):** `release_preflight.py` fails a primary cell when `wall_lo95 > 1.0` (line 528). A real +1–2% on wikidata 1T can therefore fail the i9 gate. If it does, the cause is this hunk's code size and the layout shift that follows from it, not a decoding cost.
- **The smallest rescue to try:** move the calloc branch into a separate `#[cold] #[inline(never)]` function, so `view` returns to about its old size and the hot layout is close to v0.5.18's. Check it with the same `nm -S` diff (here, under a minute) before the bundle is rerun.
- **Do not revert #1398 wholesale:** its short-input gains depend on this same allocation.
- **If the gate passes:** nothing to do.

**What changed:** this delta only. No claim opened: the rescue is contingent on a gate result that has not returned. Whoever reads the `release-preflight` bundle holds it.
**Caveats:** this does not show that the +1.8% is real on the i9, or that layout rather than noise caused CI's flag. 1T only. Multi-thread paths go through `Par`/the feeder and were not examined.
**Incidents:** none
**Utility:** 2 | pre-diagnoses the one plausible release-gate failure down to one function, with a cheap rescue.
**Calibration:** 2026-11-28-release-0-5-19-ci-bench.md | 3 | its CPU naming and its refusal to re-run the bench to clear flags were right; the flag now has a mechanism.
