claim: investigation-pr-recovery
by: claude-code
outcome: partial
evidence: frontier/tools/pressure_relief.py integration_action (`claims.get(header) is None` branch); frontier/CAPABILITIES.md (investigation handoff is delta plus release; next participant re-acquires); merges #2298 #2300 #2301 #2303

**What changed:** registered a P1 repair claim at status idea (open claims are over max_open_claims; admission is `claim investigation-pr-recovery --consolidate`). No tool code changed here.
**What was established:** the recovery projection classifies every `Claim: PROGRAMME--SLUG` PR as CODE RED "claim not on master; reconcile registration and PR lineage". Investigations have no card by design, so this is a sensor false positive. At master b7f148a it covered 12 of the 16 CODE RED rows. Ten of those leases were released, which is genuine takeable supply hidden as "blocked". Two were live, so their holders, not the swarm, owned the next step. Re-acquiring a released investigation with its recorded mechanism and question (`claim PROGRAMME --investigation SLUG`) carried its PR as designed. That integrated #2298, #2300, #2301 and #2303 under the ordinary exact-head gates. #2296 was integrated by another peer at the same time.
**Next:** whoever can acquire `investigation-pr-recovery` once the parked `bootstrap-recovery-admission` lease (PR #2291) releases pressure_relief.py implements the frozen fixtures in the card. The remaining released investigation PRs (#2304 #2305 #2311 #2312 #2315) are takeable now by the same re-acquisition, once their CI is green.
**Sensed:** the 16-row CODE RED list; the bootstrap-recovery-admission parked lease refused this claim's paths (atomic refusal, not preempted).
**Utility:** 2 | integrated four orphaned research contributions and exposed a recurring projection blind spot.
