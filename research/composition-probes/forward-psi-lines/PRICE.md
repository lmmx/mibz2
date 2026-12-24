# Admission for the two-stage exit graph

The graph frozen in 2770d5a16 passes its [separate price](results/relay.txt). [Per-tile counts](results/tiles.tsv) reproduce the three old overflow witnesses and every other old maximum exactly. No new timing. The first-hop slot reservation changes the worst span from 64,032 to 63,136 on text, 66,016 to 65,120 on e and 54,496 to 52,928 on pattern. The maxima are properties of these real columns. Synthetic and future inputs still require checked fallback.

| Input | Lines with bank | Reserved bytes | Reduction | Extra ms | C target | E target | C at break-even | C at 5% | Joint / stock |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| text | 31,628 | 2,424,832 | 30.67% | 2.87 | 120.34 | 157.06 | 86.80 | 61.30 | 1.138 |
| e | 31,693 | 2,425,208 | 32.20% | 5.48 | 226.37 | 287.99 | 184.33 | 136.83 | 1.089 |
| pattern | 30,674 | 2,424,832 | 32.38% | 5.73 | 53.46 | 231.81 | 86.34 | 64.84 | 0.897 |

Each target E includes the 12% sensitivity discount and 100 ns per segment. Without the discount, text and e miss at 1.224 and 1.171. A 90 ms pressure allowance leaves 56.46 ms on text in the optimistic case. This earns only a paid experiment. The tighter measured 1.10 cutoff still applies. A whole-call claim would require uninstrumented measurement, then a separate decision on real hardware.

## First paid implementation plan

Use the existing trusted widths in one marginal pass. Partition F by those margins. A running array of letter cursors sends the monotonically advancing L labels to the concatenation of ordinary F positions, with eight spare halfwords following each letter. Use a ramp with the two header positions already skipped after each 30 outputs. A record crossing a boundary in the source labelling splits at that boundary. Scatter eight values per store, overwriting any extra entries on subsequent arrivals. The letter gaps keep spills from overwriting another letter's already completed positions.

Use the same allocation for the final aligned table. Expand from high F positions to low. The start of the final table is at least 2048 halfwords after the start of the temporary one. No unread temporary field may be overwritten. Charge this pass, the extra prefix in the scratch allowance, all marks and mapping. Reserve and charge scratch against the original 256 KiB allowance. Read both operands by the same physical row and follow 30 steps at a time. Test independent forward arrays, the entire post-walk table, the ordered join from the primary, corrupted streams and all charged real blocks before timing.

Reproduce after REPLAY.md with `python3 "$P/relay_count.py" "$V" "$V/results"` and `python3 "$P/relay_price.py" "$V/results"`. To check the archived decision offline, use `python3 "$P/relay_price.py"`.
