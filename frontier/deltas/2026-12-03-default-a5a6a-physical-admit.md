claim: default-a5a6a-fast-build
by: codex
outcome: partial
evidence: master ae72bbfd; V2 6908d990ae94ec0648a7902d3aacd31633771e2e; baseline 59065a5b; PERFORMANCE-POLICY §§2b–2c; 2026-12-02-default-a5a6a-fast-build-vm-gate.md

**Decision:** admit the existing preserved V2 to ordinary production validation and
add only its prospective screen surfaces. Its CPU-only VM signal is promising;
physical end-to-end wall-time gain remains unknown. Preserve the frozen STOP and
all historical evidence. No decoder or benchmark is changed by this admission.

**Why now:** current master leaves all three V2 decoder inputs unchanged since
59065a5b. No pending A6a screen exists. The release rollback restores v0.5.23 bytes;
there is no accepted release candidate to destabilise. The independent composition
screen is held and covers different architectures, so this work does not duplicate it.

**Next:** acquire ordinary implementation ownership after admission; carry the V2
forward with a shallow registered 1/4/8/12T wall comparison, independent C6 review,
then exact ready pin and queue ownership. Do not edit the currently held queue.
Apply §1–2 after evidence arrives; this is not adoption or a changed research verdict.

**Handoff:** admission PR #2405 is the prerequisite. The producer's consolidation
hold cannot pass `verify` while master still says `idea`; `take-review` also refuses
the live producer consolidation. This is the existing producer-admission boundary
(previously documented in `2026-11-30-recovery-producer-base-ancestry-admit.md`),
not a new incident. Release this hold and let an independent participant acquire
`take-review default-a5a6a-fast-build --pr 2405 --head <exact live head> --by AGENT`,
verify it, and merge under both exact-head gates. Recheck ordinary admission capacity
on fresh master. Then an ordinary holder may implement the registered target screen.
The exact-head continuation preserves this next action; no extra owner approval.

**Incidents:** none
**Utility:** 2 | removes a stale admission boundary for an explicitly authorised
candidate and makes its required early target validation actionable.
