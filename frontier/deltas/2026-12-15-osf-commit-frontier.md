claim: decoder-composition--osf-commit-frontier
by: codex
outcome: done
evidence: [safe worker, code pins, tests, timing rows and replay](https://github.com/lmmx/mibz2/tree/ae2a87322a2fc74c21fe6588553c99f5d741e7bd/research/composition-probes/osf-commit-frontier)

Implement the #3473 checkpoint inside the worker, using one speller.
Remove grants, mode switches and TLS. Both the matched port and the
delayed CRC variant passed 255 enabled tests each with six ignored.
Coverage includes off-cycle rebuild and all binary inputs through
length 13 at all seams. On the four-CPU VM, 16 shuffled pairs through
the last borrowed byte on Wikidata ×4 gave port/earned .9981
[.9116, 1.0929], delayed/earned 1.0113 [.9126, 1.1206]. Keep the
simpler safe port for composition. No incremental paid gain.

Replaying the same 233 blocks exposed both search and CRC cost.
An isolated overlap detector and fold initially took 69.086 ms.
Forcing compile-time field powers reduced that to 31.425 ms,
still above 28.548 ms for the matching control. Stop that trial.
A separate direct-spell-fused-clmul-settlement investigation was
visible by then. Preserve diagnostic pins only. No new unsafe code
integrated, no adoption or workstation claim.

The two checkout views of this investigation had different frontier
identities. Verification correctly refused the temporary worktree.
The original holder verified and published the identical tree.
