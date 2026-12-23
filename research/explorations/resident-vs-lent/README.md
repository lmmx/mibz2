# Resident against lent: the i9 run answered the wrong question first

*Claim `resident-vs-lent` (owner direction, 18 December 2026, prototype batch 3, item 1). A
review of the queued i9 recipe `bench-worker-resident-decode-i9`, meant to land before it ran.
It had already run: started 16:33:29Z, ended 17:15:31Z (exit 0), about 40 minutes before this
claim was registered on master (#3692, 17:55Z). Under the claim's step (4) the recipe is not
amended after the fact; this record states the gap and supplies the lent comparison as
reported numbers for the readback. The frozen verdict is not touched or re-scored.*

## What ran

- Pin `4e8c397727e2372accd09a12a391a700812e7cff` (branch `prototype/worker-resident-decode`,
  ready tag at the same commit), i9-10900K.
- Bundle `worker-resident-decode-i9/run-20261218T163334Z.tar.gz` on the `evidence` branch at
  `e5597b6b1bc4`, SHA-256 `333562ebdc8e2487c2d2624f7c5edd384ca6c33cfc20cd95d898dfcecc600daa`
  (checked on download). Receipts under
  `receipts/bench-worker-resident-decode-i9/20261218T163329Z-4e8c397727e2/`.
- Exactness: 25 of 25 exact at 10 threads; resident `to_vec` equal to libbzip2
  (`02949df2…3577bf`). The run is not void.
- Frozen outcome: **KEEP** — hash (default 0.5822, jcc32 0.5759) and nl (0.6357, 0.6436)
  against `base`; none and tok measured, failed at the VM stage and never keepable.

## The two registration findings, checked

Against `research/explorations/worker-resident-decode/i9/README.md` and `run.sh` at the pin:

1. **The rule decides only `res:2` against `base`.** "KEEP the consumer if `res:2` / `base` wall
   at 10 workers … is at most 0.915 in both builds" (Rule, first bullet). "`lent` against
   `res:2` (whether residence adds anything to the absent destination)" is listed under
   "Reported, deciding nothing". Confirmed. In addition, `score.py` at the pin does not print
   that comparison at all: its ratio table is every arm against `base` only. The "reported"
   quantity existed only implicitly, as two `/base` columns.
2. **No arm prices the arena without in-worker consumption, or fill-free construction.**
   `run.sh` line 17: `ARMS=(base lent res:2 res:4 res:0 resof:2)`. `res:0` is the converse
   ablation (in-worker consumption without the arena). Fill-free construction is not rebuilt
   (DESIGN.md; KILL #3678) and the scorer reports Ir per byte per arm but has no arm that
   differs only by the fills. The claim `worker-resident-decode` asks for "ablations (arena
   alone; arena + fill-free; all three)"; the run supplies "all three" (`res:2`), "in-worker
   consumption alone" (`res:0`), and the shipped control (`lent`), not the first two.
   Confirmed.

## Resident against lent (reported numbers; this record's `lent_pairs.py`)

Computed from the unchanged bundle with the frozen scorer's method (repeat calls 1-5 of the
6-call process, medians per rep, ratios paired within a rep, median over the three reps).
Full output: `results/lent_pairs.txt`. Wall time, resident arm / `lent`, 10 workers:

| build | consumer | res:2 / lent [per rep] | res:0 / lent | res:4 / lent | resof:2 / lent |
|---|---|---|---|---|---|
| default | hash | **1.0172** [1.019 1.008 1.017] | 0.9957 | 1.0116 | 1.0057 |
| jcc32 | hash | **1.0143** [1.055 1.005 1.014] | 0.9967 | 1.0074 | 1.0151 |
| default | nl | **1.0149** [1.015 1.009 1.026] | 1.0085 | 1.0099 | 1.0096 |
| jcc32 | nl | **1.0216** [1.022 1.021 1.024] | 1.0091 | 1.0226 | 1.0269 |
| default | none | 1.0154 | 0.9950 | 1.0002 | 1.0097 |
| jcc32 | none | 1.0117 | 1.0089 | 1.0124 | 1.0137 |
| default | tok | 0.9440 | 0.8983 | 0.9193 | 0.9528 |
| jcc32 | tok | 0.9484 | 0.9186 | 0.9287 | 0.9915 |

