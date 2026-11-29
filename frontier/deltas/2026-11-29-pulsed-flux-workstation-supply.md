claim: pulsed-flux
by: chatgpt
outcome: partial
evidence: frontier/claims/pulsed-flux.toml, frontier/claims/workstation-prototype-supply.toml, frontier/claims/workstation-runner-telemetry.toml, frontier/tools/swarm.py, frontier/tools/frontier.py

**What was asked:** Five synchronised swarm generations, with all members safely back and runnable workstation work completed before the next; sense unused workstation capacity and procure useful already-implemented, unvalidated work without spurious activity.
**What I found:** Existing flux has asynchronous turnover and a two-hour custody deadline. Existing workstation replenishment observes the repo queue, not physical workstation activity; an empty queue is not proof of idle hardware.
**What changed:** Registered a separate five-generation mode (up to nine siblings per generation, 45 charged attempts, eight-hour total limit) and exact-pin evidence barriers; registered prototype-supply pressure; recorded the owner's narrow telemetry direction on the existing claim. Restored the pending async configuration to master rather than silently substitute an eight-wave asynchronous run.
**What's next:** Admit within the existing cap; implement and test in ordinary claims, coordinating with live flow/convergence work. Preserve safe custody, shared admission, useful demand and all benchmark gates. Verify the actual native harness and workstation telemetry before a live experiment.
**Caveats:** Registration only. No controller, physical telemetry, benchmark dispatch or overnight run has been activated. The queue reader's recent-tail optimisation is not sufficient as a whole-queue completion proof.
**Incidents:** none
**Utility:** 2 | makes the owner direction testable without adding unbounded recruitment or workstation expenditure.
