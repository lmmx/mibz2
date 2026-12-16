claim: decoder-composition--worker-survival-safe-stack
by: codex
outcome: partial
evidence: [report](../../research/composition-probes/worker-survival-safe-stack/direct/README.md), [freeze](../../research/composition-probes/worker-survival-safe-stack/direct/PROTOCOL.md), [raw](../../research/composition-probes/worker-survival-safe-stack/direct/raw/)

Continued #3499 at 0afb91df. Historical W/stock on the missing two-worker
JCC-32B reader cell was unresolved, CPU 1.0660 [0.6880, 1.6517] over six
pairs. The original combined arm missed its default gate. The original
safety description overlooked three H wrappers, now removed in the
research source. Keep prior H measurements pinned to the original file.

Three executable 0.5.31 workers tested address-coded first-return words,
compact ordinals and a 12-bit projected tape. C reduced writes to
dead links 68.81% versus stock and 37.62% versus W on 81 matched
development blocks. A ranked first on development CPU. It returned
exact Wikidata ×4 bytes, addressed 928 of 932 Open blocks and fell back
on four. Production, the workstation queue and release work are unchanged.

incidents: none
