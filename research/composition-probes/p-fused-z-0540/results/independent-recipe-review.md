# Independent Adversarial Audit — `research/p-fused-z-0540` (`bb0698f3`)

**Overall Verdict:** `PASS WITH MINOR FINDINGS` (all minor documentation/receipt findings subsequently resolved in the final handoff commit; **0 blocking defects**).

All core attribution, soundness, statistical-balance, SHA-256 pinning, CI/Podman compatibility, and receipt-consistency invariants hold.

## Blocking Defects

None.

## Minor / Non-Blocking Observations (All Resolved)

1. **Build path in raw Callgrind breakdown (`results/callgrind-0540-breakdown.txt`)**: Normalized local checkout prefix to relative `src/...` paths in `callgrind-0540-breakdown.txt` (not hashed in `bench-p-fused-z-0540-i9.json`).
2. **Shorthand phrasing in `HANDOFF.md`**: Clarified the `join-census-0540.txt` summary row to `928/928 dense-taken blocks taken by constructor (1,724 lane-read, 923 fused beside lane)`.
3. **Historical review path in `README.md` / `HANDOFF.md`**: Expanded `receipts/review/independent-review.md` to the full repository path `research/explorations/p-fused-constructor/receipts/review/independent-review.md` on `research/p-fused-constructor@95b2b412`.
4. **Pending audit artifact reference**: Satisfied by committing this file (`results/independent-recipe-review.md`).

Additional verified observations:
- `src/placed/contiguous/budget/pooled_budget_tests.rs` (`21ac2c82`): `assert!(!shelf.queues.lock().unwrap().is_empty())` is sound (`give()` pushes iff `capacity() != 0`), witnessing contiguous queue allocation and return when `Front::able(k)` holds; earlier pre-`tape_in` handoff timing (`src/open.rs`) is separately supported by code inspection and 10w peak-heap probes.
- `i9/validate.py --dry` builds all 4 arms (`stock-D`, `z-D`, `stock-J`, `z-J`), runs `ab validate run`, verifies `objdump` AVX2 + joined-loop parity on both `D` and `J`, and decodes every input through both `stock-D` and `z-D` against registered output FNV-1a hashes.

## Verification Checklist

| # | Audited Area | Check & Evidence | Status |
|---|---|---|---|
| 1 | **Attribution separation** | `git diff 2791a628..HEAD -- src/open/endpoint/out_scratch_flat/retained.rs` is empty (0 lines). No `b2v9` or position-composed `Y` changes in `src/` or `Cargo.toml`. | PASS |
| 2 | **Workstation queue untouched** | `git diff 2791a628..HEAD -- bench/workstation-queue.txt` is empty (0 lines). | PASS |
| 3 | **Port witness & patch fidelity** | `21ac2c82` witness in `pooled_budget_tests.rs` is sound. `diff -u <(git diff --full-index 2791a628..21ac2c82) patches/z-0540.patch` is empty (byte-for-byte exact match). | PASS |
| 4 | **Commit & metadata hygiene** | All commits have author & committer `Louis Maddox <louismmx@gmail.com>`. Zero AI attribution in commits, recipe JSON, scripts, `README.md`, or `HANDOFF.md`. | PASS |
| 5 | **Schema-2 recipe & budgets** | `coop.validate(plan)` and `measure.validate_measure(plan)` pass with 0 errors. `batch_seconds=900 <= 1800`, `budget_seconds=3000 <= 14400`, `investigation_budget_seconds=3000 <= 172800`, `900*4 >= 0.5*3000`. | PASS |
| 6 | **Pins & digests** | All 5 `sources`, 1 `builds` (`child.sh`, git mode `100755`), and 9 `files` SHA-256 hashes verified exact. Registration digest `52dc36b79fcc4e84a686c658190399a128b34cadaea50af9077a2aa34cadb3fe` matches `README.md`, `HANDOFF.md`, and `machine-code-parity.txt`. `arms.py` tree identities verified exact against `2791a628` (`stock`) and `21ac2c82` (`z`). | PASS |
| 7 | **Balance & t-critical math** | 4 arms -> `arm_order` rotate+reverse cycle = `2 * 4 = 8` rounds; `4 batches * 32 rounds = 128 = 16 cycles`; `df = 15`; `T95 = 2.131450` matches `t_{0.975,15} = 2.1314495...` to 6 decimal places. | PASS |
| 8 | **Decision rule parity (JSON vs `score.py`)** | Exact 1:1 correspondence: `faster()` (`D[0]<1 and J[0]<1 and pooled[2]<1`), Wikidata guards (`pooled[1]>1`), secondary guards (`pooled[1]>1 and pooled[0]>1.015`), peak RSS (`>1.05` on all 9 inputs), verdicts `PASS`/`LOSS`/`STOP`. | PASS |
| 9 | **Malformed / partial / unpinned refusal** | `readback()` enforces exact plan, `completeness=="final"`, registration digest, and `pin`, then `coop.verify()` + `measure.verify_grid()` + `table()`. `validate.main(False)` synthetic and refusal tests pass cleanly. | PASS |
| 10 | **CI & Podman housing soundness** | `ab_recipe_ci.recipes(HEAD)` discovers `bench-p-fused-z-0540-i9` (`validation_key` computes cleanly). `bench/ab-validation-inputs.json` covers every path read by `validate.py --dry`. Absent `corpora/wikidata.bz2` in CI is handled gracefully. Offline Podman housing pre-fetches `roles` and `origin/bench-data`, and `arms.py` writes only under `target/` and `/tmp`. | PASS |
| 11 | **Screening & verification receipts consistency** | Independently recomputed all 10 rows (640 samples) of `paired-16r.jsonl` (`MATCH=True` 10/10 against `paired-16r-summary.txt`, `README.md`, `HANDOFF.md`; uniform hashes, `fallback=False`, balanced rotation+reversal verified). Callgrind diffs (`-460,784,495` = `-20.64%` / whole `-15.67%`; `-479,020,416` = `-22.89%` / whole `-19.11%`; `spell_inline_long_avx2` 0 diff) and memory figures verified exact against raw receipts. | PASS |
| 12 | **`HANDOFF.md` file references** | All referenced local and historical paths verified present. | PASS |
