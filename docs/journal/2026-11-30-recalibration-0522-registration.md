# Pre-release §5c worker-count recalibration for v0.5.22 (frozen registration)

**Pinned decoder:** `91b7d73f2986c9c6c276e658e5c742c79356a13d` (`origin/master`, post-`v0.5.21` `a9616449ed7a63d156fca2d3929b2ab876074d64`)
**Recipe:** `just bench-recalibrate-0522` on branch `bench/recalibrate-0522` (zero changes to `src/`, `Cargo.toml` or `Cargo.lock` relative to `91b7d73f`; the recipe checks it with `git diff --quiet`)
**Policy:** `docs/RELEASING.md` §3.4, §5c and §5.4; `docs/team/PERFORMANCE-POLICY.md` §2
**Design:** identical to `docs/journal/2026-11-29-recalibration-0520-registration.md` (on `bench/recalibrate-0520`, `acf32bcc`; itself the 0.5.18 §3 design: same arms, counts, corpora, rounds, settles, Holm families and α), re-pinned. The recipe is `bench-recalibrate-0520` (`acf32bcc`) cherry-picked onto `91b7d73f` with only its name, pin and registration path changed. `src/parallel.rs` (the trims), `examples/ab.rs` and `.just/bench.just` outside this recipe are byte-identical between `513a321d` and `91b7d73f`, so the arms' references are unchanged.

## 1. Why §5c applies to v0.5.22

`bench/release_preflight.py classify_paths(["src/rle.rs"])` puts `src/rle.rs` in the worker-cost set, so `requires_recalibration = true`, and the gate accepts only a `completed` recalibration. The one software change since `v0.5.21`:

- `#1703` (`91b7d73f`): on AVX2, `rle::unrle` (each worker's RLE1 inverse, `decode_block` and `parallel.rs`'s column route) calls the raw-AVX2 two-load kernel directly; the four-load kernel is deleted. It changes the work per block inside every worker, not admission, scratch or window. CI Benchmark 46337139805 (4-vCPU AMD EPYC runner): RLE1 stage −45.1% (−45.5, −44.7); whole-stage total −2.4%; text 1T −6.6%; Wikidata neutral (−1.2..+0.1%). Outputs byte-identical.

Lowering the workers' cost moves one of the two stations whose balance sets the knee, so the sweep is required on its merits as well as mechanically.

## 2. Traffic-model prediction (§5c.3, frozen before data)

Under MONODROMY's contention model (records 45–55) and `frontier/DECODER.md`: the shipped i9 Wikidata plans are worker-bound at every count (W/k − S of tens of ms on the 0.5.18–0.5.20 rows). RLE1 is about 1% of a Wikidata worker's time (the adoption delta's forecast: 0.5–1% at 1W), so W falls by about 1%, lowering W/k − S by a few ms at most at 8–10 workers. That lowers k* = W/S slightly and changes the sign of W/k − S at no shipped plan, so no count's best trim should move on Wikidata. Text, where RLE1 is a larger share, gains more per worker; a cheaper worker there favours the same or fewer workers, and the shipped trims are not above the reference's neighbours on it by more than one step. Random is a guard corpus.

- **Pinned 10, 8, 6, 4:** shipped `7/28`, `6/24`, `5/20` and eager `3/12` hold.
- **Unpinned 8–20:** shipped lazy `8/32` holds. `9/36`, `9/27` and `10/40..10/80` do not beat it.
- **Unpinned 6, 4:** shipped lazy `6/24` and `4/16` hold.
- Pinned 10 `8/32` (0.5.18–0.5.20's split finding, faster on Wikidata, slower on text) is predicted to recur as `A FINDING, NOT ADOPTED`, or not at all.

## 3. Decision rule (unchanged from 0.5.20)

- `NOT ADOPTED` (or `A FINDING, NOT ADOPTED`) in both families: the trims stay. Record `preflight_recalibration = completed` at commit `91b7d73f` with this bundle's evidence commit and SHA-256 in the `v0.5.22` receipt, and the verdict in `CHANGELOG.md` (§5c.4).
- Any `ADOPTS` cell (Holm α 0.025, no primary or guard loss, no RSS violation): the retune of `src/parallel.rs` is a separate C6 trim PR, and `bench-release-preflight` is re-run on the resulting candidate before `v0.5.22` publishes.
- A VOID family is not a pass. Repair the cause and re-run that family under this same rule. Re-scorers use `hold_max` 9 for the pinned family (`2026-11-28-release-0-5-19-recal-rescore.md`).
- **Diagnostic (decides nothing):** system-wide IMC DRAM counters when `kernel.perf_event_paranoid <= 0`.
