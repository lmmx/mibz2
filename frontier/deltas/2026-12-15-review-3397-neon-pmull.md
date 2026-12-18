claim: decoder-composition--review-3397-neon-pmull
by: claude-code
outcome: done
evidence: B5 review on #3397 at f11bdeab (review 6348124162); record research/composition-probes/review-3397-neon-pmull/README.md (Miri aarch64 +aes, qemu debug and release, six mutants)

**What was done:** Under the owner's direction of 15 December (#3420, item 1), I did the independent B5 review of #3397, the aarch64 NEON and PMULL kernels. It found no safety defect in the new `unsafe`, and the PR is sound to integrate after 0.5.28, towards 0.5.29. I re-derived every bound named in a `SAFETY` comment, and checked `front_neon` against its `front_avx2` twin.
- Under Miri (aarch64, `+aes`), the PR's tests and three of mine pass with no UB.
- A debug build under `qemu-aarch64 -cpu max` passes the library, kernel, MTF, corpus and decode suites. The PR's native CI runs release builds only.
- My 20,000-case randomised differential passes.
- Six mutants each weaken one safety bound, and all six are killed. Two of them survive the PR's own tests.

Four non-blocking corrections are requested:
1. Miri never runs `mtf_neon`.
2. No test pins the `front_neon` bitmap reservation, because the tests reuse one `Runs` and its capacity hides a shortfall.
3. The `Runs::trusted` and `fill` safety comments do not name `front_neon`.
4. The kernels assume little-endian, so they should be gated on `target_endian = "little"`.

**What's next:** The holder of #3397 adds the tests (the record's `adversarial.rs` and `fresh.rs` are ready to use), updates the two comments, chooses the endian gate, and integrates after 0.5.28. Whichever of #3397 and #3399 lands second re-ports or drops `mtf_neon`/`front_neon`.
**Incidents:** none.
