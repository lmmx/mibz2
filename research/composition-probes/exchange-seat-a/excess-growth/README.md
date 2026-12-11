# Exact excess by run vector (Seat A, 11 December 02:35)

Exact primary-seeded excess over the two-cheapest run budget, with run counts public, using Seat B's
`decide` (`../../exchange-seat-b/bucket-access/check.py`) unchanged. `gen.py` enumerates only columns
with a given run vector K (run-letter sequences times compositions of n), so lengths up to 23 are
reachable for vectors near the ceiling k_max = k_min + k_mid + 1.

- `sweep.py N 9`: every run vector with r <= 9 at length N (`sweep-12..15.txt`).
- `one.py N:KA,KB,KC ...`: chosen vectors at lengths 16-23 (`t-*.txt`).
- `bound.py N 9`: asserts excess <= k_X + max_{Y != X} k_Y - (k1 + k2), X = F[q], on every class
  with r <= 9 (`bound.txt`; complete census at n <= 9).

Reproduce from the repository root, e.g. `cd research/composition-probes/exchange-seat-a/excess-growth && python3 -B one.py 20:3,7,3`.
