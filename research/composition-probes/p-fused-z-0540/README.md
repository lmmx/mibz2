# Front-Only Fused Constructor Z Ported onto 0.5.40 (`bench-p-fused-z-0540-i9`)

This probe ports the front-only fused constructor candidate **Z** from the preserved
study on `research/p-fused-constructor@95b2b412` onto the current qualified `0.5.40`
decoder (`2791a628ebc6c0fd42ce40f86455119b1481cf64`), resolves all three caveats from
`research/explorations/p-fused-constructor/receipts/review/independent-review.md`, verifies exactness, memory safety, allocation,
and machine-code parity, screens the actual `0.5.40` port on valid pinned workloads,
and packages a bounded physical i9-10900K qualification recipe.

**Strict attribution separation:** position-composed **Y** and `b2v9` /
`src/open/endpoint/out_scratch_flat/retained.rs` are excluded.
`src/open/endpoint/out_scratch_flat/retained.rs` has **0 diff lines** against `0.5.40`
(`2791a628`).

**Status:** PASS on the i9 on 29 December 2026: Wikidata x4 0.9287 [0.9258, 0.9316] of stock's time, no guard or
memory loss (`results/i9.md`). The text below is the registration as it stood before the run, apart from one
correction: public `decode_parallel` takes the direct route from 8 physical cores, not 6.

## Exact Pins

| Artifact | Value |
|---|---|
| `0.5.40` baseline (`origin/master`) | `2791a628ebc6c0fd42ce40f86455119b1481cf64` |
| `0.5.40` front-only Z port commit | `21ac2c822209c51ee7c3096d534006f310e2dcae` |
| Preserved source study (`29ce1ebc` base) | `research/p-fused-constructor@95b2b412` (Z `.pin`: `3fec90e89ca81834cd5f0fad409b249d37b6123d248e28696fc0a2c4a0c948cf`) |
| Patch (`patches/z-0540.patch`) SHA-256 | `2c971610e6936c6c138f2e9e158c4496640a40721bd5ac74bfd4723d14fe666c` |
| Assembled `stock` tree identity | `f5b2e2a5e7148e6246b6738a05dce61daf4d22490350463d1663f28bb54f8477` |
| Assembled `z` tree identity | `00e4ae2c6142fd78337ea3ab5142ba0be45909d9288e932f1101f74cacd76650` |
| Compiler | `rustc 1.99.1 (58cf8f9c3 2026-10-13)` |
| Cooperative recipe | `bench/cooperative/bench-p-fused-z-0540-i9.json` |
| Recipe registration digest | `52dc36b79fcc4e84a686c658190399a128b34cadaea50af9077a2aa34cadb3fe` |

## What Changed in the 0.5.40 Port

Three changes landed between `29ce1ebc` and `0.5.40` (`2791a628`):
- `#4111` (`d7c4a0733`): `h81` RLE1 candidate positioning in `src/open/endpoint/out_scratch_flat/retained.rs` (kept untouched).
- `#4122` (`47946bf93`): aarch64 cfg fix (kept untouched).
- `#4163` (`803503262`): shared 2 KiB `Frames<'f>` / `Shelf<'f>` pooling on first demand in `src/placed/contiguous.rs`, `frames.rs`, and `open.rs`.

Integration of front-only Z (`V5 + V6 guards + cap + skip + tails + tighter + growth + flags`)
with `#4163`'s `Shelf<'f>` / `Frames<'f>` architecture:
1. **`joined::Front` queue & strip borrowing (`src/placed/contiguous.rs`)**: `joined::Front`
   and `fused.rs` address rank queues by 32-bit rank offset from a single contiguous base
   pointer (`q: *mut u8`), whereas `0.5.40` uses 2 KiB `Frames<'f>` for `ranks.queues` and
   `buf.tape`. On blocks admitted by `joined::Front`, `rle` is borrowed from `shelf.queues`
   and `strips` from `shelf.strips`, handed to `try_program_ranks_slice` (`Q = [u8]` via
   existing `outq::Chunks`), and immediately returned via `shelf.queues_done` right after
   `Program::edit` (before `tape_in`), while `buf.tape` remains on `shelf.frames`.
