claim: pinned-trim-cliffs-rescue
by: codex
outcome: partial
evidence: PR #1783 at f1f8d41b545654f950b262afd2edbc9f31cfaa9d, registered base b1b3326b3cec32ba265e085a315951de802dbad7, registration frozen at 49dc89c6aa

**C6 finding.** The reviewed head could pass its dispatch check even if the physical host selected another route. The probe supplied the registered machine facts through `with_machine`. The timed decoder reads its own topology, cache, quota and process affinity. The host precheck confirms the i9 model name, CPU count and full affinity, while the quota check runs separately. Neither observes the plan, worker count, window or kernel that the actual constructor selects under each mask.

**Repair before data.** Each arm now compiles the probe in release mode, runs it under the same CPU spread as the timed child for each pinned count, and inherits the full affinity for the unpinned counts. It archives the requested mask and observed constructor route. The existing validator still requires precisely the two registered changes, including each target's exact old and new route. The decoder, frozen thresholds, pairing and scorer are unchanged.

**Local evidence.** The five scorer tests pass. The release probe on this VM (Rust 1.90.0) reports seven eager workers and a window of 28 at seven requested threads. The simulated i9 would report six lazy workers on the candidate. This exercises the distinction without treating a VM observation as an adoption result.

**Next action.** An independent participant should check the revised probe, current performance inputs and CI at the new exact head of #1783. On acceptance, queue the physical run with the registered base. Read the resulting bundle before deciding adoption. The broader schedule's STOP stands.

**Incidents.** None.
