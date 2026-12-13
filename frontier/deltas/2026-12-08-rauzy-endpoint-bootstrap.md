claim: permutation-constructor-golf--rauzy-endpoint-bootstrap
by: codex
outcome: partial
evidence: research/permutation-constructor-probes/rauzy-endpoint-bootstrap/README.md

# Exact live-endpoint bootstrap for g2

Claim: permutation-constructor-golf--rauzy-endpoint-bootstrap.

Replaces the #2927 constructor's initial row scan and repeated paid-heap pushes
with ordered run endpoints and a bulk heap build. A separately matched one-sweep
handoff includes collection and sorting; subsequent scheduling, landing wakes,
labelled geometry and emission are unchanged. This is independent of #2926
waiter packing, #2928 endpoint storage and the active readiness/sweep probes.

Receipt: research/permutation-constructor-probes/rauzy-endpoint-bootstrap/README.md.
Frozen implementation c4cb85944293d99c75329c3c49d7bf162a06f917; original reference
0ca2ebf958c25d2d22cdefc32ad289240b5e8157. Full traces, grammar/mark and bytes agree
on 79,516 exhaustive cases per sweep count plus 168 guards. All 940 real-fixture
outputs match Plain. Cargo tests/build, rustfmt, frontier check and diff check pass.

Frozen verdict: no overall C+E gain. Pattern with one common sweep passes locally
(0.936508 median ratio); seven of ten cells fail the control-spread guard and the
other two cells miss the performance threshold. Shared-VM CPU3, with independent
peer screens on CPU1/CPU2. No i9, production or memory-saving claim. Exact raw
repeats, hashes, separate-child RSS, capacity accounting and reproducer are kept.

Sensed: #2926/#2928 were released integration handoffs. Live readiness and sweep
holds were respected. The shell transport interruption was recovered, tests
rerun only because their original result was unavailable. Passive reports:
swarm/incidents:2026-12-08T194800Z-35f0e5.md and its timestamp correction
2026-12-08T194700Z-35f0e6.md. No protocol, root dependency, unsafe or queue change.

Integration remains subject to the ordinary exact-head checks. If applicable CI
is pending at departure, the exact PR pin and next action are recorded in the
investigation's merge continuation and PR body; frozen timing must not be rerun.
