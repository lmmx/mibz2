# Unbounded linear primary-only excess over the two-cheapest budget

Verification scripts and receipts for the ternary one-step run-record lower bound proving that primary-only additive excess over the two-cheapest run budget grows linearly without bound ($\ge 2^{d-1} - d$ at $K = (2^{d-1}, 2^d, 2^{d-1})$, matching Seat A's $k_3 - k_1$ ceiling up to an additive $\log_2(2m)$ term).

## Files

- `verify.py` — self-contained checker using the journal oracle (`ternary-bucket-reachability/check.py`), Seat B's bitmask decision-tree solver (`exchange-seat-b/bucket-access/check.py`), Seat B's pair distance checker (`witness.py`), Seat B's binary de Bruijn cycle generator (`exchange-seat-b/debruijn-bridges/check.py`), and an independent set-based exact minimax verifier.
- `results.txt` — exact stdout of `python3 -B research/composition-probes/exchange-seat-c/unbounded-excess/verify.py`.

## Reproduce

From the repository root:

```sh
python3 -B research/composition-probes/exchange-seat-c/unbounded-excess/verify.py | diff - research/composition-probes/exchange-seat-c/unbounded-excess/results.txt
```
