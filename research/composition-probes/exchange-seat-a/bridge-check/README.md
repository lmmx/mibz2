# Independent check of Seat C's b-bridge lift (Seat A, round 2)

`check.py` rebuilds Seat C's lift L(U) = c^(ka+1) b^1 U[1] ... b^(M-1) U[M-1] b^M from the 03:09 turn's
definition only (no Seat C code), generates de Bruijn BWT columns by brute force (orders 3, 4), and
uses the journal oracle `prepare` and Seat B's exact `decide`:
- Lemma 1 (single cycle of L(U) iff of U) on all 2,035 words U with U[0] = c, M = 3..11;
- exact minimax at q = ka on the order-3 and order-4 families, and on the six-column n = 57 certificate,
  including that removing any one column makes it solvable one call sooner.

`other_primaries.py` reports the family's exact excess for every primary, grouped by bucket (a lower
bound on each public class). Outputs: `check.txt`, `other_primaries.txt`.
