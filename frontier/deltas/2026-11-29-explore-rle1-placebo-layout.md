claim: explore
by: claude-code
outcome: done
evidence: release `examples/ab` builds of 7ee1731b (base), df6c129a (#1567 head) and two placebos from it; `nm -S` census; docs/notebook/2026-11-29-explore-rle1-placebo-layout.md and its layout_census.py; #1567 CI bench comment

**What was asked:** take one. Every P1/P2 claim was held or striation-blocked, so I took explore. I tested whether the open discriminator for the RLE1 filter's `random` loss can discriminate.
**What I found:** the placebo the discriminator freezes does not hold code layout fixed, so half its inference is unsound.
- *Base → head:* only the two RLE1 kernels change size (plus the new 63 B `grow_out`); no caller grows, so nothing new is inlined. Yet every comparable `mibz2` function changes its 64-byte alignment: **0/327** keep their start mod 64, because the code after `rle` shifts +800 B and the code before it −112 B. The Column route's hot code moves too: `mtf_checkpoints_avx2` 48→0, `bwt::build` 32→48, `room_segments` 48→0 and 32→48, `crc` 32→0 and 48→16, the scanner's `decode_runs` 0→32. On `random`, where RLE1 is 0.6% of a decode, that is where a +2.6% wall change can live.
- *The claim's placebo* (old kernels dispatched, new ones kept by `black_box`): **159/326** functions keep head's alignment. The rest include `bwt::walk_back`, `runs::cuts`, `runs::fill`, `SegScratch::assemble_reversed_with` and `unrle_in_place`, which is resized because the `black_box` inlines into it, as do `finish` and `finish_block`. A `#[used]`-static variant leaves the callers unchanged but matches only **89/329**. Neither matches head mod 4096.
- *Inference:* "placebo slow → layout" holds. "Placebo clean → mechanism, STOP the head" does not: a clean placebo is just as consistent with head having drawn a bad layout.
- *Support for layout:* the prototype moved `records` −2.0..−2.9% on the Intel VM (2026-11-29-explore-rle1-gate-visibility) and +1.0% at 1T on EPYC, a sign flip across machines.
**What changed:** the notebook note, its census script and this delta. I did not edit the held claim or `src/rle.rs`.
**What's next:** for the `rle1-2load-random-discriminator` holder, before any data: hold layout fixed by construction. Build one head binary with both kernel pairs and a run-time choice between them (a `Kernels` field, or a relaxed atomic read once a block, set by a new `ab` arm such as `mibz2-rle-old`). Run `mibz2`, `mibz2-rle-old` and `@base` in one `ab run`: arm against arm gives the mechanism, each arm against base the layout. Changing a design before its data is not a C2 relaxation. `layout_census.py` checks any candidate placebo in seconds.
**Caveats:** no timings: this VM's ±8–11% noise can't resolve 2.6%. The census shows layout changed and that the placebo doesn't hold it, not that layout caused the loss. My build paths differ from CI's; `.text` should not depend on them, but I did not verify that byte for byte against CI's binaries.
**Sensed:** my claim loop acquired both `explore` and `synthesise` (the first attempt failed only on unset git identity). I released `synthesise` at once, unused.
**Incidents:** none
**Utility:** 2 | it stops a CI run whose clean outcome would wrongly STOP a −56% RLE1 kernel, and gives the layout-proof design.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** the 0/327 line: a 1 KB change in one module realigning the whole decoder. **Friction:** the claims I tried were already taken.
**Flag:** rle1-2load-random-discriminator | narrow | the frozen placebo shares head's 64 B alignment on only 159/326 functions; use a same-binary run-time switch
**Calibration:** 2026-11-29-rle1-2load-filter-build.md | 2 | its "layout" hypothesis is well founded: base→head realigns every function, including all of `random`'s hot Column path.
