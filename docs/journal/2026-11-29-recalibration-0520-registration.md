# Pre-release §5c worker-count recalibration for v0.5.20 (frozen registration)

**Pinned decoder:** `513a321d314bf9751fd9c7dd086e11bbafbeb1cb` (`origin/master`, post-`v0.5.19` `d7f1e388b5235fcc432c6e83e740bcdf771338ba`)
**Recipe:** `just bench-recalibrate-0520` on branch `bench/recalibrate-0520` (zero changes to `src/`, `Cargo.toml` or `Cargo.lock` relative to `513a321d`; the recipe checks it with `git diff --quiet`)
**Policy:** `docs/RELEASING.md` §3.4, §5c and §5.4; `docs/team/PERFORMANCE-POLICY.md` §2
**Design:** identical to `docs/journal/2026-11-28-recalibration-0519-registration.md` (itself the 0.5.18 §3 design: same arms, counts, corpora, rounds, settles, Holm families and α), re-pinned. The recipe is `bench-recalibrate-0519` (`98cdd74e`) cherry-picked onto `513a321d` with only its name, pin and registration path changed. `src/parallel.rs` (the trims) is byte-identical to `v0.5.19` and to `00df0ba3`, so the arms' references are unchanged.

## 1. Why §5c applies to v0.5.20

`bench/release_preflight.py classify_paths` over `v0.5.19..513a321d` flags `src/huff.rs`, `src/block.rs` and `src/bits.rs` in `WORKER_COST_EXACT`, so `requires_recalibration = true`, and the gate accepts only a `completed` recalibration. The one software change since `v0.5.19`:

- `#1343` (`c51dade963`): the scanner's Huffman decode with three-symbol root entries (B=10, K=3), single-`u32` `u8`-chunk staging and a refill pipelined under the last lookup. It changes the serial scanner's per-block cost (C6 i9 adoption run, `origin/evidence 44e8cc57`: Wikidata serial scan 0.938 [0.934, 0.943], text 0.897), not the workers' kernel, admission, scratch or window. The scanner's output to the workers is byte-identical (parity 32/32 with equal `out` and `scanned`).

Changing the scanner's cost moves one of the two stations whose balance sets the knee, so the sweep is required on its merits as well as mechanically.

## 2. Traffic-model prediction (§5c.3, frozen before data)

Under MONODROMY's contention model (records 45–55) and `frontier/DECODER.md`'s "No 8-worker tie on the shipped build": the shipped i9 Wikidata plans are worker-bound at every count (W/k − S ≈ +78.5 ms at pinned 8T, +39.6 at pinned 10T, +19..+29 at unpinned 10–20T on the 0.5.18 rows). A ~6% faster scanner lowers S by roughly 9 ms. That raises k* = W/S slightly but changes the sign of W/k − S at no shipped plan, so no count's best trim should move on Wikidata. Random, which is scanner-bound, is a guard corpus here; a faster scanner there favours more workers, not fewer, and the shipped trims are not below the reference's neighbours on it.

- **Pinned 10, 8, 6, 4:** shipped `7/28`, `6/24`, `5/20` and eager `3/12` hold.
- **Unpinned 8–20:** shipped lazy `8/32` holds. `9/36`, `9/27` and `10/40..10/80` do not beat it.
- **Unpinned 6, 4:** shipped lazy `6/24` and `4/16` hold.
- Pinned 10 `8/32` (0.5.18 and 0.5.19's split finding, faster on Wikidata, slower on text) is predicted to recur as `A FINDING, NOT ADOPTED`.

## 3. Decision rule (unchanged from 0.5.19)

- `NOT ADOPTED` (or `A FINDING, NOT ADOPTED`) in both families: the trims stay. Record `preflight_recalibration = completed` at commit `513a321d` with this bundle's evidence commit and SHA-256 in the `v0.5.20` receipt, and the verdict in `CHANGELOG.md` (§5c.4).
- Any `ADOPTS` cell (Holm α 0.025, no primary or guard loss, no RSS violation): the retune of `src/parallel.rs` is a separate C6 trim PR, and `bench-release-preflight` is re-run on the resulting candidate before `v0.5.20` publishes.
- A VOID family is not a pass. Repair the cause and re-run that family under this same rule. Re-scorers use `hold_max` 9 for the pinned family (`2026-11-28-release-0-5-19-recal-rescore.md`).
- **Diagnostic (decides nothing):** system-wide IMC DRAM counters when `kernel.perf_event_paranoid <= 0`.
