# All c=1 charts on a W16 tape

The event objective gives one unit to any ordinary output copy or contiguous literal dispatch. It has no minimum copy length. All census output coordinates refer to RLE1-encoded bytes in physical block order. The proxy builder uses explicit cyclic suffix ranks as an independent source of connection endpoints. The solver itself consumes two disjoint, text-ordered chart lists and the baseline tape. The standalone witness checker requires only Python. The W16 censuses require NumPy as well.

## Reproduce

```sh
python chart_event_greedy_check.py
python c1_certificate_sweep.py --check
python w16_all_chart_census.py --check
python c1_same_source_check.py --check
python bundling_floor_check.py --check
python c1_certificate_sweep.py JSON JSONL RUST
python w16_all_chart_census.py JSON JSONL RUST
python c1_same_source_check.py JSON JSONL RUST
python bundling_floor_check.py JSON JSONL RUST
```

Supply the same three raw inputs as the repository script docs/journal/2026-12-08-routing-and-spelling/emission_envelope/context_free_overlays.py at 9775f7989. The JSON input concatenates its three JSON files in order, JSONL is its notebook runs.jsonl, and RUST is its decompressed corpora/text.bz2. Each census takes the first 200,000 raw bytes, yielding 200,123, 200,171 and 177,636 encoded bytes. The W16 reference and token-expansion dependencies from the preceding archive are included here.

## Comparisons

The native-arena baseline coalesces only physically contiguous literal sources, and adjacent ordinary copies of equal displacement within their non-overlap cap. The packed baseline counts consecutive literal destinations as one dispatch and leaves packing work unpriced. The token column uses earlier nonoverlapping repeats over canonical W16 event names with total certified width at least 8. The all-certificate sweep admits arbitrary byte subranges of a certified token repeat. The separate byte-grid planner retains whole token boundaries. Their optima agree on the proxy cases shown.

| Input | Native baseline | All c=1 | Tokens | Tokens and c=1 |
|---|---:|---:|---:|---:|
| JSON | 14,027 | 10,255 | 5,850 | 5,758 |
| JSONL | 6,711 | 3,572 | 2,226 | 2,155 |
| Rust | 19,752 | 17,947 | 15,963 | 15,613 |

c1_same_source_check.py additionally lets baseline copies and chart copies of the same physical displacement fuse across their original instruction boundaries. On the native baseline plus charts alone the resulting event counts are 10,243, 3,569 and 17,947. The displacement cap is enforced after the evidence is joined.

bundling_floor_check.py freezes the physically ordered c=1, L=8 greedy overlays. It compares matched-forest uncoalesced tapes. The minimum is over *all width-only coarsenings* of the elementary tape, with any original event allowed as a singleton. Negative results indicate that width information alone does not certify a net saving for that fixed overlay plan. They are not predictions for an optimal subset.

These are instruction counts. The scripts do not benchmark acquisition, collector or emitter time, and do not apply a decoded-output entry-state relaxation.
