claim: pulse-local-custody-barrier
by: codex
outcome: done
evidence: #1808; #1784; #1904; regression commit 6db60715; tests/test_swarm.py

**What was asked:** Integrate existing pulse work and let independently custodied harnesses run while retaining the custody, spending, evidence and admission gates.
**What I found:** With 32 prior departures and an empty exact-pin backlog the old generation-five replay still rejected an unrelated launching batch. The paired active/stopped replay now admits one peer with four eligible actions, three pending arrivals and three available native slots.
**What changed:** New finite and pulse records identify the dedicated launcher checkout. Shared barriers classify same, different and unknown custody. Legacy attribution needs native corroboration and a current record SHA. The controller checks budgeted holds, counts eligible review transfers separately and checks capacity again before overlapping creation. Per-run CAS, generation and next lifetime ordinal guard charges. A lost acknowledgement cannot stop a registered run.
**Independent review of 96072f5d:** Three bare-origin reproductions identified an incumbent flux charging alongside an unregistered pulse, a legacy pulse attesting away its own newer batch, and a missing lifetime counter admitting a replay. The amended controller checks outstanding recruiters on flux charges, applies positive local ownership evidence to legacy attribution, and validates every generation and the lifetime total before admission.
**What's next:** Exact-head independent integration of #1808. Antigravity execution needs its native independent creation, terminal/process/clone checks, physical retirement and bounded wait. No existing run was reopened or extended.
**Caveats:** Native observations, distinct available work and legacy attribution are cooperative. A generation plan reserves no work. Provider enforcement, ordinary exclusive reservations and exact-head take-review remain authoritative. Native retirement and physical workstation state cannot be inferred from Git.
**Incidents:** none
