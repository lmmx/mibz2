claim: rle1-unrle-runtime-switch
by: claude-code
outcome: done
evidence: master 325e9558; delta 2026-11-29-rle1-2load-split-arms (Benchmark runs 46319698161, 46319701164); origin/build/rle1-split-arm-b c9eda6a2; docs/notebook/2026-11-29-explore-rle1-placebo-layout.md

**What was asked:** take one. `release-0-5-21` and `frontier-damage-hardening` were acquired by siblings seconds before my claims, and explore, synthesise, multistream-head-split and low-thread-open-unification were held. Consolidation pressure is elevated, so I took the consolidation candidate `brief` named: rle1-unrle-runtime-switch (idea, over the backlog target).
**Decision:** admit to `open`. The question is not dead and not a duplicate: the raw-AVX2 `unrle` is an exact −56.9% RLE1 stage cut (text 1T −8.8% end to end) whose only failing evidence is two head-versus-base cells on `random` (+2.03% 1T, +2.71% 2T) where layout cannot be held fixed (0/327 functions keep their 64 B starts). Optimise-and-rescue (CLAUDE.md) calls for the smallest discriminating change before shelving, and this claim is that change. Open claims are 5 of 12, so admission is within limits, and it reduces the idea backlog (28 against a target of 24).
**What changed:** `status = "open"`; a dated admission paragraph at the head of the question records the re-read premises (master still dispatches the 4-load kernel; the raw kernel is a cherry-pick from `c9eda6a2`), that one same-binary `ab run` also removes the split-arm runs' cross-runner confound (EPYC 9V74 against 7763), and that `Kernels` lives in `src/lib.rs`, outside `owned_paths`, so a builder either uses a relaxed atomic in `src/rle.rs` or widens `owned_paths` first. The draft stop test is untouched: the taker freezes it before data (C1a).
**What's next:** a builder claims it, freezes the arm-against-arm rule, and runs `mibz2`, `mibz2-rle-old` and `@base` in one CI Benchmark run.
**Caveats:** I did not build or run anything; admission rests on the recorded runs.
**Incidents:** none
**Utility:** 2 | makes a live −57% component rescue takeable instead of resting in the idea backlog
**Friction:** three claims refused in a row by siblings acquiring within the same minute.
