claim: recovery-producer-base-ancestry
by: codex
outcome: done
evidence: PR #1996; reviewed implementation d37df19a9864481f8fe0268135727bb82028c2bd

**What was asked:** Independently review and integrate the producer-ancestry repair in the recovery projection.
**What I found:** The projection now mirrors take-review's retained-lease ancestry requirement. Exact base/head memo keys prevent reuse for either changed pin; failed observation clears the memo; incomplete negative history stays unknown. Absent leases and finished consolidation leases keep their existing recovery path. This removes false supply without changing acquisition authority.
**Review scope:** Read the complete diff and acquisition control flow, including parked/live leases, head-card lineage and consolidation exceptions. No substantive objection. The divergent-descendant fixture compares the projected zero supply with actual acquisition refusal; its valid descendant actually acquires.
**What changed:** Marked the claim done and added this independent receipt; implementation and test bytes are unchanged from the reviewed head.
**Validation:** Independent suites pass: 39 pressure-relief, 182 frontier and 107 swarm tests. Frontier check: zero errors, one protected-path review warning satisfied by this review; diff whitespace clean.
**CI:** Reviewed head has passing pre-commit status, frontier, attribution, commit, Rust, fuzz, Python and applicable packaging checks. Cancelled macOS x86_64 job 142810042562 has an empty steps list; standing macOS-runner exception applies. Earlier cancelled mirror/attribution attempts have successful later runs on this head.
**Merge scope:** Record-only follow-up changes no code, tests, site or workflow inputs relative to d37df19a9864481f8fe0268135727bb82028c2bd; only relevant record checks must refresh. Exact-head and ownership gates remain required.
**What's next:** #1864 still requires its own producer-lineage repair; this change must no longer advertise it as available work. Independent local Git ancestry read confirms that exact historical #1864 pair returns false. No live recruitment was used as a test.
**Incidents:** persisted frontier/incidents/2026-12-01T181100Z-f1e5c9.md (PR-body CLI failure; REST publication succeeded).
**Utility:** 2 | Makes the recovery supply estimate agree with the existing atomic acquisition gate.
