# The cost map against the shipped 0.5.35 decoder (23 December 2026)

Model maintenance, claim `cost-map-reconciliation`: existing evidence only, no i9 run, no `src/`
change. Records: `research/cost-map/` (`plan.py`, `results/release-prices.json` built by
`calibrate_release.py`, `price-provenance.json`, `README.md`). Registered predictions and verdicts
are unchanged.

## What we believed, and what changed it

The planner was treated as one current price list. It is the 0.5.33 decoder measured by
`stage-counters-i9` (pin 3271d52f): every stage price still comes from that build, and between it
and the v0.5.35 tag the spelling, elimination, construction, wiring, chase, settle and magic-scan
kernels changed. There is no 0.5.35 per-stage i9 timing (the recalibration was a thread sweep,
the factorial runs record walls). `plan.py` now carries two release profiles over the same stage
model and counts: `0.5.33` reproduces every earlier record number for number, `0.5.35` applies
only what held evidence establishes.

## Findings

1. **The direct-route anchor timed the output being freed.** `stage_counters.rs` keeps the output
   past the timer only on the first repetition; later ones drop the 838.8 MB `Vec` inside it. In
   `10t_direct` that is 44.1 ms of a 193.9 ms wall (first repetition 155.5), and 29.1 ms of
   1,120 ms in `1t`. The model then spread this serial time over every stage through its
   efficiency factor (1.30), so **every `decode_parallel` saving was overstated by about a
   quarter in milliseconds**. As a fraction of the wall, which the 3% and 5% bars use, it was
   not: the baseline was inflated by the same factor (Huffman 20% cheaper reads -1.9% before and
   -2.0% after). Call-only the wall is 149.8 ms and the factor 1.04. The 0.5.33 release receipts
   put the same call at 144.9 to 145.2 ms.
