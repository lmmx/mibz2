# Layered literal paths in one packed minimum

Investigation `decoder-composition--fenced-prefix-links`, 24 December.
Pin `c62ca639ea2f04778674b1b8b3c06f4d1f67ef05`. Crosses constructor golf.
Scope is an optimistic construction gate on fresh `decode_parallel`.

## Changed assumption

[#3963](../../permutation-constructor-probes/radix-inline-wire/README.md)
contracts earlier arrivals, selects an eligible suffix by comparing codes,
checks a sentinel for every source and counts deletions in the loop. The
[bitset and pull](../../../docs/journal/2026-12-22-psi-closure-decay.md)
used a binary cut and separate membership data. Both STOPs stand.

Instead assign bytes to ordered layers and close each new layer over
**all suffix words** made by earlier layers. Give each source d a
contiguous interval for prepending d and place the code for d alone
immediately after the interval. Leave a hole at each threshold. All
eligible wiring, including arbitrary path lengths within the layer
depth, should be expressible as

```text
new[u] = (base[d] << b) + min_unsigned(new[v], (fence << b) + v)
```

where v is the original successor. This should allow simultaneous
batches with no classification, choice of two different payloads,
source protection test or deletion counter in the inner loop. Block
all 96 anchors, including the mark, between layers. The working graph
remains 4m bytes. This is a different operation from squeezing links
or changing the retained set. No new unsafe code.

## Oracle and decision

1. Before any paid experiment extract the actual wired graph on
   `corpora/wikidata.bz2`, SHA-256
   `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`,
   with the stock public output unchanged. Train on the first 117 Open
   blocks, apply the locked tables once to the last 116. Ignore all
   held-out values until selection is frozen. Require parity of m and
   actual admission with the 10T panel, including bypasses on WD and
   every non-Open guard. Use the reconciled 0.5.35 prices unchanged
   across these corpora. No credit for LONG, construction upstream of
   wiring, compact links, CRC, output pages, memory or fallback.
2. Derive opportunity from a directed count matrix of labelled arrows.
   Predict visit deletions and lookups exactly for any fixed colouring.
   Check against every arrow and original cycle, all protected marks
   and the production AA bounds. Exhaust all small permutations including
   disconnected cycles. Include explicit obstructions to relaxing the
   fence or protection. A failed prediction voids that arm.
3. Fit at most three tables, one two-layer control plus deeper closures
   with at most 12,000 reserved slots. Use only training counters.
   Optimise visits and a lookup-priced objective, never timing. Freeze
   the proposed table(s) and decisions in this record before held-out.
   Require space left for the original dictionary and sentinel at the
   original packed width, otherwise charge the unchanged route.
4. Use the exact inverse of `research/cost-map/plan.py`'s positive
   overlap rule at 3% and 10 GB/s. One common charge per avoided chase
   and row spell, also show the 117 core-ms fixed sensitivity and the
   earlier pair-spelling replica. If free construction cannot clear 3%,
   STOP that arm. Otherwise test the cheapest credible legal constructor
   before developing a consumer. Require 3% after incremental wiring
   cost on the held-out set in **both** builds, at the reconciled central
   price with the optimistic row credit. Report sensitivity to the
   earlier 0.294 and 0.453 ns prices. No positive result inferred from
   a VM. No paid C+E record without the entire consumer.
5. At most two paid layouts on a frozen table (or one apiece on two
   frozen tables). Pinned VM core, interleaved stock queue and candidate
   in a disposable export, matched default and 32-byte branch alignment,
   warm-up then twelve counterbalanced observations per block per build.
   Sum per-block medians, preserve raw pairs. One run per valid build
   per arm. Record costs deliberately omitted from this gate. A survivor
   must pay for the missing dictionary, exact visit and cycle validation,
   interval edits, memory, CRC, malformed input, resource refusals,
   actual whole calls and independent normal acceptance gates before
   adoption. No `src` change, release work or physical run here.

Bound this investigation to two hours from acquisition, including
repairs. Leave a reproducible obstruction or a scoped handoff for a
surviving implementation. Evidence and integration may follow.
