# First-open tape consolidation checks

These checks use the primitive first block, its RLE1-encoded bytes, and a 16-byte inline limit. They price logical events. They do not run the production writer or time planning, literal preparation, or writing. Only Python 3 and NumPy are required. The source snapshot is lmmx/mibz2 at cc53c7ebd. Proxy data are read from the paths you supply.

## Reproduce

Run from this directory.

```sh
python rule_id_match_witness_check.py
python token_repeats_census.py --test
python w16_proxy_overlay_check.py --check
python ordinary_tape_plan.py --test
python w16_mixed_plan.py --check
python token_repeats_census.py JSON JSONL RUST
python chart_same_source.py JSON JSONL RUST
python ordinary_tape_plan.py JSON JSONL RUST
python w16_proxy_overlay_check.py JSON JSONL RUST
python w16_mixed_plan.py JSON JSONL RUST
```

Here JSON, JSONL and RUST are raw proxy inputs. Use the first 200,000 raw bytes of each input from the repository's docs/journal/2026-12-08-routing-and-spelling/emission_envelope/tape_overlay_census.py. JSON concatenates that script’s three data files in its stated order. JSONL uses runs.jsonl. Decompress corpora/text.bz2 to get RUST. The expected encoded sizes are respectively 200,123, 200,171 and 177,636.

## What the scripts check

- rule_id_match_witness_check.py constructs two families of primitive columns and prices their frontiers in cyclic root order.
- token_repeats_census.py builds the unbundled first-open tape, compares raw, structurally interned and exact spelling IDs, and checks overlap-permitting plans by replay. chart_same_source.py measures corresponding whole events at chart sources.
- w16_proxy_overlay_check.py models primary-row isolation, marked-spine rotation and 16-byte literals. The independent check uses explicit LF on rows and earliest-position propagation. The census includes results for taking every chart and for choosing among charts. Its coalescer matches the journal policy.
- ordinary_tape_plan.py computes non-overlapping token repeats and reconstructs minimum-event whole-token plans. The checker uses suffix-tree ancestor queries. Faster LPnF constructions are available.
- w16_mixed_plan.py implements the combined ordinary-copy planner in physical encoded order. It allows baseline fragments, whole-token repeats and a subset of the supplied linear k=1 threshold-greedy byte intervals. It checks every output copy for source disjointness and replays it. Arena bytes are supplied by the reference text. w16_proxy_overlay_check.py independently checks the arena word expansions. The tests compare the minimum against direct enumeration of legal edges on small tapes.

## W16 results at L = 8

| Input | Literal layout | Baseline | Byte charts | Named events | Both |
|---|---|---:|---:|---:|---:|
| JSON | Native arena | 14027 | 6775 | 5850 | 5486 |
| JSONL | Native arena | 6711 | 2590 | 2226 | 2032 |
| Rust | Native arena | 19752 | 15646 | 15963 | 14855 |
| JSON | Packed literals | 3585 | 2689 | 2614 | 2443 |
| JSONL | Packed literals | 3089 | 1253 | 1158 | 1039 |
| Rust | Packed literals | 802 | 679 | 754 | 670 |

Native arena joins physically consecutive arena reads. Packed literals permit one dispatch for any contiguous destination span of literal events and exclude the work of forming its literal payload. Byte charts use exact linear suffix information as an oracle. Each selected chart interval is a single full copy. The token search uses any earlier ordinary source, crosses whole tape events, and uses an 8-byte minimum. Both searches operate on the encoded byte stream. The mixed plan assigns unit cost per event. Its optimum is relative to its admitted operations and breakpoints.
