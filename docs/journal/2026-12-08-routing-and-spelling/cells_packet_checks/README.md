# Bounded packets and maximal equal-word groups

This archive contains the restored eight-band reference and the maximal-group comparison. It requires Python 3.10 or later and NumPy. The included independent W16 oracle is from the mibz2 journal at `b10b2a8b5`. The bounded packet code was reconstructed after the workspace reset and reproduces all seven earlier capacity/minimum settings.

All experiments model primitive cyclic blocks with an isolated primary row. They compare the physical induction trace and word descriptors. Words up to sixteen bytes are inline unless marked. Every longer or marked rule gets a fresh identity. No machine-time results are included.

## Reproduction

```sh
python cells_inline_packet_check.py --check JSON JSONL RUST
python endpoint_packet_check.py --check JSON JSONL RUST
python unbounded_packet_check.py --check JSON JSONL RUST
python inline_run_opportunity.py JSON JSONL RUST
```

The `--check` cases can run without proxy paths. The path arguments are raw files, sampled at the first 200,000 bytes and encoded with the journal's RLE1 convention. The corpus assembly is in `docs/journal/2026-12-08-routing-and-spelling/emission_envelope/tape_overlay_census.py`. Expected encoded lengths are 200,123 for JSON, 200,171 for JSONL and 177,636 for Rust.

## Policies

- Bounded packets keep each packet's total width and take a packet only when the source winner is strictly wider and the combined word fits inline. Capacity eight and minimum batch size two reproduce the original proposed policy.
- Maximal whole groups coalesce adjacent groups with equal unmarked inline words. They execute a whole group under the same strict width test.
- Maximal partial groups also find the largest suffix whose total width is strictly less than the winner's width. A suffix of at least two physical bands becomes one batch.

## Last-member handles

The linked implementation maintains a correct member-to-header pointer on the last member of each group. Source-front and image-front lookups always refer to those last members. When a removal or split exposes a new last member, its pointer is set before it can be queried. Merging groups concatenates their member lists and updates the combined last member. There is no per-member relabelling.

The exhaustive verifier deliberately erases all interior member-to-header pointers after every round. This catches reliance on a stale or accidentally still-valid interior pointer. Retired headers can be recycled in an implementation using integer handles. That reclamation is a representation consequence of the invariant, rather than a timed feature of this Python checker.

## Results

| Policy, iterations eliminated | JSON | JSONL | Rust |
|---|---:|---:|---:|
| Capacity 4, minimum 2 | 8,498 | 2,167 | 10,990 |
| Capacity 8, minimum 2 | 8,865 | 2,212 | 9,531 |
| Capacity 16, minimum 2 | 8,143 | 1,929 | 7,069 |
| Maximal whole groups | 2,469 | 446 | 1,712 |
| Maximal fitting suffixes | 12,115 | 3,196 | 18,396 |

Scalar cuts total 49,483, 18,990 and 102,264 respectively. Fitting suffixes require 11,625, 3,596 and 26,499 additional width reads beyond the already loaded front width in this implementation. They perform 15,117, 4,521 and 42,824 constant-time group merges. These costs must be included in a timing comparison.

The bounded reference passes 6,051 exhaustive and 400 seeded repetitive comparisons. Each maximal implementation passes 10,382 exhaustive comparisons and all three complete proxy traces. The opportunity census independently verifies that the maximal partial policy covers every eligible inline equal-loser streak in the scalar trace.

The archive includes the earlier direct-member implementation to make the removed relabelling costs independently visible. Use `endpoint_packet_check.py` for the last-member representation.
