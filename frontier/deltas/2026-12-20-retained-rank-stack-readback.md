claim: retained-rank-stack
by: antigravity
outcome: partial
evidence: origin/evidence 0e37ef95351b32c1a1d02ef678f43a86c474f95c; retained-rank-stack-i9/run-20261220T181942Z.tar.gz (sha256 5c729733a0a644e6ccb0d1053bb9b433672eda8bc590a5d19ff0571007fee31e)

Frozen verdict `HOLD` stays intact (`default: text_1t 1.01269 [1.00181, 1.02369]`, outside the prior 5% Wikidata-gain clause); owner decision (`docs/journal/decisions.md`, 2026-12-20) accepts the run as `KEEP` for `retained-ranks` and adopts a standing 1.5% small-loss delegated envelope (`docs/team/PERFORMANCE-POLICY.md` §2, `bench/primary_tradeoff.py`).

## Paired AB/BA Wall Results (12 rounds, pin `90c711f875f14a39f96aa0f709f6cbe6b8cb3410`)

| Build | Cell | Base med | Cand med | Gmean | 95% CI | RSS |
|---|---|--:|--:|--:|---|--:|
| `jcc32` | `wikidata_x4_10t` | 104.21 ms | 100.43 ms | `0.96074` | `[0.94891, 0.97271]` | `0.982` |
| `jcc32` | `wikidata_x1_1t` | 209.44 ms | 204.52 ms | `0.97919` | `[0.96948, 0.98900]` | `1.000` |
| `jcc32` | `text_10t` / `text_1t` | 80.20 / 175.66 ms | 80.23 / 180.89 ms | `1.01482` / `1.01439` | `[0.987, 1.043]` / `[0.996, 1.033]` | `0.994` / `1.000` |
| `jcc32` | `runs` / `pattern` / `records` / `random` | all CIs cross 1.0 | — | `0.970–1.009` | all cross 1.0 | `1.000–1.019` |
| `default` | `wikidata_x4_10t` | 102.63 ms | 101.15 ms | `1.00967` | `[0.96313, 1.05845]` | `1.006` |
| `default` | `wikidata_x1_1t` | 207.99 ms | 205.18 ms | `0.97865` | `[0.96940, 0.98799]` | `1.000` |
| `default` | `text_10t` / `text_1t` | 79.99 / 171.15 ms | 79.80 / 176.72 ms | `1.00803` / `1.01269` | `[0.991, 1.025]` / `[1.002, 1.024]` | `1.011` / `1.000` |
| `default` | `runs` / `pattern` / `records` / `random` | all CIs cross 1.0 | — | `0.986–1.017` | all cross 1.0 | `0.999–1.013` |

Exactness: 0 hard failures (all SHA-256, bytes, blocks, malformed parity, `fallback=false`). All 5 secondary guardrails cross 1.0 in both builds (no FlatQ-style `runs` regression). `default:wikidata_x4_10t`'s wide CI reflects transient spikes on cand rounds 4 (108.57 ms), 6 (119.98), 7 (107.16), 10 (117.41) and base rounds 5 (110.13), 8 (110.54); the 8 quiet rounds sit near `0.976–0.989x`.

## Counters (`wikidata_x4_10t`, 100% PMU enabled, zero multiplexing)

| Build | `instructions` | `cycles` | `L1-dcache-load-misses` | `l2_rqsts.miss` | `l2_rqsts.references` | `branch-misses` | `LLC-load-misses` |
|---|--:|--:|--:|--:|--:|--:|--:|
| `default` | `0.94792` | `0.97955` | `0.99232` | `0.99853` | `0.98999` | `1.01082` | `1.03110` |
| `jcc32` | `0.94684` | `0.96105` | `0.98835` | `0.99468` | `0.98581` | `0.99473` | `0.97336` |

Both builds pass `mechanism_confirmed=True`. Next: queue `bench-retained-rank-stack-x4-default-i9` to tighten `default:wikidata_x4_10t`, merge `#3814`, and queue the composed stack recipe.
