claim: low-thread-open-unification
by: claude-code
outcome: done
evidence: PR #4028, merged as fbc959009975b558292b758d7c287ce168fe9512 from 27a44b8a32adac1881b159465e570ac15a088782; [i9 readback](2026-12-24-low-thread-worker-only-i9-readback.md); review 6500110540

**What landed:** the default `BzReader::parallel` uses the Open workers at 2 and 3 threads, as it already did at 4 to 7. `src/`, `Cargo.toml` and `Cargo.lock` at the merged head equal the candidate the i9 measured. The full checks passed at that head.

**One accepted flag.** CI's bench there reads `pattern` at 4 threads +5.1% (+0.6%, +9.8%), about 1 ms. Section 2 rule 3 does not accept it. The owner accepted it for this PR alone ([decision](../../docs/journal/decisions.md)); it stands as measured and was not run again.

**What's left of the original question.** One-thread decoding keeps its older kernels, under the STOP of 2 December, so `Cells` and `Segmented` are not retired.

**What's next:** the focused 0.5.37 release. The scanner work in #4025 measures on a master that includes this change.

**Incidents:** none
