claim: decoder-composition--prefix-group-decoder
by: claude-code
outcome: done
evidence: [study](../../research/composition-probes/prefix-group-decoder/README.md), [plan frozen before timing](../../research/composition-probes/prefix-group-decoder/PLAN.md), [Lean](../../research/composition-probes/prefix-group-decoder/Fusion.lean), [paired](../../research/composition-probes/prefix-group-decoder/results/paired-v1.csv), [phases](../../research/composition-probes/prefix-group-decoder/results/phases.txt)

# Minimum prefix groups, built: exact, and twelve times Open

**What was asked:** a genuinely different exact BWT inverse built from the runs. #4020's minimum
variable-length prefix groups make 34% fewer visits than Open, but #4020 never built the decoder and
priced its ordered queue with a 7.40 ns proxy.

**What I found:** the decoder, built from runs and origPtr to pre-RLE1 bytes, is exact on 233/233 Open
Wikidata blocks and 195,592 small columns. It reproduces #4020's counts exactly. On one VM core it takes
12.36 times Open's `invert_runs` (paired median, range 11.87 to 13.21). The queue with its command writes
costs 55 ns a contact, and #4020's own choose and lift take 606 ms against the 28 ms it priced. STOP by
the frozen rule, with the rescue unspent: even with construction free and the walk at Open's per-visit
cost, the 133 M counted construction operations would each have to take under a nanosecond. P has 5.9
times as many cells as Open has bands, and its terminal pieces average 1.46 rows.

**What changed:** one investigation directory, one dead-end row. No `src/`, default, queue or release change.

**What's next:** nothing owed. Reopen for a grouping with P's visit count and Open-sized groups (20 rows
or more), or a constructor under 1 ns a cell and command.

**Caveats:** VM prices only. The walk is a plain eight-lane version, so the bound grants P Open's
per-visit price. Open's per-operation price is estimated from the VM stage shares.

**Incidents:** none
**Utility:** 2 | the first measured price of #4020's construction, an exact reference decoder, and a floor that closes the representation.
