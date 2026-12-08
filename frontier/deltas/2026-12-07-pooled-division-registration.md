claim: pooled-division-equal-cores-i9
by: claude-code
outcome: partial
evidence: research/pooled-division/README.md; research/pooled-division/data/; bench/cooperative/bench-pooled-division-i9.json; src/pooled.rs at 16a38fbb (roles.candidate); PR #2668

**What was asked:** take one; the claim's equal-core pool question, admitted in #2640.
**What I found:** the pool, built inside the crate from production's own kernels (`read_item_with_scratch`, `decode_owned` with `OpenCells`) and a `#![forbid(unsafe_code)]` stride-4 magic finder, is byte- and error-exact against `decode_parallel` on 360/360 checks (Wikidata, guards, mixed-level multistream, 55 adversarial files, 1-10 threads), and on a 4-vCPU VM spends about a quarter less CPU (4 threads: wall 0.840 [0.708, 0.998], CPU 0.729 [0.618, 0.860], peak RSS 36 vs 86 MB). Exploratory only; the i9's ten physical cores are the question.
**What changed:** feature `pooled-division` (never default) with `src/pooled.rs`; `ab` arms `mibz2-pooled` and `mibz2-pooled-w`; `examples/pooled_division.rs`; the frozen registration and plan `bench-pooled-division-i9` (Wikidata x1 and four guards, 4/10/20 threads with `--spread`, 2 batches of 6 paired rounds). C6: one independent review by a different agent returned REVISE (two blocking: undisclosed departures from the stop test; results of skipped false candidates kept unboundedly); one targeted correction at 110354c9 (results dropped, halt guard, false-candidate test, departures stated, guard point bar, settle 2 s); the reviewer then returned PROCEED. Decision: proceed to the ready signal.
**What's next:** merge #2668 under the gates, set `ready/bench-pooled-division-i9` at the merged commit (src identical to 16a38fbb) and add its queue row; read the bundle back against the frozen rule. A PASS names the smallest adoption claim, with Wikidata x4 and a timed false-magic guard as its preconditions.
**Caveats:** VM timings are not target-machine evidence; the verdict will concern Wikidata x1.
**Incidents:** none
**Utility:** 3 | First exact, unsafe-free equal-core pool in the crate and a reviewed i9 test of the serial-scanner ceiling.
