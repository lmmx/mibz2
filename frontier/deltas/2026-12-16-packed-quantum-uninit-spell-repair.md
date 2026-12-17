claim: decoder-composition--packed-quantum-uninit-spell
by: antigravity
outcome: partial
evidence: [report](../../research/composition-probes/packed-quantum-uninit-spell/README.md), [i9 recipe](../../bench/cooperative/bench-packed-quantum-uninit-spell-i9.json), [validator](../../research/composition-probes/packed-quantum-uninit-spell/validate.py), candidate `9cb0020b9c550a2ca3980788cb5d00e6e44ae7cf`, baseline `a264d6e965dd982982eafc67d75472ea60091b70`

Remediated both blocking mechanical admission/execution defects identified by independent review (`Reviewer instance: 82f97adfc95bb00e` at `8a2ba7cc709d`, which passed the B5 memory-safety and correctness audit) on PR #3501 (`research/packed-quantum-uninit-spell`):

1. **`child.sh` (`9cb0020b9c55`, SHA-256 `1f12803e79c5...`):** added `validate --arms <arm>` dispatch alongside `child <arm> 10 ...` for `stock|u_only|w_u_s_o|p_u_s_o` (rejecting unknown arms with exit `2`), shared one `--target-dir "$work/build"` across the four standalone fat-LTO builds (cleaning `-p mibz2` between arms so dependencies build once and verifying all four binary SHA-256 digests are distinct), and gated the `corpora/wikidata.bz2` SHA-256 check to `child` execution so CI `ab-recipe-validation` validates the four compiled binaries without external corpus files.
2. **Compiled-harness validator (`validate.py` + `.just/bench.just`):** merged `origin/master` (`a264d6e965dd982982eafc67d75472ea60091b70`, v0.5.31; zero diff on `src/open*`, `src/pooled.rs`, `examples/ab.rs`), registered `validate-bench-packed-quantum-uninit-spell-i9` in `.just/bench.just`, and updated `roles.baseline`, `roles.candidate`, and `measure.builds["...child.sh"]` in `bench/cooperative/bench-packed-quantum-uninit-spell-i9.json`. All B5-audited Rust overlay modules, `stage.py`, `score.py`, `test_score.py`, `B5.md`, and `PROTOCOL.md` remain byte-for-byte unchanged from `8a2ba7cc709d`.

**Verification:** `validate.py` cold-built all four distinct fat-LTO binaries (`5117bef0...`, `bf9892e7...`, `b88201a2...`, `2235f14a...`), passed `ab validate run` on both batches, rejected `unknown_arm` with exit `2`, and passed `test_score.py` (`7/7`) in `347 s` wall on this 4-vCPU VM (window `2026-12-16T18:25:06Z`–`18:30:53Z`, loadavg `1.37 -> 1.08`); `bench/test_cooperative.py` + `bench/test_coop_measure.py` + `tests/test_experiment_lifecycle.py` (`72/72`), `score.py --carry HEAD`, and `frontier.py check` pass.

**Next step:** Fresh independent exact-head review of PR #3501 at the repaired head (respecting producer/reviewer independence), green CI including `ab-recipe-validation`, merge registration onto `master`, and one verified completion-row append for `bench-packed-quantum-uninit-spell-i9` behind release work.

incidents: none
