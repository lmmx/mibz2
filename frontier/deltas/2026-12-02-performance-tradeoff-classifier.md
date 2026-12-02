claim: performance-tradeoff-pressure
by: claude-code
outcome: partial
evidence: frontier/tools/performance_tradeoff.py; tests/test_performance_tradeoff.py (44 tests); tests/fixtures/performance_tradeoff/manifest.json; origin/evidence 485aec45 (sha256 da0d4b7d...8b200d74); #2274 head 1e23cf87 (source 6ec25f36, base 4506ffb5)

Implemented the pure advisory classifier for both evidence classes, inert until activation.
`tradeoff` replays #1819 from the archived bundle (36/36 parity against libbzip2 references,
versions.json pins, outcome STOP): text/1 RSS 0.8375 [0.8355, 0.8395] and wikidata/1 RSS
0.8882, isolated pattern/1 wall 1.1225 [1.0841, 1.1623]; owner-reserved above 10% but covered
by the §2a authorisation for this exact candidate only. Projection: production admission via
segmented-scratch-rss-trim-rescue, currently blocked because segmented-scratch-decoupled-flush-
rescue holds its src paths. `escalation` replays #2274: local FAIL, 63/63 parity, Wikidata/3 RSS
0.4858 point (median ratio 0.4897), unchanged-route Wikidata/1 CPU 1.1500 [0.8044, 1.6442] and
wall 1.1418 [0.7949, 1.6401] show the shared-host instrument cannot discriminate at 1.05;
pattern/3 CPU 1.1053 [1.0034, 1.2177] stays an unresolved risk, not noise. Projection: target
recipe through the existing continuation low-thread-open-unification (PR #2274, draft:
assessable only), blocked by the same src/parallel.rs holder; the full-route STOP (d7335292)
does not transfer. Negative fixtures cover stable controls, no value, primary loss, parity/
safety/memory failure, missing/stale/tampered evidence, prior target verdict, queued/held
successor, unavailable ledger, ownership conflict, flags, repeated evidence, identity/policy
change and disposition relief. Verdicts and fixtures are immutable inputs.

Remaining for done_when: (1) the brief hook in pressure_relief.brief_lines (held by
bootstrap-recovery-admission) and a live observer that reads scorer output at source; the #2274
base pin is only in README prose, so the observer needs it emitted structurally or verified as
here (code_diff equals git diff 4506ffb5..6ec25f36); (2) frontier.yml/ci_scope.py entries so CI
runs this suite (it ran locally only); (3) independent review of authority and gate semantics
before activation. The journal named in #2284 was never added; no further exposition written.

A second read of the code (same session, so not the required independent scrutiny) found
fail-open paths, now closed and tested: a recorded disposition is honoured only after
validity and currency checks, and tampering changes identity (computed digests); unobserved
current pins, queue, target verdicts or empty parity are unknown; unknown safety is a risk,
not a pass; a FAIL without a measured secondary timing veto is unknown; local parity needs
real hashes; gate kinds match explicit patterns (a failed gain gate is not a hard failure,
an unrecognised one is unknown); an owner-reserved loss keeps its single needs_louis exposure;
#2274's base is checked against the pinned base blob of src/parallel.rs (a57beb53) in the
recorded code_diff, and is unknown without it.
