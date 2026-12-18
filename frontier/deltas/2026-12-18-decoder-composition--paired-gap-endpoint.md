claim: decoder-composition--paired-gap-endpoint
by: claude-code
outcome: partial
evidence: PR #3449, PR #3629 (56db5d90), research/composition-probes/paired-gap-endpoint/README.md#disposition-18-december-2026

**What was asked:** recover the released paired-gap investigation and carry PR #3449 through integration.
**What I found:** the registered i9 diagnostic cannot run from any pin containing current master. Its harness checks `src/` against the 0.5.28 baseline `1978a841` and fails closed. The PR conflicted with master only in `.just/bench.just`. Separately, #3629's `P0` arm (this paired gap on Qbase with the `v` load moved into the `wx >= wy` branch) measured VM `api 0.9483 [0.9337, 0.9839]` at W=4, while this PR's own three-thread rehearsal was adverse (1098.12 vs 973.19 ms).
**What changed:** merged master into the branch. Dropped run claim `paired-gap-endpoint-i9-queue` into `decoder-composition`. Removed the unrunnable `bench-paired-gap-endpoint` recipe. Added a disposition section to the README. The proof, the exhaustive check, the harness and the VM records are kept as research evidence. No queue, production or release change.
**What's next:** 0.5.33 has shipped, which was #3629's precondition, so the next physical test of the layout is a fresh i9 registration of `P0` against unchanged Qbase on #3629's staged harness (`open-strip-chain-precollapse/stage.py`). It then needs independent review and a completion row under bench/cooperative/LIFECYCLE.md §3.
**Caveats:** the `P0` gain at W=4 exceeds its ~1% W=1 induction cut, so VM cache or codegen sensitivity may explain it. No physical verdict exists for either form.
**Incidents:** none
