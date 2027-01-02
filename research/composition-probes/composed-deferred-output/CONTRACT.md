# Frozen Comparison Contract: Composing #4252 and #4250

Frozen before any timing run on `2027-01-02`.

## Question

When `#4252` (`decoder-composition--safe-deferred-runs`, `d7b9d22d2`) and `#4250`
(`decoder-composition--sparse-block-open-route`, `b2053ff8e`) are composed on release `0.5.43`
(`1da4e7955`):

1. Which reachable routes across 1–20 workers actually retain compact `DeferredRle` output versus
   materialising `Done { bytes: Vec<u8> }` through `decode_owned`?
2. Does a compact `BlockOutput` ownership and charging scheme in `src/stream_composed.rs`
   (`both-compact`) compose both PRs' gains without expansion copies, starvation, new `unsafe`,
   workload/CPU identity gates, or CRC/prefix/error parity regressions?
3. Does `#4250`'s `Cap::SPARSE` route cause a double Open construction/walk on far-expanding sparse
   blocks via `OpenCells::invert_and_unrle_runs` -> `RetryFromRuns` -> `invert_runs`, and if so,
   what is its measured cost?

Scope boundary: distinct from `#4250` §8's long-stream memory investigation (allocator/pool RSS on
long `text`, `records`, `random`).

## Arms

All five arms are built from `rustc 1.99.1 (58cf8f9c3 2026-10-13)` in `--release` mode with
identical flags and verified for machine-code target-feature parity (`objdump -d`):

| Arm | Source | Role |
|---|---|---|
| `0.5.43` | `1da4e7955de70fcdbbe2e39356bdfddb2004a7ea` | Released baseline |
| `pr4252` | `0.5.43` + `#4252` `src/` and `tests/` (`d7b9d22d2`) | `#4252` alone |
| `pr4250` | `b2053ff8ef34bebf832a781b0c306a3eefb18adf` | `#4250` alone |
| `both-naive` | `0.5.43` + `#4250` + `#4252` (clean git merge only) | Diagnostic: `ComposedStream` still uses `Done { bytes: Vec<u8> }` + `decode_owned` |
| `both-compact` | `research/composed-deferred-output` | Candidate: `ComposedStream` uses `BlockOutput`, `mem_bytes()` charging, `expanded_len()` waking, zero-copy `DeferredRle` delivery |

## Machine & Regimes (VM Screen)

Host: 4-vCPU Linux VM (`nproc = 4`, 15 GiB RAM). Timings here are a VM screen, never physical
i9-10900K qualification verdicts:

- `1T` (`BzReader::new`, `Inner::Seq`): exact single-thread route.
- `2T` (`BzReader::parallel(_, 2)`, `Inner::Par`): exact 2-thread `StreamDecoder` route.
- `4T` (`BzReader::parallel(_, 4)`, `Inner::Composed` on 4-core host): eligible 4-worker route
  (3 bg workers + caller).
- `10T` (`parallel::with_machine` simulating 10 physical cores / 20 MiB L3 -> `composed_workers(10) = Some(9)`):
  oversubscribed 10-worker-on-4-vCPU screen for route reachability, scheduling, peak RSS, and
  relative ratios (`both-compact` vs `both-naive`/`pr4250`/`pr4252`/`0.5.43`). Not a physical
  10-core wall claim.
- `20T` (`parallel::with_machine` simulating 20 physical cores -> `composed_workers(20) = Some(19)`):
  oversubscribed RSS, slow-reader, and parity sanity check.

Delivery modes:
- `read` (`64 KiB` buffer loop)
- `fill_buf` (`BufRead::fill_buf` + `consume`)
- `read_to_end` (`Read::read_to_end` into empty `Vec::new()`)
- `slow` (`64 KiB` buffer loop with `1 ms` sleep between reads)

## Corpora (all SHA-256 pinned in `corpora_manifest.json`)

1. Real primary: `wikidata` (`bench/wikidata.json`, 12 windows from `bench-data` `21f17ee6f`,
   expected SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`).
2. Standard `ab gen` corpora: `text`, `records`, `random`, `pattern`, `onebyte`, `runs`.
3. PR-pinned corpora (read read-only from PR git objects): `pattern-gen` (`pr/4250`), `runs4k`
   (`pr/4252`), `short63` (`pr/4252`).
4. Tiny-stream corpus: `joined600` (20,000 concatenated streams of 600 repeated bytes).
5. Composition-specific corpora (deterministic generator in `make_corpora.py`):
   - `onebyte-x8`: 8 concatenated `onebyte` streams (160,000,000 bytes out; forces multi-worker
     `ComposedStream` across deferred blocks).
   - `mixed-text-runs`: interleaved `text`, `runs4k`, `onebyte`, and `joined600` streams.
   - `mixed-intrablock`: blocks mixing literal text and long runs (`>= 1/64` and `< 1/64` density).

## Pairing & Decision Rule

- 12 paired interleaved rounds per cell (order rotated and reversed on alternating rounds so each
  arm occupies positions equally).
- Record wall time, user+sys CPU time, child `ru_maxrss` (KiB), and output `FastHash` (64-bit
  multiply-rotate streaming hash, matching `examples/ab.rs`) on every timed run; full SHA-256 is
  used for corpus manifest pinning and untimed `dump` parity checks.
- Any output hash mismatch aborts and fails immediately.
- Compute paired log-ratio geometric mean and 95% Student-t CI (`n = 12`, `t = 2.201`).
- Note: `pattern.bz2` and `pattern-gen.bz2` are byte-identical (`322d378980...`), so only `pattern`
  is timed (no double-counting).
- **Success criterion for composition:** `both-compact` must (a) match `0.5.43` byte-for-byte and
  error-for-error on all valid and malformed inputs, (b) recover `#4252`'s wall and peak-RSS
  improvements on far-expanding and mixed streams at 4T/10T (where `both-naive` loses them), (c)
  retain `#4250`'s gains on `wikidata`, `text`, `pattern`, `pattern-gen`, and `joined600` with no
  regression beyond noise, and (d) pass an independent cold adversarial review.

## Time Budget

- Start: `2027-01-02T14:30:41Z`
- 60-minute reassessment: `2027-01-02T15:30:41Z`
- 90-minute hard stop: `2027-01-02T16:00:41Z`
