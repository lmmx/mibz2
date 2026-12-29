# What Would Actually Change in Practice—and Does the Evidence Warrant Changing It?

*A plain-English summary for Louis of our retrospective audit of [`docs/journal/2026-12-29-performance-theory-gaps`](../2026-12-29-performance-theory-gaps/README.md).*

---

## The Short Answer

**Do not change `mibz2`'s acceptance criteria, hardware queue ordering, or automated stopping rules based on the performance-theory note.**

When we audited `forecast_shrink.py` against the original registration files and replayed all three proposals on December's real i9 runs, the evidence came back clear and lopsided:

1. **The `0.40 / 0.92` shrinkage rule was largely a unit bug plus one outlier.** Applying it as a rule actually makes our forecast error *worse* on every chronological and mechanism-family holdout, and using it as a 3% gate would have killed **every single adopted default win** in our stopping trajectories—including `frame-demand` (`-7.3%`, ordered for `0.5.40`), the `0.5.35` `S*` stack, and `0.5.39` `H81`.
2. **Reordering the i9 queue by Expected Value of Information (EVI) does not help in practice—and can hurt.** Over half of i9 time (`51.8%`) is non-rankable release preflights, recalibrations, and History runs; research runs rarely wait in a deep simultaneous pool of independent candidates; and the big wins that *fail* to ship almost always fail on **breadth guardrails** (`text`, `records`, `onebyte`, `1T`), not because their Wikidata speedup didn't materialize.
3. **Automated stopping rules either kill real shipped wins or save almost zero i9 minutes.** `mibz2` already kills **67.7%** of dead ends locally (before touching the i9). Every automated stop rule strong enough to save `>=20%` of i9 minutes kills real shipped wins (`frame-demand`, `stream-shared`, `S*`, `H81`).

Below is what would concretely change under each proposal, why it fails or helps on our data, and the three small, zero-risk hygiene habits that *are* worth keeping.

---

## 1. Forecast Shrinkage (`0.40` New / `0.92` Recombined)

### What would change in practice
Every new idea's pre-run forecast would be multiplied by `0.40` (cutting a `-3%` forecast to `-1.2%` and a `-1.1%` forecast to `-0.45%`), and recombined i9 parts by `0.92`, before deciding whether an idea clears a gate or belongs at the front of the queue.

### What we found when we checked the numbers
- **The `0.40` slope had a 9.6x unit typo.** On `#3814 settle-v6` (`H2`), `forecast_shrink.py` divided a 10-worker CPU delta (`-5.72 ms`) by wall time (`101.27 ms`) and entered `-5.65%` as the forecast. The actual pre-run wall forecast in `prediction.json` was `-0.59%`, and the i9 measured `-1.67%`—almost **3x better** than forecast, not `0.29x` worse. Fixing just that one typo moves the `new` slope from `0.40` to `0.54`; adding the three other `#3814` arms from the exact same table (`I1b`, `D1+D9`, `D5`) moves it to `0.57`; and removing a single recipe (`#3800 split-flatq`, which carried ~68% of the regression leverage) pushes the remaining `new` slope to **`1.10`**.
- **Raw `mibz2` forecasts beat `0.40 / 0.92` on error across every holdout.** Once we fixed a selection bias in our own first draft (where we had accidentally scraped "Missed predictions" outliers instead of primary pre-registered cells), raw forecasts beat `0.40 / 0.92` on MAE in **all five holdouts**:
  - Dec 22–29 chronological (all workloads): raw **`4.66 pp`** vs `0.40/0.92` **`5.79 pp`**.
  - Dec 22–29 chronological (homogeneous Wikidata x4 10T): raw **`2.65 pp`** (nearly zero bias: `+0.23 pp`) vs `0.40/0.92` **`3.65 pp`** (`-2.13 pp` pessimistic bias).
  - Leave-One-Mechanism-Family-Out (Wikidata x4 10T): raw **`2.25 pp`** vs `0.40/0.92` **`2.72 pp`**.
