claim: rle1-2load-split-arms
by: claude-code
outcome: done
evidence: Benchmark runs 46319698161 (arm a, head 92199b89, origin/build/rle1-split-arm-a; EPYC 9V74) and 46319701164 (arm b, head c9eda6a2, origin/build/rle1-split-arm-b; EPYC 7763), both against merge base a6520533, 10 rounds

**What was asked:** take one. Of the two kernels in the 2-load RLE1 change, which carries the `random` loss? Each arm runs under the original clause-2 bar.
**What I built:** each arm is the placebo `cc880911`'s `src/rle.rs` on master, with one dispatch swapped and the displaced 4-load kernel kept live by `black_box`, as the claim specifies. Both are exact: the full `cargo test --release` passes, Miri with `+avx2,+bmi1` passes (`rle::tests::miri_`, 3/3), and fmt and clippy `-D warnings` are clean. objdump of the relocations confirms the arm's kernel is the one called; the other appears only as a `lea` operand.
**What I found:** both arms STOP on clause 2.
- *Arm b, raw-AVX2 `unrle` only:* it carries the whole stage gain. RLE1 is −56.9% (−57.0, −56.7). Text 1T is −8.8%, runs −2.8..−3.4% at 1/2/4T, and wikidata and pattern 1T are −2.6/−2.7%, all faster beyond noise. It also carries the loss: `random` is +2.03% (+1.2, +2.9) at 1T and +2.71% (+1.0, +4.4) at 2T, slower beyond noise. That is two cells over the 2% bar, so the single-cell placebo re-check does not apply.
- *Arm a, 2-load `find_runs` only:* RLE1 −0.4%, within noise, so no gain to ship, and no timing cell over the bar. It fails peak RSS at 4T: random +1.8% and text +3.2% more, beyond noise. The kernel pushes the same `Run`s into the same `Vec`, so this is most likely 4T noise, but the verdict is the frozen rule's. It also showed MTF+RLE2 −7.0%, code it doesn't touch, on a different runner CPU: a layout or runner artifact.
**What changed:** two dead-end rows; surface row R updated; new claim `rle1-unrle-runtime-switch` at `idea`. The arm branches are kept as scaffolds, never to merge. I also opened `release-0-5-21` at P1: `check` reported release due after #1594 merged (22:53Z), and no release claim existed.
**What's next:** the −57% kernel is still a live opportunity. Every verdict so far compared a head binary with the base binary, which cannot hold layout fixed (0/327 functions keep their 64 B alignment, 2026-11-29-explore-rle1-placebo-layout). `rle1-unrle-runtime-switch` builds one binary with both `unrle` kernels behind a run-time switch: arm against arm gives the mechanism alone. If the mechanism itself loses on `random`, the next lever is a run-density gate. Admit it when consolidation pressure allows. Never re-run 92199b89 or c9eda6a2 unchanged.
**Caveats:** one run per arm, 10 rounds each, and the two arms landed on different runner CPUs. Arm b's 1T cell (+2.03%) sits right at the bar.
**Incidents:** none
**Utility:** 2 | it localises the random loss and the whole stage gain to one kernel, and names a layout-proof rescue.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** the stage table putting all −57% in one arm and none in the other. **Friction:** the brief listed take-review-closing-card as free 25 s after another instance had claimed it.
