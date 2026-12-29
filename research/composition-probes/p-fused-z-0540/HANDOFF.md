# Handoff: Front-Only Fused Constructor Z on 0.5.40 (`research/p-fused-z-0540`)

## Executive Summary

The preserved front-only fused constructor candidate **Z** from
`research/p-fused-constructor@95b2b412` has been cleanly ported onto the current
qualified `0.5.40` decoder (`2791a628ebc6c0fd42ce40f86455119b1481cf64`), keeping
position-composed **Y** and `b2v9` / `src/open/endpoint/out_scratch_flat/retained.rs`
strictly separate (`retained.rs` is untouched).

All three review caveats from `research/explorations/p-fused-constructor/receipts/review/independent-review.md` are resolved,
independent B5/soundness review passed (`0` defects), every correctness, guard-page,
damage, allocation, and machine-code gate passed, and 0.5.40 screening confirmed a
material end-to-end gain on fresh `wikidata-x4`:
- **Callgrind `decode_direct_within` Ir (1w)**: `-20.64%` (`-460.8M` Ir) on `wikidata`,
  `-22.89%` (`-479.0M` Ir) on `wikidata-h06`, with `0` Ir change in `spell_inline_long_avx2`.
- **16-round paired fresh-process VM screen (4w, D & J layouts)**:
  - `wikidata-x4`: `api_s` pooled **`0.8886 [0.8552, 0.9234]`** (`D=0.8681`, `J=0.9097`,
    **`-11.1%`**), `cpu_s` pooled **`0.8838 [0.8621, 0.9060]`** (`-11.6%`), RSS `1.0035`.
  - `wikidata-h06`: `api_s` pooled **`0.8741 [0.8632, 0.8851]`** (**`-12.6%`**), RSS `1.0246`.
  - All 6 non-Wikidata breadth guards (`text`, `records`, `random`, `runs`, `pattern`,
    `onebyte`) span `1.0` with peak RSS `<= 1.0083`.
- **Split-allocator peak heap (1/2/4/10w)**: lower than `0.5.40` stock on every multi-block
  workload (`10w` `wikidata-x4` `-1.45%` / `-16.06 MB`, `wikidata` `-4.52%`, `h06` `-6.19%`,
  `text` `-22.34%`, `empty`/`bad` `-91.78%`, `trunc` `+3.38% <= +5%`).

A reviewed, dry-validated, bounded physical i9-10900K qualification recipe is ready at
`bench/cooperative/bench-p-fused-z-0540-i9.json`. **No production merge, no edit to
`bench/workstation-queue.txt`, and no physical i9 run have been performed.**

## Exact Resumable Pins

- **Branch**: `research/p-fused-z-0540`
- **Baseline (`0.5.40` `origin/master`)**: `2791a628ebc6c0fd42ce40f86455119b1481cf64`
- **Port commit (code + caveat fixes + witness)**: `21ac2c822209c51ee7c3096d534006f310e2dcae`
- **Preserved historical study (untouched)**: `research/p-fused-constructor@95b2b412`
- **Patch**: `research/composition-probes/p-fused-z-0540/patches/z-0540.patch`
  - SHA-256: `2c971610e6936c6c138f2e9e158c4496640a40721bd5ac74bfd4723d14fe666c`
  - Exact diff of `2791a628..21ac2c82`; `src/open/endpoint/out_scratch_flat/retained.rs` untouched.
- **Tree identities**:
  - `stock`: `f5b2e2a5e7148e6246b6738a05dce61daf4d22490350463d1663f28bb54f8477`
  - `z`: `00e4ae2c6142fd78337ea3ab5142ba0be45909d9288e932f1101f74cacd76650`
- **Recipe**: `bench/cooperative/bench-p-fused-z-0540-i9.json`
  - Registration digest: `52dc36b79fcc4e84a686c658190399a128b34cadaea50af9077a2aa34cadb3fe`
  - Validator target: `just validate-bench-p-fused-z-0540-i9`
  - Validation input manifest: `bench/ab-validation-inputs.json` (`bench-p-fused-z-0540-i9`)

## Preserved Receipts (`research/composition-probes/p-fused-z-0540/results/`)

| Receipt | Contents |
|---|---|
| `verification-gates.txt` | Full unit/integration/clippy/rustfmt/feature/frame-pointers/two-copies/guard-page/exact/damage summary |
| `join-census-0540.txt` | `--cfg join_census` across all 9 corpora (0 differs; 928/928 dense-taken blocks taken by constructor on `wikidata-x4`, 1,724 lane-read, 923 fused beside lane) |
| `memory-0540.txt` | Split-allocator 1w/2w/4w/10w (0 ms and 5 ms overlap) peak & idle heap comparison (`S0540` vs `Z0540`) |
| `callgrind-0540.txt` | 1w Callgrind whole-process `Ir` (`wikidata` and `wikidata-h06`) |
| `callgrind-0540-breakdown.txt` | `callgrind_annotate --inclusive=yes` showing `-20.64%` / `-22.89%` in `decode_direct_within` and `0` change in `spell_inline_long_avx2` |
| `paired-16r-summary.txt` | 16-round balanced D & J paired fresh-process VM screen summary across all 9 corpora + 1w `wikidata-x4` |
| `paired-16r.jsonl` | Raw per-round JSONL samples for the 16-round paired screen |
| `machine-code-parity.txt` | `objdump -d -C` AVX2 + joined hot-loop parity verification in both `D` and `J` layouts |
| `independent-recipe-review.md` | Independent read-only audit of the recipe, scorer, pins, receipts, and `21ac2c82` port |

## Exact Next Steps (When Ready to Qualify on Physical i9)

Nothing below has been executed yet. To run physical i9 qualification on a PR/commit that
lands the recipe (without merging the Z code to `master`):

1. **Re-verify dry run in CI / locally**:
   ```bash
   just validate-bench-p-fused-z-0540-i9
   ```
   (Verifies all SHA-256 pins, schema-2 registration, synthetic scorer unit tests, builds
   `stock-D`, `z-D`, `stock-J`, `z-J` from `2791a628` + `z-0540.patch`, checks machine-code
   parity on `D` and `J`, runs `ab validate run`, and decodes all 9 inputs through `child.sh`
   against registered FNV-1a hashes.)
2. **Register & queue via normal workstation queue admission** (requires owner/normal queue PR
   with green `ab-recipe-validation` check):
   - Add `bench-p-fused-z-0540-i9` to `bench/workstation-queue.txt` pinned to the exact
     recipe commit carrying registration digest
     `52dc36b79fcc4e84a686c658190399a128b34cadaea50af9077a2aa34cadb3fe`.
3. **Score final physical evidence** (resumable across its 4 batches):
   ```bash
   python3 -B research/composition-probes/p-fused-z-0540/i9/score.py <EVIDENCE_DIR> <DISPATCHED_PIN>
   ```
   - `PASS` opens a normal production PR for the front-only Z port (`21ac2c82`) through
     standard review and release gates.
   - `LOSS` hands the guard/memory tradeoff to Louis.
   - `STOP` closes front-only Z on `0.5.40` without retries.
4. **Separate follow-up (do not mix into this recipe)**:
   - Any position-composed **Y** or `b2v9` / `retained.rs` change (`PROJECT_WORDS` / 1/8
     `growth` over `0.5.40`'s `retained.rs`) remains an independent study to be evaluated
     separately after front-only Z is resolved.
