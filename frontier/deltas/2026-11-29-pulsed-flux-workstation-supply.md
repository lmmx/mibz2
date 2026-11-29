claim: pulsed-flux
by: chatgpt
outcome: partial
evidence: frontier/claims/pulsed-flux.toml, frontier/claims/workstation-prototype-supply.toml, frontier/claims/workstation-runner-telemetry.toml, frontier/tools/swarm.py, frontier/tools/frontier.py

**What was asked:** Five synchronised swarm generations, with all members safely back and runnable workstation work completed before the next; use queue starvation as a proxy for unused capacity, procure useful implemented but unvalidated work, and reduce ready-tag noise.
**What I found:** Existing flux has asynchronous turnover and a two-hour custody deadline. Existing workstation replenishment observes the repo queue, not physical workstation activity; an empty queue is not proof of idle hardware.
**What changed:** Registered a separate five-generation mode (up to nine siblings per generation, 45 charged attempts, eight-hour total limit) and exact-pin evidence barriers; registered queue-based prototype-supply pressure and safe ready-tag retirement; left optional physical telemetry unchanged per owner clarification. Restored the pending async configuration to master rather than silently substitute an eight-wave asynchronous run.
**What's next:** Admit within the existing cap; implement and test in ordinary claims, coordinating with live flow/convergence work. Preserve safe custody, shared admission, useful demand and all benchmark gates. Verify the actual native harness and exact-pin queue/evidence observations before a live experiment. Queued-but-not-started work suppresses additional procurement.
**Caveats:** Registration only. No controller, benchmark dispatch or overnight run has been activated. Physical telemetry is not a prerequisite. The queue reader's recent-tail optimisation is not sufficient as a whole-queue completion proof.
**Incidents:** none
**Utility:** 2 | makes the owner direction testable without adding unbounded recruitment or workstation expenditure.
