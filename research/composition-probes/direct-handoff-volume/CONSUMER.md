# The next reader offsets about 30% of the extra misses

[Prior](CONSUMER-RULE.md) · [Results](results-S/consumer.txt) ·
[Reproduction](cache/README.md#whole-direct-call)

The S writer and search changed the next consumer's cache state.
At 256 KiB, counting only the [wiring bracket](CACHE.md) missed an
offset worth **29–33%** of the extra lower-level data misses. Almost
all the offset is in the interval-length work and bookkeeping just
before recording the tape. The tape walk itself costs slightly more.
None of these deltas measures cycles or ten-thread behavior.

Callgrind counted the entire single-worker direct call on the same
binaries as before. All 16 returned the reference bytes. The outer
edge equals the global summary in every field. The same **line
accounting failure** for masked stores occurs as in the inner study,
explained by the same number of enabled lanes. Use only the full-state
method from that investigation. The inner edge, its dispatcher edge,
and the recovery edge matched the previous observation in **all 16
fields**, including the original differences in branch predictions.
All calls are accounted for. Each file has one Program outside the
ranks plan. Its capture enters the capture total only once.

## Partition

For 256 KiB, S minus control. D means default, J means JCC32.
The lower cache is unified. Counts below are data misses. Other
includes all events outside the three named regions. The raw
report separates the rest of the ranks plan within Other.

| File | Wire and search W | Capture C | Emit E | Other | Whole | Whole change | (W+C)/W |
|---|---:|---:|---:|---:|---:|---:|---:|
| Wikidata D | +70,513 | −20,644 | +933 | −1,362 | +49,440 | +0.214% | 0.707 |
| Wikidata J | +70,908 | −22,451 | +547 | −1,902 | +47,102 | +0.203% | 0.683 |
| Held 256 D | +86,949 | −28,223 | +482 | −1,509 | +57,699 | +0.111% | 0.675 |
| Held 256 J | +87,000 | −27,663 | +1,210 | +130 | +60,677 | +0.117% | 0.682 |

The four offsets lie within the predicted 2–35%. None reaches
the specified 50% materiality cutoff. Within C, the non-record
portion saves 24,212–24,896 events on Wikidata and 29,306–29,346
on the held input. Recording adds 2,445–3,568 and 1,083–1,683
respectively. The larger 2 MiB model gives whole-call changes
+3,946, +7,833, −2,015 and −991 in table order, all below 0.11%
in magnitude. At that capacity there is no stable positive W.

The full call executes 28.42M and 31.66M fewer simulated guest
instructions on Wikidata (1.22% and 1.33%). The held reductions are
1.18% and 1.29%. At least 99.99% of the **absolute** instruction
saving in wiring survives. The denominator includes bulk operations
such as [tape initialization](REGROW.md). It cannot be read as native
retirement. All 44 numerical conditions met.

## Cost implication for S

Holding the same price before composition, using W+C gives a nominal
break-even of 328–337 additional exposed cycles per net event.
Using the full change gives 331–347 cycles. Counting a further
event for each net extra dirty data replacement gives **347–403**
for the full change. This last threshold is higher because the
dirty change turns **negative** (−2,377 and −6,487 whole-call).
The inner-only calculation gave 150–151 cycles under the same
charge. The difference demonstrates why an isolated region can
misprice a handoff. The larger model gives thresholds over 1,500
cycles in every case. No claim that any model is the hardware.
The [reviewed comparison rule](i9/RULE.md) remains unchanged.
