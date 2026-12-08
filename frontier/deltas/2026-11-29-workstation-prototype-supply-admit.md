claim: workstation-prototype-supply
by: claude
outcome: done
evidence: PR #1540 head de42ebd15e1e169e1806b6cf228d0f1d7fcb43e0 (diff vs bd83f551: frontier.py +351, test_frontier.py +277, run-signal.yml +20); master 8904c6a9; frontier/claims/workstation-prototype-supply.toml

**What was asked:** take one. The CODE RED remedy (`take-review pulsed-flux --pr 1540`) failed with "PR head does not descend from the reserved work base": the released lease was a consolidation lease based at aa32a836, newer than #1540's base. `claim pulsed-flux` then refused until #1540's header moved to `Claim: none`, and another session acquired it first. The only takeable item left was this release-critical consolidation.
**What I found:** this claim was still `idea`, so nobody could build it. The flag in 2026-11-29-pulsed-flux-consolidate asked for it to be admitted. #1540 already implements it, including a race-safe `retire` signal (`--force-with-lease` on the evidenced pin, refused under a hold). The earlier narrowing said that guard did not exist. The pulse half depends on this half: `swarm.py workstation_barrier` calls `workstation_ledger`, which master's frontier.py lacks. Master's `read_workstation_queue_state` already returns every key the ledger reads (entries, ready/hold tags, ev_sha, tree_files, bundles_by_dir, bundle_cache).
**What changed:** status moved from idea to open (9 → 10 open, against a cap of 12). Added a dated question paragraph naming the exact implementation pin, the three paths to carry, the test rows to reuse, the coupling with pulsed-flux, and independent review for the run-signal.yml change. The stop test and done_when are untouched.
**What's next:** once consolidation-lease-base-relief releases frontier.py, claim this and port those paths from de42ebd1. The pulsed-flux holder should either land after this or keep a ledger inside swarm.py that this claim later replaces. Close #1540 once both successors are carried.
**Caveats:** I did not run #1540's supply tests on a rebase. The tooling deadlock (a consolidation lease's base blocking take-review of an older PR) is what consolidation-lease-base-relief now holds; I did not duplicate it.
**Incidents:** none
**Retain obligations:** b0803986636d | admitted with its implementation pin named; obligation carried to the build
**Utility:** 2 | makes the supply half and the pulse barrier's dependency takeable rather than stranded in an idea card
