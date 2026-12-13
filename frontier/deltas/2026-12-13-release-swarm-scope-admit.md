claim: release-swarm-scope
by: claude-code
outcome: done
evidence: master 7171cff1; frontier/claims/release-swarm-scope.toml; frontier/claims/significant-release-initiation.toml; `swarm.py regulate` at 7171cff1 (open 14/25, `admit:release-swarm-scope` eligible); live holds admission-read-window (frontier.py) and performance-tradeoff-pressure (pressure_relief.py)

**What was asked:** Consolidate release-swarm-scope, offered by the regulatory projection as `admit:release-swarm-scope` within 14/25 during regulatory swarm 20261213T155654Z-1a9cb8.
**What I found:** The obligation is still wanted: SWARM.md names this claim as the qualification for any multi-peer `release swarm`, and until it lands only the serial fallback exists. Nothing implements it yet. Its seven owned paths collide with live work: `frontier.py` is held by admission-read-window until 00:00Z, `pressure_relief.py` by performance-tradeoff-pressure until 00:02Z, and five consolidation holds taken in the same swarm will want `swarm.py` or `frontier.py` next. Admitted as written, it could not be acquired today. Separately, `release_completion_state` treats every `release-*` id as a version, so this claim itself is rendered in `brief` as a spurious `gate-failed` release "vswarm.scope"; that is defect (c) already registered under significant-release-initiation, not a reason to rename this card.
**Decision:** Admit (idea to open, 14 to 15 of 25) and narrow the order of work. The first take owns only a new read-only module, `frontier/tools/release_scope.py`, and `tests/test_release_scope.py`, importing the existing release-completion and conflict helpers instead of reinterpreting gates. CLI wiring in `swarm.py`, brief/pressure integration and the SWARM.md text follow in this same claim once those paths free. Purpose, frozen stop test and done-when are unchanged.
**What changed:** `status`, `owned_paths`, one appended consolidation paragraph in the question, and two links (this delta and significant-release-initiation). No code, gate, frozen verdict or authority changes.
**What's next:** An ordinary `claim release-swarm-scope` on the narrowed paths and the read-only projection with hermetic fixtures; independent exact-head review before any launch uses it.
**Caveats:** Hold overlap read from `hold/*` leases on origin at about 16:15Z; consolidation holds carry no paths, so later contention is inferred from their cards.
**Incidents:** none
**Utility:** 1 | makes an owner-requested regulatory capability acquirable today instead of queued behind unrelated live holds.