2. **No double-sizing of `Slab` queue frames**: `frames_for(workers, blocks, joined_able)`
   sizes queue frames to `0` when `Front::able(k)` is true so the `Slab` does not reserve
   unused queue frames alongside `shelf.queues`.
3. **Demand-zeroed first allocation (`src/joined/dense.rs`)**: `Dense::made` allocates
   `vec![0; need]` when `self.out.is_empty()` to preserve demand-zeroed OS pages on fresh
   calls and avoid upfront faults on the untouched `SPARE` tail.
4. **Empty/invalid stream fast path (`src/placed/contiguous.rs`)**: skipping
   `decoders[0].joined` when `bits.is_empty()` cuts `empty.bz2` and `bad.bz2` peak heap
   by `-91.78%` relative to `0.5.40`.
5. **Interaction with `#4111` (`flags`)**: on `0.5.40`, `induced_position_edges` sets
   `rle_meta.positioned = true`, so `scan_long_word_flags` is already skipped on positioned
   blocks (`collect_flags = collect_meta && !rle_meta.positioned`) and still accelerates
   non-positioned/fallback blocks. Nearly all of Z's front-end `Ir` reduction (`-460.8M` Ir
   on `wikidata`, `-479.0M` Ir on `wikidata-h06`) remains intact on top of `0.5.40`.

## Resolution of All Documented Review Caveats

All three caveats from `research/p-fused-constructor@95b2b412` (`research/explorations/p-fused-constructor/receipts/review/independent-review.md`)
are resolved in-tree:

1. **Inherited V6 unit test defect (`src/joined/made.rs`)**: `maximum_claim_after_shipped_reader`
   now exercises both initial capacity `900_050` growing to `room(18_001) == 900_069` and
   initial capacity `900_100` with zero growth, matching `head.rs`'s clamped `groups` limit.
   `cargo test --lib --locked` passes with `407 passed, 0 failed` and 0 skipped tests in
   `joined`/`open`/`contiguous`.
2. **Naive-window oracle test & doc comment (`src/open/interval_rle.rs`)**: added
   `scan_long_word_flags_matches_naive_oracle` covering lengths `17..=80`, all positions,
   runs of 3, final-byte-only quartets, and seeded pseudorandom words; updated the stale
   SWAR-u128 doc comment to match the 16-start + 8-start SSE2 implementation.
3. **Stale comment (`src/joined/dense.rs`)**: updated `"room for the strips of max_len rows
   and a batch more"` to describe the exact clamped strip-allocation invariant.
4. **Additional witness (`src/placed/contiguous/budget/pooled_budget_tests.rs`, `21ac2c82`)**:
   added explicit `assert!(!shelf.queues.lock().unwrap().is_empty())` in the joined-front
   branch of `frame_input_lends_queues_then_codes_unless_refused` so the test asserts queue
   return regardless of CPU feature dispatch.

## Recovered Historical Evidence (`research/p-fused-constructor@95b2b412`)

The completed 12-arm historical campaign on `29ce1ebc` was recovered rather than repeated:
- **Z** (`3fec90e8...`, front-only) cleared every frozen core-model gate: Wikidata sample
  `-773,430.3` / file `-753,165.2` cycles/block vs stock (`-23,809.4` vs G), own-apart loop
  `176,723.6` (`>= 140,000`), worst later stage `+2,251.0` (`<= +15,000`), h06 `-1,280,824.7`
  cycles/block; retained heap `-846.8 KiB` (Wikidata) and `-1,105.2 KiB` (h06) vs G; passed
  all 429 1w files, 129 isolated refusals, 573 real blocks, 2/4/10w + 5 ms overlap, `exact.sh`,
  6/6 planted faults, frame pointers, two-copies, and MSRV 1.80.0.
