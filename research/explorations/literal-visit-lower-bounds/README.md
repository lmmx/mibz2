# literal-visit-lower-bounds

**Claim:** `explore--literal-visit-lower-bounds` (mechanism: `literal-visit-necessity-and-ooo-cost`)  
**Session:** `966c372a15b1`  
**Branch:** `research/literal-visit-lower-bounds` (cut from `origin/master` `8e2cd55097`)  
**Pinned sources drawn on:**
- `b95d013c8803a65014a7b84bb305a2fd3fc3c377:research/uc-intermediate` (exact captures, reconciled census, frozen `MODEL.md` bar **9.80 ms x1 net**, `open-route.md`, STOP atlas)
- `e1a43808c12b5fd9e3b2947037d727cb35fcbc10:research/explorations/compressed-front-end` (Coffee Lake / i9-10900K OoO cycle simulator `cfe-sim` + uops.info Coffee Lake table)

## Scope and exclusions

**Distinct from active W1 angles (`waves/W1/workflow.js`)** — we exclude their mechanisms:
- `interval-maps` (alternate retained sets R' / move structures)
- `return-word-quotients` (code-sequence quotients / band transition graph)
- `text-order-reconstruction` (LZ77 copy parse / resume-offset recurrence)
- `compressed-permutations-residency` (shrinking links/queues/tape below ~1.1 MiB)
- `alternate-factorizations` (per-byte stable merge / mixed psi-LF / Lyndon)
- `front-fused-construction` (emitting different intermediate from MTF front)
- `literal-regime` (literal-pair contraction, coalescing literal bands, absorbing literals into neighboring words)
- `short-context-blocks` (alternating context intervals in distinct regime)

**Distinct from STOP atlas (`model/inputs/pic-DECISION.md` §5, `pic-map_stops-*.md`, `frontier/dead-ends.tsv`)**:
- No re-running: twin copies (#4010), literal-pair contraction (#3878), fenced-prefix-links, direct-literal branching (`dead-ends.tsv:35`), chain fold, P8/P10, FCLW2, backward LF wire, OutQ32, or copy schemes under new names.

**Distinct from sibling peer investigations on this VM**:
- `explore--literal-visit-cost` (broad empirical anatomy)
- `decoder-composition--literal-visit-cost-dissection` (broad cost dissection)

**Our sharp bounded question:**
1. **Exact mathematical identities & lower bounds on literal visits in `Psi_R`** (verified exhaustively on small cyclic BWT strings AND on all pinned Wikidata x1 / distinct blocks).
2. **Visit count (81.6%) vs elapsed time (Coffee Lake OoO cycles via `cfe-sim` + Valgrind + archived i9 stage prices)** across every Open stage, separating **necessary** vs **representation-induced** vs **scheduling/layout** work (specifically including `run_out_u16_const_bits` sentinel-tail spinning and `spell_inline_long_body` 16B overshoot + `slots[0..256]` L1d pressure).
3. **Quantified ceiling before implementation** for any genuinely new work-deleting mechanism outside W1/STOP (if none clears the frozen **9.80 ms x1 net** bar including all construction, traversal and output costs on both train and held-out splits, record an honest scoped STOP with exact evidence).

## Frozen Wave 1 results: exhaustive small-input verification

Script: `scripts/exhaustive_lower_bounds.py` (deterministic, zero external dependencies).

### Exact identities verified (5,225 / 5,225 cases, 0 violations)
- **Binary alphabet {0,1}, n=2..12, LIMIT in {1,2,3}:** 2,235 (string, limit) pairs, 0 violations.
- **Ternary alphabet {0,1,2}, n=2..8, LIMIT in {1,2}:** 2,630 (string, limit) pairs, 0 violations.
- **Random / motif strings (n=150..600, LIMIT in {2,4,16}):** 360 pairs, 0 violations.

Identities:
- **I1 (Exit conservation):** `|R_lit| = |R| - |{y in S : psi(y) in R}|`, where `S = [0,n) \ R` is the thick-strip union.
  - Consequence on Wikidata x1: `|R|/n = 0.1267`, yet `P(psi(x) in R | x in R) = 0.8158` (**6.44x clustering enrichment** over a random bijection!), while `P(psi(y) in R | y in S) = 0.0267`.
  - Consequence on distinct: `|R|/n = 0.2243`, yet `P(psi(x) in R | x in R) = 0.7688` (**3.43x enrichment**).
- **I2a (Unconditional thin-run monotonicity):** If `r_{i-1}, r_i in R_lit` are adjacent BWT rows (`r_i = r_{i-1} + 1`) in the same F-bucket `b`, then `qrank(psi(r_i)) == qrank(psi(r_{i-1})) + 1` unconditionally (0 exceptions in 5,225 cases).
- **I2b (Exact gap-break criterion):** If `r_i > r_{i-1} + 1` (thick strip gap between `r_{i-1}` and `r_i`), then `qrank(psi(r_i)) > qrank(psi(r_{i-1})) + 1` **iff** there exists `z in (r_{i-1}, r_i)` with `F[z] = b` and `psi(z) in R` (a strip exit directly into `OutQ16[b]`). Verified across 1,244 gap breaks, 0 exceptions.
- **I3 (Queue-rank vs row-rank invariance):** 71,654 row jumps occurred strictly inside maximal literal bands without breaking `OutQ16` contiguity.

### Initial baseline census (from `b95d013c8803:research/uc-intermediate/census/out/base-*.tsv`)
- **x1 (233 Open blocks):** `n = 209,697,662`, `m = 26,567,581` (`m/n = 0.1267`), `lit_visits = 21,672,913` (**81.58%** of `m`, **10.34%** of `n`), `lit_bands_max = 244,997` (**40.95%** of maximal bands, **88.46 rows/band**), `lit_streak_mean = 9.07` (implied `P(lit|lit) = 0.890 > 0.816`), `short_visits = 3,186,535` (mean 5.51 B), `long_visits = 1,708,133` (mean 99.79 B, 81.29% of `n`).
- **distinct (119 full blocks):** `n = 107,094,661`, `m = 24,017,439` (`m/n = 0.2243`), `lit_visits = 18,465,087` (**76.88%** of `m`, **17.24%** of `n`), `lit_bands_max = 195,612` (**35.62%** of maximal bands, **94.40 rows/band**), `lit_streak_mean = 6.20`, `short_visits = 4,298,233` (mean 5.19 B), `long_visits = 1,254,119` (mean 52.90 B, 61.94% of `n`).

### Chase scheduling waste (Monte Carlo, N=96, L=12, Q=32, m=100k, 5,000 trials)
- `mean wasted/turns = 0.2217` (max `0.5827`): `0.0117` partial quantum + **`0.2101` idle tail lanes** spinning on self-loop sentinels `links[a] = (stop<<bits)|a`.
- Matches `docs/site/stages/chase.md:56` film block 1 (`118,656` turns for `89,874` hops = `0.2426` wasted).
- **Important distinction (to measure in `cfe-sim`):** spinning on a self-loop sentinel hits L1d, NOT L2/L3; its true cost is **MLP collapse in the tail** (fewer than 12 live lanes issuing L2/L3 dependent loads) plus wasted issue slots.

## Wave 2 results (complete — Scoped STOP)

Full report: [REPORT.md](REPORT.md). Raw outputs: `results-x1.txt`, `results-distinct.txt`, `classify-x1.txt`, `classify-distinct.txt`, `uniqueness-x1.txt`, `uniqueness-distinct.txt`, `limit-sweep-x1.txt`, `limit-sweep-distinct.txt`, `ooo-sim-b73.txt`.

- **Exact cause:** `uuid` (`36.6%` of lit, `100.0000%` unique on x1) + `sha1_hash` (`20.6%` of lit, `H(c_t|c_{t-1}) = 3.9958 b/B` white noise) = **57.3% of literal visits (46.7% of all `m` visits on x1)**; with `qid_or_num`, **76.6% of lit (62.5% of `m`)**. On non-Wikidata `text-x8`, 33..64B streaks are only `0.50%` of literal visits (vs `52.21%` x1, `48.30%` distinct).
- **Exact lower bounds:** I1–I3 verified with 0 violations on 5,225 exhaustive/random small inputs + 354 real Open blocks (233 x1, 119 distinct, 2 `text-x8`).
- **Visit count vs elapsed time:** Literal visits are **81.6% of `m`**, **10.3% of bytes**, and **~19–22% (~58–67 ms x1)** of the 0.5.38 `~303 ms x1` direct call.
- **Refuted candidates (`cfe-sim` OoO model at `e1a43808`, Wikidata block 73):** `chase_N192` (`+3.1%`), `chase_N384` (`+7.5%`), `chase_skip_idle` (`+51.7%`), `spell_no_lit_slot` (`+9.1%`, mispredicts `7,369 -> 13,747` despite `-18.2%` insts and `-22.3%` slots; `-21.3%` under `oracle=1`), `chase_BAL96` oracle (`-16.5%`, corpus-mean ceiling `~6.3 ms x1 < 9.80` bar), `LIMIT` sweep (`16` is flat optimum), `SHA-1 k=9..16` oracle (`~-0.2 ms x1` net).
- **Verdict:** **Scoped STOP** — no genuinely new non-W1, non-STOP mechanism clears the frozen **9.80 ms x1 net** bar.

## File index
- `REPORT.md` — full Wave 2 report, tables, lower bounds, OoO simulation, refutations
- `scripts/exhaustive_lower_bounds.py` — exhaustive I1–I3 verifier (5,225 cases) + chase-tail MC
- `probe/` — isolated Rust probe binaries (`lit-visit-probe`, `streaks`, `classify`, `uniqueness`, `limit_sweep`)
- `ooo-bench/` — Valgrind/`cfe-sim` traceable chase and spelling harness (exact byte/CRC32 verified)
- `cfe-sim/` — archived Coffee Lake OoO core simulator extracted from `e1a43808`

