# Map part "prices": primitive price sheet and pricing recipe (SKELETON, in progress)

Question: what does every primitive a new exact inversion mechanism might use cost (i9 1T/10T unit
prices and floors per stage, VM primitive timings), with provenance; and how to price a hypothetical
body against a hole (holes.py, cost-map plan.py), converting ns/unit to x1 ms over the 233 blocks.

Plan:
1. Sources: docs/site/stages/*.md, research/cost-map/{results,price-provenance.json,i9-floors.json,plan.py},
   bulk-operation-synthesis/prices.py + bench_primitives, synth-operation-holes/results/*.txt (holes-wt).
2. Extract per-unit prices + floors; VM primitive timings (gather L2/L3, chase step, store, memcpy by
   length, mispredict, elimination step, list-node op, sort/item, CRC/B, RLE1/B, first touch/page).
3. Conversion constants (n, r, m, strips, bands, steps for x1 233 blocks; x1 ms = count * ns / 1e6 / 10?).
4. Worked recipe with holes.py and plan.py.
5. baseline-vm.csv record.

Status: reading sources.
