claim: contiguous-large-output
by: claude-code
outcome: partial
evidence: research/composition-probes/contiguous-large-output/README.md, research/composition-probes/contiguous-large-output/vm/wikidata-x8-t4.jsonl
verdict: positive

**The direct contiguous route no longer decodes an output past 1 GiB twice.** Since 0.5.31 the route clamped its output estimate to its 1 GiB reservation, so the guard `capacity > limit` never refused. A larger output filled the gigabyte, was discarded at the first block that did not fit, and was decoded again by the stream route. The route now reserves the whole estimate lazily zeroed, falls back to the former 1 GiB reservation only if that allocation fails, and then grows the destination for blocks of known size between epochs that keep their plans. On the 4-vCPU VM at four threads, Wikidata x8 (1.68 GB out) took 786 ms against 1597 ms before and 1059 ms on the stream route; x4 is unchanged. An injected small reservation and a hard limit are now tested; every input accepted before stays accepted. The i9 measurement above 1 GiB is pending, and the merge waits for v0.5.33.

Utility: 3 | Removes a whole wasted decode from every >1 GiB direct-route call.

incidents: none
