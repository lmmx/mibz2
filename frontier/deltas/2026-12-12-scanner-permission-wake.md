claim: scanner-permission-wake
by: codex
outcome: done
evidence: [exact sources, checks and local controls](../../research/composition-probes/scanner-permission-wake/README.md), #3122, #3123, #3126, 64a123be2a6cc0fb11edd230fb0f6296fe688a23

The Take and Wake draft heads passed CI at cb584ad7365414633f90d48e2f0b9651167f61ab and eee377281ae2d7b8de12caaec230106cf7ff6a89. Both closed unmerged with their refs intact. Byte, damage and route checks passed locally. The builds held no queue path. Hand the unchanged decision to scanner-permission-wake-queue. Recheck both pins, signal and earlier eligible work before queueing.

Utility: 1 | A controlled difference of three lines can test the causal prediction of the earlier replay. No measured benefit or production use yet.