- **What `0.40` would have killed:** `frame-pool` (`#4139`) had a `-1.12%` paper forecast on page faults. Multiplying by `0.40` turns it into `-0.45%`—dead on arrival—yet on the i9 it delivered **`-7.5%`** and unlocked `#4153 frame-demand` (`-7.3%` overall, `-13.3%` on distinct blocks, ordered for `0.5.40`). It would also have killed `H81` (`0.5.39`, which had *already* been shrunk `0.60x` from Callgrind counts—so `0.40` double-shrank it to `0.24x`!) and every sub-3% component (`I1b`, `D1`, `H2`) that combined into `0.5.35`'s `S*` (`-4.58%`).
- **The one place calibration *does* help:** Raw forecasts are slightly too confident about clearing a **3% gate**. A heavy-tailed Bayesian discrepancy model (`Student-t` with `df = 3`, refitted causally on past runs rather than hardcoded) gives much better **advisory** probabilities of clearing a 3% bar (`Brier Skill Score +0.32 to +0.53` over class base rates) without crushing upside surprises—though even it cannot predict **sign flips** (`0%` gate) better than the historical base rate, because cache spills and layout cliffs are discrete structural failures, not continuous shrinkage.

### Verdict on #1
**Do not adopt `0.40 / 0.92` shrinkage or use any forecast-shrinkage gate.** Keep raw physical forecasts visible; if a calibrated probability is ever displayed, treat it strictly as a non-gating heavy-tailed advisory note, never a kill switch.

---

## 2. Queueing i9 Runs by Expected Value of Information (EVI / Knowledge Gradient)

### What would change in practice
Instead of running queued experiments roughly FIFO (behind releases and owner priorities), the workstation queue would re-sort waiting research recipes by `EVI / expect_minutes` using calibrated forecast models.

### What we found when we replayed December
1. **Primary-speedup EVI actually orders the queue *worse* than FIFO for shipping real wins.** When we replayed all 22 indivisible post-Dec-21 queued recipes with true `origin/evidence` runtimes and causal dependencies (e.g., you cannot run `frame-demand` before `frame-pool`, or `stream-pool-gate` before `stream-source-pool`), **every** forecast-driven policy scored **below FIFO** for accumulating adopted default gains (`AUCG 0.24–0.41` vs FIFO `0.4502`). Why? Because the recipes with the biggest forecasted primary speedups (`stream-source-pool` at `+20–24%`, `forward-fallback` at `+14–24%`, `decode-parallel-low-thread` at `+55%`) are the ones most likely to get blocked by **breadth guardrails** (`text`, `records`, `onebyte`, `1T`) or sit in owner review. Primary-speedup EVI puts guardrail-heavy 90-minute runs ahead of clean 12–30 minute wins like `frame-pool` and `front-ranks`.
2. **In real online execution, even an omniscient oracle ties FIFO.** Under realistic 24h and 48h queue-readiness windows (respecting causal repair chains), **every policy—including an oracle that knows the future i9 results—scores identically to FIFO** (`0.4502` on adopted-default gain; `0.2751` on accepted-or-adopted gain).
3. **Half the workstation isn't rankable research anyway.** Across Dec 12–29 (`212` receipts), the workstation was busy `20.2%` of calendar hours (`27.2%` during the Dec 19–25 peak, `13.4%` during Dec 26–29), and **`51.8%` (`2,780.7 min`)** of all active minutes were mandatory release preflights, §5c recalibrations, and History runs that research EVI cannot displace. Most long waits (like Dec 27's 4–5 hour waits) happened behind release work or cross-repo `upigz` runs, not behind a deep backlog of independent `mibz2` experiments competing for slots.
4. **Best-Arm Knowledge Gradient solves the wrong math problem.** Textbook MISO Knowledge Gradient assumes you pick *one* winner and can deploy it without measuring it on the real machine. In `mibz2`, improvements stack additively and every single one must pass an i9 measurement. If you ever do prioritize a backlog, the right quantity is gate-relative portfolio EVI—and even more importantly, it needs a **guardrail-survival term**, not just primary Wikidata ms.

