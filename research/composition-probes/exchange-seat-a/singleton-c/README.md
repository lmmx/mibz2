# One-c columns: exact excess and residual ambiguity (Seat A, 11 December, round 1)

With exactly one c (the largest letter), every binary word s gives a single-cycle column, BWT(s + c),
and every one-c single-cycle column arises that way. So the class is enumerated directly from 2^(N-1)
binary words, with no single-cycle filtering.

- `census.py N ...`: every one-c column of length N, every primary, every public class (histogram,
  run counts, primary); exact minimax with Seat B's `decide` (`../../exchange-seat-b/bucket-access/check.py`,
  unchanged). Outputs `census-6-18.txt`, `census-19.txt`, `census-20.txt`.
- `residual.py N ...`: after every position of one letter X in {a, b} is known, how many one-c columns
  with the same X positions and public run counts remain (`residual.txt`).

Reproduce from this directory: `python3 -B census.py 6 7 8 9 10 11 12 13 14 15 16`.