At 10 workers `res:2` uses 8-15% more CPU and 19-42% more system time than `lent` for none,
hash and nl, with minor faults within about 15% (both near 7,000 a call against `base`'s
219,000).

**Counterfactual second rule** (the addendum this review would have frozen; information only,
decides nothing now): `res:2` / `lent` at 10 workers at most 0.915 in both builds. hash
1.0172 / 1.0143 and nl 1.0149 / 1.0216: **no gain over the shipped lent API** for either
deciding consumer. All twelve per-rep pairs for hash and nl are above 1.0.

## Attribution, as far as the arms allow

- **Absent destination: essentially the whole gain.** `lent/base` at 10 workers is hash
  0.5719 / 0.5677 and nl 0.6278 / 0.6303, at or below `res:2/base` in every case. The
  mechanism is visible in the cells: `base` pays about 219,000 minor faults and about 300 ms
  system time a call (the whole-output destination); `lent` and every resident arm pay about
  7,000 faults and about 20-30 ms.
- **The arena: nothing positive, a small cost at 10 workers.** `res:0` (pool buffers, arena
  off) against `res:2` is about 0.98-0.99 for hash and nl at 10 workers (quotient of the lent-paired medians), with lower LLC misses
  (about 27-28 against 37-40 per KB) and memory-controller traffic (1.76-1.84 against
  2.42-2.61 B/B). Four arenas do not help (res:4 ≈ res:2).
- **In-worker consumption: negative for the cheap consumers, positive only for the
  tokeniser at 7-10 workers.** For hash and nl, `res:0` is the in-worker-consumption arm
  without the arena and is within ±1% of `lent` (0.9957-1.0091). For `tok`, which is
  consumer-bound, `lent` serialises consumption on the calling thread and loses throughput
  from 4 to 10 workers (740 → 825 ms); in-worker consumption parallelises it, so resident
  arms beat `lent` by 5-10% at 10 workers. At 1 worker the reverse holds by 43-48%: `lent`
  overlaps one decoding worker with consumption on the caller, a second thread resident decode
  does not have. `tok` failed the VM stage and is not a deciding consumer.
- **Fill-free construction: unpriced.** No arm differs only by the fills. Instructions per
  output byte at 10 workers are 13.38 / 13.62 (`res:2`, default / jcc32) against 13.36 / 13.61 (`lent`) for hash
  and 13.43 / 13.68 against 13.42 / 13.66 for nl, so no fill reappears on the resident path at a level the counters
  resolve; that is the only check the bundle allows, and it is consistent with KILL #3678.
- **Memory-traffic prediction.** DESIGN.md froze "resident at most 0.5 B/B, `base` at least
  1.5" at 10 workers. Resident measured 2.05-3.08 (fails); `base` 4.46-5.56 (holds). `lent`
  measured 1.11-1.31 (none, hash, nl): lower than any resident arm.

## Disposition

- No addendum: the row ran before this claim existed, and a frozen verdict is not amended or
  rerun to change it.
- For the readback (claim `worker-resident-decode`, continuation
  `wait/worker-resident-decode--read-i9`): the frozen KEEP stands as stated — resident decode
  beats decode-then-consume by 36-42% for hash and nl at 10 workers — but it does not show a
  gain over what ships. On this run the shipped `StreamDecoder` lent path is 1.4-2.2% faster
  than `res:2` for both deciding consumers in both builds; the arena costs about 2%; fill-free
  construction is unpriced. A production-qualification follow-up for resident decode as such
  would need a question the lent API does not already answer, most plausibly parallel
  in-worker consumption for consumer-bound callers (the `tok` cells), which this run reports
  but whose consumer the VM stage already killed.
- The gap in the recipe itself (an undecided and unprinted "reported" comparison, and a
  missing ablation the claim required) is a registration lesson: a recipe whose `lent`
  control is within noise of the candidate on the VM should decide against `lent`, not
  report it.

## Reproduce

```
git fetch origin evidence
git show origin/evidence:worker-resident-decode-i9/run-20261218T163334Z.tar.gz > run.tgz
sha256sum run.tgz   # 333562eb…0daa
mkdir bundle && tar -xzf run.tgz -C bundle
python3 -I research/explorations/resident-vs-lent/lent_pairs.py bundle/run-20261218T163334Z
```
