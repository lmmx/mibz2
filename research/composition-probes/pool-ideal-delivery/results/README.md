# Shared VM engineering screen

Pin `db13a0b2b04455ac8516f2686224cc02a21381d5`, same source as the reviewed recipe.
Eight paired rounds, Wikidata x1, 3 requested threads, 2 pool workers and 8 slots.
The [224 raw processes](vm/raw_runs.jsonl) have SHA-256
`115552c6aa3016a2dbb79fe1efde325eb31758e8412d12dff9305e9473da0648`.
Zero failures. Both outside-clock checks agreed with libbzip2 on 209,700,196 bytes.
The [score](vm-score.json) reproduced byte for byte from these rows.

```sh
d=research/composition-probes/pool-ideal-delivery
python3 "$d/analyse.py" vm "$d/results/vm" --expect-head db13a0b2b04455ac8516f2686224cc02a21381d5
```

No single or complementary pair passed the screen's full confidence rule. CPU contention
on a VM with a four-CPU quota made the timings extremely noisy. The diagnostic
all-real/default wall ratio was 1.168 [0.534, 2.555], outside the physical drift
window at its center. The instrumented process kept 25,120,236 bytes of scanner
stores, 119,709,144 of construction, 33,508,597 of MTF, 209,707,092 of RLE1 and
209,697,662 of emissions. Its peak RSS was 19.21 times the uninstrumented process.
These engineering data cannot renew a physical receipt.

All 233 recorded Open routes took the shipped tour. C replay copied 106,270,324 edge
bytes. CE did not copy these edges but paid for the full emitted-byte copy. CE/all-real
was 0.456 [0.300, 0.693]. C conditional on E was 0.470 [0.226, 0.975]. E conditional
on C was 0.523 [0.255, 1.072]. The log interaction interval included zero
(−0.619 [−1.817, 0.578]). There is a joint oracle signal to investigate, but no
demonstrated complementarity or evidence that the entire saving is available to a
real decoder. The [suffix comparison](../suffix/README.md) tests a specific temporary
representation at this boundary. Wakeup/control was 1.025 [0.624, 1.684] on Read and
0.659 [0.297, 1.463] on lending. The original i9 decision stays open.

The [size-aware buffer comparison](../reuse/README.md) has separate control binaries
and paired results. The [receipt helper](../readback/README.md) checks only a completed
physical run at the reviewed head. Neither changes the registered physical comparison.

The [comparison table](../findings.tsv) joins the three registrations by API.
All times are exploratory VM observations. The current [i9 queue card](https://github.com/lmmx/mibz2/blob/5d00333bb4ff591f6e0f3344f4ecd4781fae26f1/frontier/claims/pool-ideal-delivery-i9-queue.toml)
covers the primary 28-arm screen alone. The two later engineering variants
stay separate. Both reduced specific logical writes. Neither met the rule
to recommend a physical comparison. Neither closes a physical opportunity.
