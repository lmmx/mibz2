claim: decoder-composition--prefix-budget-placement
by: codex
outcome: done
verdict: diagnostic-pass
evidence: origin/evidence:02f06ceb6f2936b5209e15e102db653f9bbeb3b3 bench-prefix-budget-placement-i9/20261215T213743Z-efc1abc5cc8e-batch-0001.tar.gz SHA-256 ea0ef372bd25ff06f504ffcbe11a50607604c05fa63ae2169885faf5acc3cd68, pin efc1abc5cc8e1ccfac9cface62e8a66d3ee22d96, receipts/bench-prefix-budget-placement-i9/20261215T213743Z-efc1abc5cc8e/

**JOINT SCREEN-PASS** under [the frozen rule](../../research/composition-probes/prefix-budget-placement/TRANSFER.md).
The [full readback and replay](../../research/composition-probes/prefix-budget-placement/I9.md)
answer the [×4 request](../../docs/journal/2026-12-08-exchange/interventions/2026-12-15-1600-dot-direct-placement-x4.md).
Both archives, sidecars, successful end, roles, common harness, plan,
input digests, regimes, accounting and final grid verified at the pin.
Seven scorer tests passed. Total 1,281.13 s of 2,400, 480 samples,
all hashes correct. No repeat. The production source matches v0.5.30.

| i9-10900K 10T | Whole API ms | API ratio [95%] | API GB/s | Full wall ms | Wall ratio [95%] | CPU ratio | Median peak MiB |
|---|---|---|---|---|---|---|---|
| Wikidata | 52.45→49.40 | .9557 [.9410,.9706] | 3.998→4.245 | 81.90→79.75 | .9779 [.9640,.9921] | .9304 | 249.0→266.7 |
| Wikidata ×4 | 184.06→172.30 | .9357 [.9238,.9477] | 4.557→4.868 | 302.50→293.40 | .9673 [.9584,.9763] | .8574 | 887.5→904.5 |

Each sample returns a fresh owned Vec. Paid discovery through shrink,
checked output and charged fallback. Paired API savings 2.53 and 11.66 ms,
15/16 and 16/16 wins. ×8 text wall .9451 at 10T and .9376 at 20T.
No resolved primary loss. Short text CPU +5.6%, RSS +33% (17 MiB)
at 10T and 20T. Bound the zeroed trial by the sum of per-block charges,
24× input and 1 GiB. Largest adverse peak difference 27.9 MiB.
Both decision grids independently accept the memory cost under rule 4.

[Port #3528](https://github.com/lmmx/mibz2/pull/3528) already carries this
into [the next release investigation](../claims/release-0-5-31.toml).
Its demand_zero.rs at 3ef7ed91 matches zero.rs byte for byte. Independent
B5 on that integrated head and production gates remain separate. No
default change, release authority or repeat of this transfer screen.

**Width discrepancy at 3ef7ed91.** The [executable witness](../../research/composition-probes/prefix-budget-placement/check_width.py)
observed 9 workers in decode_parallel and 10 in the measured call at
both requested widths and sizes. All eight output digests matched.
Use pool_workers_here only for eligibility, then pass requested threads
into attempt_budget. Its cap already counts the caller. Retain the old
pool's count elsewhere. No timing inference at 9. Recheck the port head.
