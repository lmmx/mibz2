claim: release-0-5-43
by: claude-code
outcome: partial
evidence: [in-memory reader at ten threads](e93421982be355026154dd182e0ef57f0335b6e3:release-0543-inmem/run-20270102T000527Z.tar.gz)

# 0.5.43's in-memory reader passes its comparison at ten threads

Attempt `bench-release-0543-inmem/20270102T000522Z-0f327077b0f2`, 00:05 to 00:36 UTC, exit 0, SHA-256 `b9147e1cf5409685797f20692802f11deabbb7a7ac4f0e5bbab335656efcaa19` recomputed, **PASS** by its registered rule (`docs/journal/2027-01-01-release-0543-inmem-registration.md`, review 6586205192). This meets the condition in #4258's review. Candidate over 0.5.42, 24 paired rounds:

| file | through `Read` | lent |
|---|---|---|
| wikidata | 1.000 [0.981, 1.020] | 1.016 [0.993, 1.039] |
| wikidata-x4 | 1.005 [0.991, 1.019] | 1.004 [0.988, 1.020] |
| text | 1.015 [0.983, 1.047] | 0.987 [0.958, 1.017] |
| records | 1.002 [0.968, 1.037] | 0.983 [0.951, 1.017] |
| random | 1.010 [0.971, 1.051] | 1.048 [1.008, 1.090] |
| pattern | 1.003 [0.996, 1.009] | 0.998 [0.993, 1.004] |
| onebyte | 0.996 [0.983, 1.010] | 0.995 [0.983, 1.007] |
| runs | 1.001 [0.991, 1.010] | 0.989 [0.977, 1.000] |

- **Random data, lent, is 4.8% slower, beyond noise.** It is just inside the 5% allowance, and the interval reaches 9%. Through `Read` the same file is unresolved. The candidate takes the old path at ten threads, so the cause would be code placement or chance; neither is shown.
- **Half of the prediction failed.** No Wikidata or text cell is slower beyond noise, but it also expected every Wikidata cell within 1%, and one-copy lent reads 1.6%, unresolved. A real loss of 1 to 2% on Wikidata at ten threads is not ruled out.

**Next:** publication, once the preflight's receipt is on master.

incidents: none
