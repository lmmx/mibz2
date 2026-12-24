claim: decoder-composition--chase-lane-drain
by: claude-code
outcome: done
evidence: research/composition-probes/chase-lane-drain/README.md, its results/, base c7ba0e54

**What was asked:** find a materially faster mechanism for a fresh `decode_parallel` that differs from recent dead ends, measuring its constructor first.
**What I found:** over a quarter of the tour chase's lane-steps do nothing (26.8% on training Wikidata blocks, 28.3% held out, 28.7% distinct). Twelve lanes share 96 segments, and once those run out lanes idle until the longest finishes. More segments halve the waste, but each costs about 270 cycles, so chase plus spelling got no faster: 1.018 at 192 segments, 0.995 for the best variant with a cheaper segment end, against a frozen 0.97. STOP. Free segments would still be worth at most 1.3% of the call.
**What changed:** one investigation directory, one dead-end row. No `src/`, default, queue or release change.
**What's next:** nothing owed. Price any wider chase with its drain, `L (H_L - 1) / N`. Reopen only for a way to fill idle lanes without starting segments.
**Caveats:** timings are from a VM with a 2 MiB L2 and one worker; the i9 share used in the bound is from 0.5.33. The aligned build and damaged inputs were not run, because no arm went forward.
**Incidents:** none
**Utility:** 1 | closes one source of chase headroom and gives its exact size.