### Verdict on #2
**Do not build an EVI queue scheduler for `bench/workstation-queue.txt`.** The bottleneck is not i9 queue order—it is (a) deciding which ideas are worth engineering *before* building them, and (b) catching breadth-guardrail regressions (`text`, `records`, `onebyte`, `1T`) cheaply on the VM before spending 90 minutes on the i9.

---

## 3. Automated No-Progress / Speed-of-Light Stopping Rules

### What would change in practice
An investigation would automatically halt after $w$ consecutive non-progress attempts (e.g., $w = 2$ or $3$), or when stage headroom drops below a threshold (say 10%), or after burning a fixed i9 minute budget without a win.

### What we found when we replayed 11 multi-attempt investigations (52 attempts, 909 i9 min)
- **Zero of 16 tested policies met the `>=20%` i9-minute savings bar with zero lost wins.**
- **Fixed patience (`w = 1..4`) kills `frame-demand` (`-7.3%`).** The fresh-output investigation took **7 failed probes** (`direct-prefault-r2`, `128k`, `contended-first-touch`, local VM `A1/B1/C1`, `ten-worker A2`) before switching mechanism to 2 KiB on-demand frames (`frame-pool -> frame-demand`). A patience rule of `w = 2`, `3`, or even `4` would have shut the whole line down right before the breakthrough.
- **Failed-i9 minute caps (`90m` or `120m`) kill `#3923 stream-shared` (`-21.7%`).** That PR needed 5 guardrail-repair iterations before passing the contract cleanly.
- **SOL stage-headroom cutoffs (`<10%`) kill `V6b` and `H81` (`0.5.39`),** and fail whenever a representation change (like `frame-pool`) bypasses what looked like a hard floor.
- **Why "safe" rules save almost nothing:** Mechanism-reset patience (`w = 1` within the *same* mechanism, resetting whenever you try a genuinely new mechanism) loses `0` wins—and saves only **`3.0%` of i9 minutes** (`27 min` out of `909`). VM-only regression caps lose `0` wins and save **`0.0%` of i9 minutes**. That's because `mibz2` agents **already** filter aggressively upstream: **199 of 294 rows (`67.7%`)** in `frontier/dead-ends.tsv` died locally before spending a single minute on the i9.

### Verdict on #3
**Do not add automated no-progress or headroom stopping gates.** Keeping human/agent judgment about whether an attempt is a *minor tweak to a dead mechanism* vs a *genuinely new mechanism* is already doing almost all the safe filtering.

---

## What *Is* Worth Doing (Three Small, Zero-Risk Habits)

Even though none of the three heavy mechanisms is warranted right now, our audit surfaced three tiny operational habits that cost almost nothing and fix real blind spots:

1. **Keep raw forecasts, never hardcode `0.40/0.92`, and double-check units (CPU-across-workers vs wall ms).** The single biggest error in `forecast_shrink.py` was a 9.6x CPU-vs-wall unit mistake (`H2`), and the second biggest distortion in our own first pass was scraping "Missed predictions" prose instead of primary pre-registered cells. Recording one clean, machine-readable primary-cell line (`parent_ms`, `forecast_ratio`, `expect_seconds`) in each registration README/JSON eliminates both traps automatically.
2. **Focus pre-i9 screening on *breadth guardrails*, not tighter primary-gain shrinkage.** Post-Dec-23, `mibz2`'s primary Wikidata forecasts were already accurate (`2.65 pp` MAE on x4 10T). What actually wasted the most i9 minutes (`stream-source-pool` ×4, `forward-fallback` ×2, `frame-pool` v1, `decode-parallel-low-thread`) was **guardrail regressions** (`text`, `records`, `onebyte`, `1T`). Cheap local/VM checks that flag `text` fixed-overhead or small-file guardrail regressions before queuing save far more i9 time than shrinking Wikidata numbers.
3. **If you ever revisit calibration later, test it in shadow mode for 30+ independent recipes first.** Track whether a heavy-tailed discrepancy model + an explicit pre-run guardrail-risk flag improves Brier score on **joint adoption** (`primary pass AND guardrails pass`) before letting any formula touch a gate or queue order.
