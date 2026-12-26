# How much extra CPU work appears between four, eight and ten places?

26 December, archived i9 `bench-par-fused-breadth-i9`,
`6b975d1ccc49abb382249aa347adf0c67a687008`. A width control,
separate from [the contiguous comparison](WIDTH.md).
Evidence search at `a60552acc7de` includes `par_fused_into`,
`par_fused_inmem`, `par-fused-breadth`, `all_8t`, `8t scaling`,
`delivery contract`, `recycled worker`, `worker-kernel-stack`,
`spare scanner` and `pooled workers`. The [prior readback](../../../frontier/deltas/2026-12-19-par-fused-breadth-promote.md)
already gives about 133 and 109 ms at eight and ten for callback
delivery. [The low-width study](../par-fused-lowt/README.md)
shows about 250 ms and 990 ms CPU in the all-four cell. They also
explain why the default stream can use more than four places.

1. Recheck receipt, code, build, grid, disposition, inputs and order.
   Only on the successful cooperative path: the callback and lent
   reader both ask for a team including the caller and recycle
   whole blocks as they go. Keep each arm and layout separate. One
   process per reading. No single contiguous output on either.
   The callback label is unrelated to the parked caller-buffer API.
   The harness does not record whether a fallback occurred.
2. Compare arithmetic means, using all twelve measured calls per
   group. No pairings between placements. Primary contrasts
   are unpinned 4→10, 4→8 and 8→10 on ×4. Secondary are the same
   three on ×1, plus pinned 1→unpinned 10 on ×1. The one-worker
   cell on ×4 and all 20-request cells are missing. Keep other
   placements as checks of occupancy, including pinned four vs
   unpinned four. Width and host conditions can change together.
3. At width n, for wall T and CPU C, H = nT − C. Report H even
   when negative. For a→b, L = bT_b − aT_a = ΔC + ΔH. Divide all
   terms by b for the wall difference over ideal scaling. This
   accounts for changed work per call, including stalls and system
   time. Do not call it all contention. Record user, system and
   minor-fault changes, with no additional price per fault.
4. CPU uses differences of `/proc/self/stat` fields at 100 ticks
   per second, on each side of the wall. Allow 10 ms on each of
   user and system and a further 1 worker-ms combined for time
   outside the wall. Take a sensitivity case at 5 extra. Each
   T can vary by 0.5 µs. Give the clock errors no averaging
   discount. Report each contrast using the raw intervals and
   separately intersect per-reading C with [0,nT] assuming no
   excess participants after worker teardown. Preserve any empty
   interval as a conflict. Test a majority by bounding 2ΔC − L
   jointly with T, since T also limits C. Check on small cases.
5. Forecast for every layout and delivery on ×4: 4→10 loses 6–13
   ms wall over ideal scaling. Even with the 1 ms allowance and
   without the capacity intersection, increased charged CPU should
   still account for at least 2 ms of it. With the capacity
   intersection expect a majority at 4→10 and a positive minimum
   at 4→8. At 8→10 expect 0–6 ms over ideal and the signed interval
   for ΔC to include zero before the intersection. Forecast a
   smaller 4→10 loss in absolute ms on ×1. Expect the ×1 1→10
   comparison to have a positive gap but an inconclusive majority
   after the intersection. Keep all misses and signed values.
6. This is conditional evidence from different code with different
   output ownership. A dedicated scanner, a contiguous output and
   width-specific path switches can each change the result. Leave
   the current public split, the stopped mechanisms and the
   registered i9 decision unchanged.