2. **First touch was priced as per-row work.** On a fresh output the page faults land in
   `spelling`. `long-visit-pmu-i9` puts them at 3,049 kernel and 892 user cycles a 4 KiB page,
   flat across visit lengths: about 165 ms of CPU on x4, 37% of the stage. A rows (`m`) cut had
   been credited with saving it. That part now follows output bytes. It does not account for
   everything: rows still carry about 216 ms of the stage, against 99 ms for the same work at one
   thread rescaled to the 10-core clock. The other 117 ms is unexplained (contended faults or SMT
   sharing are candidates, neither measured), so a rows cut here is still credited with part of
   it. A VM replay merged the same day (`epoch-edge-scratch-ownership`, #3912) finds fresh pages
   slow only emission (1.58 times), which supports placing the cost in this stage, not its size
   on the i9.
3. **The long-word visit (#3877).** 8.685 ns at one thread (8.52 to 8.83 across three corpora and
   two methods), against the 14.1 and 15.2 ns coefficients and the 15.7 ns the count weights
   assumed. The effect depends on the route: on `decode_parallel` the long-visit share of
   `spelling` is 0.145, not 0.40; in fused `spell_settle` 0.27, not 0.31; at one thread 0.39,
   about as before. The 10-thread price is the same cycles at 4.88 GHz (9.43 ns), not a
   measurement. The old coefficients stay as history, their gap unattributed. The probe counted
   1,708,051 visits on x1 where the planner's count is 1,707,792 (+0.015%).
4. **Wiring (#3878).** The count is right: 3,553.04 `elim_seal` pushes a block, matching the
   production seal on all 233 blocks. The price is less settled than the direction assumed.
   **0.294 ns/row is not a measurement**: it is the pre-branchless 0.453 times the 0.65 paper
   estimate registered for `wire-branchless`. The i9 arm carrying that kernel alone read 0.978
   [0.949, 1.008] on the whole wall, which does not resolve the ratio. The profile uses 0.294
   with the interval left open up to 0.453, and 3.76 ns a band (VM marginal; 8.1 on distinct
   chunks) in place of what a fixed 0.36/0.64 split implied (8.0 ns at one thread, 9.3 fused, 15.8 on
   `decode_parallel`).
5. **Routes.** `parallel_in_memory` was modelled by splicing stages of two other routes with an
   assumed 1.04 tail; `par-fused-i9` had measured the route itself (tail 0.998), on a build before
   0.5.34 and so before V6b elimination (`par_fused.rs` itself matches 0.5.34). The streaming
   reader runs 6 lazy workers at 10 unpinned threads since #3873, not 8. Fresh
   `decode_parallel`, the recycled-buffer engine, the lent readers and `decode_parallel_into`
   are different boundaries; only the first pays first touch every call. The kept-output
   savings (14.5 ms in #3892, 21.3 ms in #3903) are properties of a prototype API and enter no
   profile.
6. **Named implementation ratios** (`V6b`, `P6`, `fused_v6`, the elimination set) are all
   relative to kernels no longer shipped. The `0.5.35` profile refuses them.
7. Unchanged: `Cost.lean` defines counts only (no price, no release), builds, has no `sorry`,
   and `lean_verify.py` matches on 22 of 22 small blocks. `huff.rs`, `bits.rs` and x86 `mtf.rs`
   did not change since the price pin, so those two stage prices are current.

## Forecast errors

No price was fitted to any of these walls. Wikidata, x4 unless noted.

| measured on 0.5.35 | ms | `0.5.33` profile | `0.5.35` profile |
|---|--:|--:|--:|
| `decode_parallel`, fresh output, 10T | 137.84 | 193.56 (+40.4%) | 146.81 (+6.5%) |
| recycled-buffer engine, 10T | 99.10 | 110.04 (+11.0%) | 107.15 (+8.1%) |
| `parallel_in_memory` lent, hashed, 10T | 108.43 | 110.04 (+1.5%) | 107.15 (-1.2%) |
| streaming reader lent, hashed, 10T | 147.36 | 149.07 (+1.2%) | 149.07 (+1.2%) |
| `BzReader::new`, x1, 1T | 226.65 | 237.82 (+4.9%) | 226.92 (+0.1%) |
| engine at 1T, x1 | 199.17 | 237.82 (+19.4%) | 226.92 (+13.9%) |

- Of the `decode_parallel` improvement the boundary alone takes +40.4% to +8.7% (measured); the
  wiring estimate takes it to +6.5% (provisional).
- The lent and `BzReader::new` rows include hashing and process time the model does not price:
  their small errors are partly cancellation, not accuracy.
- The engine rows are the clean ones, and they are high by 8 to 14%, the direction expected from
  kernels the stage table does not price: on x4 the worker stack measured -8.6% on this route and
  the factorial's picks a further -3.7%.
- **Guardrails are unchanged** (none of their blocks takes Open): text -6.3% (1T) and -10.4%
  (10T), runs -0.4% and +4.0%, pattern +4.6% and -11.6%, records +4.0% and +12.2%, random -1.3%
  and +10.2%, all against pre-0.5.35 measurements. The non-Open model has no 0.5.35 validation
  and does not price `atlas-magic-avx2`.

## Two payoffs that change, and one that barely does

| candidate (hypothetical) | `0.5.33` profile | `0.5.35` profile | why |
|---|---|---|---|
| halve long visits, `decode_parallel` | -11.63 ms (-6.0%) | -3.35 ms (-2.3%) | 8.7 ns, and first touch is not visit work; it no longer clears a 5% bar |
| Huffman 20% cheaper, streaming reader | -28.96 ms (-19.4%) | -6.32 ms (-4.2%) | with 6 workers the worker station binds 6 ms below the scanner |
| merge continuation bands (-25.9%), recycled engine | -1.55 ms | -1.10 ms (3.5 ns: -1.08; 8.1 ns: -1.41) | smaller wiring price and band marginal; small under both |

The second is the least firm, and the tool prints a caveat on it: the workers' per-thread prices
predate the shipped kernels and were measured with 8 workers. With worker CPU 5%, 8% or 12.4%
cheaper the same candidate reads -9.0%, -11.8% or -16.0% instead of -4.2%. It says that the
scanner is no longer comfortably the only station, not that the headroom is 6 ms.

## Calibration debts, and the smallest experiment for each

1. **No 0.5.35 stage prices.** One `stage-counters-i9` run at the v0.5.35 tag (`1t`, `10t_stream`,
   `10t_direct`, `10t_par_fused`), with the output moved out of the timed block on every
   repetition. It retires most stale flags, the wiring estimate and debts 2 and 4. The
   `front-half-0535-stages` investigation is measuring the front half now.
2. **Wiring price and band marginal.** If debt 1 waits: the `bandtime` pair (original against
   merged continuations) on the i9, one pinned core and ten.
3. **Contended long visit and first touch, and the 117 ms of `decode_parallel` spelling they do
   not explain.** The `long-visit-pmu` probe on ten threads; #3906 already pursues the
   first-touch half. Debt 1's `10t_direct` run would size the remainder.
4. **Worker prices at 6 streaming workers**: `10t_stream` of debt 1 at the shipped cell.
5. **Non-Open model on 0.5.35**: one breadth run of the six corpora on the release tag, then
   `validate-corpora` against it.
6. **jcc32 has no 0.5.35 profile**: it needs its own long-visit and `par_fused` overlay.
7. `results/retrospective-validation.json` as committed differs from what the current code writes
   (idea4 1.1995 against 1.1975, residual elimination 2.41 against 2.39), independently of this
   change. It is a record and was left alone; `validate` overwrites it.
