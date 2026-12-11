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