- **Y** (`7887d831...`, `K + b2v9` with `PROJECT_WORDS` under 1/8 `growth`) achieved
  `-904,996.2` cycles/block vs stock, of which `~144.0k` came from `b2v9` (`retained.rs`)
  and `~11.4k` plus `-856 KiB` / `-1,115 KiB` retained memory came from `K`. That `b2v9`/Y
  attribution is kept strictly separate from this front-only Z port.

## 0.5.40 Verification & Screening Summary

All receipts are persisted under `results/`:

### Verification (`results/verification-gates.txt`, `results/join-census-0540.txt`, `results/memory-0540.txt`)
- **Tests & lints**: 407 lib tests, 22 integration tests (`corpus`, `cpu_identity`, `decode`,
  `kernel_routes`), `clippy -D warnings` (0 warnings), `rustfmt --check`, 3 feature-matrix
  checks, `-C force-frame-pointers=yes`, and two crate copies in one binary — all PASS.
- **Exactness & guard pages**: 49/49 guard-start (`FILL=1`), 49/49 guard-end (`FILL=255`),
  90/90 whole multi-worker + `wikidata-x4` decodes, 1,500/1,500 damaged inputs — bit-identical
  to `0.5.40` stock; `--cfg join_census` reports **0 differs** across all 9 corpora
  (`wikidata-x4`: 1,724/1,724 lane-read, 928 dense taken, 923 fused beside lane).
- **Split-allocator memory (`Z0540` vs `S0540`)**:
  - 1w peak: `empty`/`bad` `-91.78%`, `trunc` `+3.38%`, `text` `-17.87%`, `wikidata` `-1.01%`,
    `wikidata-h06` `-1.24%`, `wikidata-x4` `-0.26%`, `records`/`random` `+0.000%`.
  - 10w peak (0 ms / 5 ms overlap): `wikidata-x4` `-1.45%` (`-16.06 MB`), `wikidata`
    `-4.52%` / `-4.50%`, `wikidata-h06` `-6.19%` / `-6.37%`, `text` `-22.34%`,
    `records`/`random` `+0.000%`.
- **Independent adversarial B5 & soundness review**: PASS on `4160c41a` (0 B5/UB/lifetime/
  attribution/caveat defects; 1 minor test witness suggestion adopted in `21ac2c82`).

### 0.5.40 Callgrind `Ir` (`results/callgrind-0540.txt`, `results/callgrind-0540-breakdown.txt`)
Deterministic 1-worker `decode_direct_within` counts (`S0540-D` -> `Z0540-D`):
- `wikidata`: `2,232,611,946 -> 1,771,827,451` (**`-460,784,495` Ir = `-20.64%`**;
  whole-process `-15.67%`). `spell_inline_long_avx2` unchanged at `379,462,581` Ir (`0` diff).
- `wikidata-h06`: `2,092,934,697 -> 1,613,914,281` (**`-479,020,416` Ir = `-22.89%`**;
  whole-process `-19.11%`). `spell_inline_long_avx2` unchanged at `375,738,719` Ir (`0` diff).

### 0.5.40 Paired Fresh-Process VM Screen (`results/paired-16r-summary.txt`, `results/paired-16r.jsonl`)
16 balanced rounds (4 four-round cycles), fresh processes calling `decode_direct_within`
directly (required on this 4-core VM because public `decode_parallel` routes `< 8` physical
cores to `par_fused`, whereas the 10-core i9 routes `decode_parallel(..., 10)` to
`decode_direct_within`), in both `D` (default) and `J` (JCC32) code layouts:

| Workload | Workers | `S0540-D` -> `Z0540-D` med (ms) | `api_s` D | `api_s` J | `api_s` Pooled [95% CI] | `cpu_s` Pooled [95% CI] | Peak RSS |
|---|---:|---:|---:|---:|---|---|---:|
| `wikidata-x4` | 4 | `658.4 -> 573.2` | `0.8681` | `0.9097` | **`0.8886 [0.8552, 0.9234]`** | `0.8838 [0.8621, 0.9060]` | `1.0035` |
| `wikidata-x4` | 1 | `2375.9 -> 2070.3` | `0.8711` | `0.9170` | **`0.8937 [0.8247, 0.9685]`** | `0.8971 [0.8344, 0.9644]` | `1.0000` |
| `wikidata` | 4 | `168.2 -> 151.0` | `0.9006` | `0.9193` | `0.9099 [0.8271, 1.0010]` | `0.9072 [0.8435, 0.9758]` | `1.0080` |
| `wikidata-h06` | 4 | `137.7 -> 114.3` | `0.8662` | `0.8821` | **`0.8741 [0.8632, 0.8851]`** | `0.8680 [0.8553, 0.8808]` | `1.0246` |
| `text` | 4 | `34.8 -> 34.6` | `0.9830` | `0.9649` | `0.9739 [0.9423, 1.0066]` | `0.9691 [0.9306, 1.0093]` | `1.0080` |
| `records` | 4 | `32.2 -> 33.0` | `1.0670` | `0.9366` | `0.9997 [0.9408, 1.0622]` | `1.0022 [0.9802, 1.0247]` | `1.0083` |
| `random` | 4 | `32.7 -> 34.0` | `1.0368` | `0.9851` | `1.0106 [0.9457, 1.0799]` | `0.9962 [0.9257, 1.0720]` | `1.0079` |
| `runs` | 4 | `4.9 -> 5.0` | `1.0455` | `0.9773` | `1.0108 [0.9086, 1.1246]` | `0.9985 [0.9716, 1.0261]` | `1.0000` |
| `pattern` | 4 | `22.1 -> 22.0` | `0.9785` | `0.9286` | `0.9532 [0.8772, 1.0359]` | `1.0108 [0.9758, 1.0470]` | `1.0070` |
| `onebyte` | 4 | `7.5 -> 7.7` | `0.9840` | `1.0109` | `0.9974 [0.9388, 1.0595]` | `1.0112 [0.9944, 1.0284]` | `1.0000` |

**Screening conclusion:** The front-only Z port delivers a material **-11.1% pooled `api_s`**
(**-11.6% `cpu_s`**) end-to-end speedup on fresh `wikidata-x4` (and **-12.6%** on held-out
`wikidata-h06`) on top of `0.5.40`, with neutral behavior on all 6 non-Wikidata guards and
lower peak heap. This justifies a bounded physical i9-10900K qualification run.

## Physical i9 Qualification Design (`bench/cooperative/bench-p-fused-z-0540-i9.json`)

- **Arms (4)**: `stock-D`, `z-D`, `stock-J`, `z-J` built via `i9/arms.py` from pinned
  `2791a628` (`stock`) and `2791a628 + patches/z-0540.patch` (`z`, identical to `21ac2c82`)
  in both default (`D`) and JCC32 (`J`) layouts, run through `examples/ab`'s public
  `mibz2-whole` (`decode_parallel`) at `threads: [10]`.
- **Balance & budget**: 4 resumable cooperative batches × 32 rounds/batch = **128 rounds** =
  **16 full 8-round rotate-and-reverse balanced cycles** (`2 × 4 arms`), 1 warmup/batch,
  60 s settle before each batch, `batch_seconds: 900`, `budget_seconds: 3000`.
- **Inputs (9)**: `wikidata-x4` (primary), `wikidata` and `wikidata-h06` (Wikidata guards),
  and `text`, `runs`, `pattern`, `records`, `random`, `onebyte` (breadth guards), all
  verified against pinned input and decoded-output FNV-1a hashes.
- **Frozen decision rule (`i9/score.py`)**: `PASS` iff `wikidata-x4` has `api_s` ratio `< 1`
  in both `D` and `J` with pooled 95% t-CI (`df=15`) strictly `< 1`, neither Wikidata guard
  has pooled CI low `> 1`, no secondary guard has pooled CI low `> 1` and ratio `> 1.015`,
  and peak RSS `<= 1.05` on every input.
- **Dry validation**: `just validate-bench-p-fused-z-0540-i9` (`i9/validate.py --dry`).
