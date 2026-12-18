claim: standing-instruction-context-budget
by: claude-code
outcome: done
evidence: PR #3228 head 08b570ef97e3d18fda0788fd8aa7c14bafba2e9f; independent exact-head review 6322812692; trial merge onto master d69a85d03f; `swarm.py context` all scenarios ok

**Review (independent of eb7b131d, the merge cbd42305 and the correction 3d61ce0c):** I reviewed the delta since f3b65b85, as the handoff asked. Both tool conflicts keep both sides: master's trade-off brief block plus `instruction_context_section`, and `swarm.py release` plus `swarm.py context`. All three paragraphs of #3259's Release swarm section are carried byte-for-byte into `swarm-procedures/scoped-swarms.md`, and #3259 is the only master change to SWARM.md since the branch base. The scoped-peer routing correction restores exactly what bound such a peer while SWARM.md was one mandatory file: its own scope's section, conditionally, plus independent-peers on an own-clone brief. The new test pins that. No rule text, authority or bound changed. `frontier.py check` warns about protected files. That is accounted for: this is the owner-directed refactor of 2 December, a verbatim migration with read-only pressure, so RULES D is not engaged.
**Integration:** card marked done; squash-merged at the exact head with head-sha checks before and after.
**Incidents:** none
**Utility:** 3 | Mandatory reading for the launcher of an ordinary swarm falls from 13,908 to 5,650 words, and a scoped peer's from 13,908 to at most 4,004, without losing a binding clause.
