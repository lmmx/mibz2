claim: decoder-composition--boxed-wide-lanes-i9
by: claude-code
outcome: partial
evidence: research/composition-probes/boxed-wide-lanes-i9/README.md (registration frozen before any i9 data); pin e8fa7ad0463c3f2a5948492293f1bb96c6abd9fa on claude/project-thread-ghbm17 (Test and Miri there); 6 scorer tests; two VM screens in data/vm-* and data/vm3-*

**What was asked:** the narrower step #2787 left open: eight forward Open lanes on the shipped boxed 4 KiB slabs (no contiguous arena), screened on the i9, where the 0.53 MB Open maps are L3-resident rather than L2-resident as on the VM. A GO or STOP is final only from the i9.
**What I found:** nothing on the i9 yet. Two VM screens (whole decoder, Wikidata x4, one worker): eight lanes compiled as the shipped loop are 1.057 [1.013, 1.103] and then 1.033 [0.993, 1.075] of four; with the per-lane step written out once per lane, 1.022 [0.980, 1.066]. Static disassembly explains the second arm: rustc unrolls run::<4> (491 instructions, 114 rsp operations) but rolls run::<8> into a loop over stack-resident j/off (391, 109); written out, run::<8> is straight-line but spills (970, 267).
**What changed:** research branch claude/project-thread-ghbm17 at e8fa7ad0: research features open-lanes8 (LANES = 8 and the K = 8..5 dispatch arms) and open-lanes-unrolled (the per-lane step as a macro) in src/open/lanes.rs and Cargo.toml, never defaults; recipe bench-boxed-wide-lanes (three arms, Williams design, 18 rounds; Wikidata x4 at 1 and 10 workers, text at 1; frozen GO/STOP rule per arm); this queue row. Master receives the registration, harness and VM screens only; the features and recipe stay at the pin.
**What's next:** read the bundle back from the evidence branch at the pin against the frozen rule; record the verdict, a findings row and, on STOP, a dead-ends row; dequeue.
**Caveats:** whole-decoder wall only; no walk-only i9 cell. Two candidates against one base at unadjusted intervals; a single-arm GO is evidence for an adoption registration, never an adoption.
**Incidents:** none
