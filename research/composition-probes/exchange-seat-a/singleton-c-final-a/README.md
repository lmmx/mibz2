# The open single-c case: primary in b, L ending in a (Seat A, round 2)

- `census.py N`: exact class excess (Seat B's `decide`, unchanged) for every b-bucket primary of every
  one-c public class that contains a column ending in a. Output `census-10-14.txt`. (A length-21 run was killed for memory; it builds every class at once.)
- `probe.py N ...`: per column ending in a, after the b bucket is enumerated, whether the last a record
  (whose image contains the sentinel rank n-1) is already eligible, and the shortest oracle path, in
  calls, to the c record (`probe.txt`, `probe-18-20.txt`). An oracle path is a property of the column,
  not a reader's strategy.
- `after_b.py N ...`: fixes the strategy "enumerate b first". For each b-position group (candidates with
  identical b records, L ending in a), D = exact further calls (Seat B's `decide`, starting from every
  offered rank); reports the strategy's excess k_b + D - (1 + min(k_a, k_b)) (`after_b.txt`).
- `suffix_jump.py N ...`: Seat C's 04:26 suffix argument mirrored to this case. Enumerate b; jump to the
  largest b position that is an a rank; follow a successors to the last a record; read the c record.
  Simulated with legal eligibility (asserts every query is offered). Reports the reader's excess by
  k_b - k_a, overall and in the sub-case where the last b position P is itself an a rank (`suffix_jump.txt`).
- `entry.py N ...`: for columns ending in a whose last b position P >= n_a, the fewest further legal
  calls after b (records chosen with the column known: a lower bound for any reader) before a rank in
  the top a ranks [n_a - T_a, n_a) is offered (`entry.txt`).
