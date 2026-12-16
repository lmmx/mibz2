claim: decoder-composition--worker-survival-safe-stack
by: codex
outcome: done
evidence: [report](../../research/composition-probes/worker-survival-safe-stack/direct/README.md), [freeze](../../research/composition-probes/worker-survival-safe-stack/direct/PROTOCOL.md), [raw](../../research/composition-probes/worker-survival-safe-stack/direct/raw/)

Continued #3499 at 0afb91df. Historical W/stock on the missing two-worker
JCC-32B reader cell was unresolved, CPU 1.0660 [0.6880, 1.6517] over six
pairs. The original combined arm missed its default gate. The old safety
description overlooked three H wrappers, now removed from the research
source. Keep prior H timings pinned to the original file. Fixed both
large-pipe deadlock and valid-mutation checks in the original verifier.

Three executable 0.5.31 workers tested address-coded first-return words,
compact ordinals and a 12-bit projected tape. C reduced writes to
dead links 68.81% versus S and 37.62% versus W on 81 development blocks.
A ranked first on development CPU. It returned exact Wikidata ×4 bytes,
addressed 928 of 932 Open blocks and fell back on four.

Stop the transfer. Eight direct pairs gave A/S API 1.0543 [0.8772,
1.2673] and CPU 1.0471 [0.9430, 1.1627]. A/W CPU was 1.0581. Aligned
A/S CPU 0.8520 [0.7479, 0.9706] did not settle API. A evacuated
235,675,648 B against 130,120,896 S and 65,061,360 W. Load 19–32 with
a shared four-CPU quota precludes any i9 inference. The stock worker,
workstation queue, campaign and production paths remain unchanged.
All 202 timed observations reconciled. Guards exceeded the 3% CPU bar
on runs, pattern and onebyte. See the report for the full intervals.
A further design would have to keep the address semantics and avoid
copying the whole tape without adding C's per-visit packing work.
No workstation qualification or follow-up claim is requested.

incidents: none
