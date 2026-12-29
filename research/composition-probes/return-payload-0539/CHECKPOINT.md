# Halted checkpoint and physical qualification boundary

Owner requested a halt at the next safe boundary on 29 December 2026
at 12:28 UTC. **No further candidate, no automatic resumption, no
hardware dispatch.** The comparison record is on
`research/return-payload-0539`. The code, cost and differential-test
pin is `92304ec5b1abfefa0ca37649cc2d13a2172eb1e4`. Subsequent commits
only preserve the readback, final stock accounting and handoff.
The [ledger](README.md) covers 28 of 32 constructor designs or matched
controls and 2 of 12 paid variants. Unspent capacity is not authority
to restart. No PR, merge, ready signal, adoption request, dispatch or
production-tree edit was made. No hold should be inherited.

## Disposition

**No-go for physical qualification.** The rule in [FREEZE.md](FREEZE.md)
requires a constructor product that survives a complete paid path,
parity and a whole-call signal. This branch establishes no positive
incremental milliseconds against the independently measured frame
control. The 8 ms substantial threshold and the 3% component screen
are unmet. Do not promote a cache-model result. The prior FRAMES
result stands on its own. C3 may answer a stock-only counterfactual
but cannot displace FRAMES. J1's nominal 2 MiB benefit reverses sign
at a second shared interleaving. F1 alone falls short of the size gate.
The final repeat census is only an upper opportunity at known output.

## Exact resumption point

Only on an explicit new instruction, refresh frontier state, reacquire
the investigation under decoder-composition and verify ownership.
The investigation slug is `return-payload-0539`, mechanisms
`open-return-payload-elision` and `open-phrase-interval-fold`. Inspect
the current master and the disposition of frame production #4163 and
the fused-Huffman work first. Do not change the pinned historic control.
Time, effort and deadlines need a fresh authorization after this halt.

The next **unfinished check** is the independent data-line accounting
for FRAMES, F1 and J1, following the completed stock capture. It is a
falsification exercise on existing designs only. The two whole-process
W10 Callgrind comparisons are complete, and their negative gates stand.
There is no pending machine job. The committed aggregate receipts and
hashes identify each completed measurement. Cache-stream binaries are
scratch data. Regenerate if absent, as the interleaving can vary.

A clean replay uses Rust 1.99.1, Python 3.11 or later with tarfile
data filters, Valgrind 3.24.0, zstd, bzip2, lbzip2, git, binutils and
taskset. The VM was an AMD EPYC 9V74 with affinity 0–4, four CPU
quota, 16 GiB. The API pricing driver forces a direct worker budget,
then checks fallback. Public routing may select a different path on
a VM. All source staging is in a fresh external W directory. No Git
checkout of a staged source is required.

| Dependency | Pin |
|---|---|
| 0.5.39 source | cb1d3f1beb1ce35c269798c526f4488a40e6f488 |
| Original windows | 21f17ee6f953542e4b5af5fb3642739f47c90245 on bench-data |
| Frame control | 87e6831d0f19cb8771e967ea0bfe27c31a081326 from #4161 |
| Frame control parent | b1ae85b5fc506e857441ca9871f6a59bf9b482ae, identical src to baseline |
| Frame patch SHA-256 | 4ae19c92404f8d9482bccdd4dfe3ec8951e728dab002517f3fca83657ec06fbe |
| Read-only evidence | e3e93784672f5234794cb7d0ad46a052e741d4a8 |
| Archived frame bundle SHA-256 | 3442e3f0cab9a1ebb645b56423564832981d0b36530458efc86c3859e90db29f |
| Compatibility checks only | b1dc417de5fd1eb0350bc30f8fabdf68209d9e20 from #4163 |

On resumption, fetch missing objects from their named remote refs or
pinned commits. From the repo root at the research checkpoint, use
a new scratch directory for reconstructed receipts. The following
replays **existing** controls on the VM. It requests no hardware.

```bash
D=research/composition-probes/return-payload-0539
export W=$(mktemp -d)
git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows/wikidata-20261019 | tar x -C "$W"
cargo build --locked --release --example windows
python3 bench/wikidata.py build bench/wikidata.json "$W/windows/wikidata-20261019" target/release/examples/windows "$W/wiki.bz2"
python3 "$D/prepare.py" "$W"
python3 "$D/frame_control.py"
python3 "$D/shared_price.py" "$D/raw"
python3 "$D/c_shared_price.py" "$D/raw"
rustc --edition 2021 -O "$D/lines.rs" -o "$W/lines"
rustc --edition 2021 -O "$D/replay_lines.rs" -o "$W/replay-lines"
python3 "$D/line_check.py" "$W"
python3 "$D/cache_check.py" "$W"
bash "$D/line_run.sh" "$W" stock fr f1 fj1
python3 "$D/line_price.py" "$W" "$W" stock fr f1 fj1
```

If resuming in a scratch directory with the checked stock trace and
receipt trio already present, omit stock from line_run.sh. Use copies of
receipts outside raw. Confirm stream hash and count before comparing.
The full chronological [replay script](replay.sh) starts instead in
a clean scratch directory containing only the verified wiki.bz2 and
requires dependencies cached for offline tests. It includes steps that
were frozen but remain incomplete on this halt, particularly the
other line captures. Refer to JOURNAL.md for failed setup versions
and their superseding commits. No raw record may be silently replaced.

## What would have to be frozen before any future physical run

This is a negative handoff, **not a registration**. No code here
makes tooling or hardware eligible. A successor would need all of
the following under a new approved investigation.

1. A single exact source hash including any compatibility fixes, same
   run stock and exact FRAMES controls, and an independent reviewer
   of safety, admission, measurement, and the exact head. The checks
   here are independent software and mathematical checks by the author,
   with no separate human sign-off. Keep inherited B5 and any required
   C6 review. The isolated J1 minimal-feature failure precludes treating
   its measured tree as a candidate.
2. A locked prediction, effects and stopping rules before opening the
   odd six windows, h06 or ordinary ×4. Maintain fresh contiguous
   ownership, one call per process, no copy or prior dictionary between
   repeated streams. Check every byte against the two reference
   decoders, block and stream CRCs, malformed inputs and fallback.
   Exact sources and [input digests](raw/inputs.txt) are pinned.
3. Paired public decode_parallel at ten actual workers on 838,800,784
   bytes, default and jcc32 builds, matched randomized order, no
   warm-reuse substitution. Compare separately to concurrent FRAMES
   and stock. Record time, instructions, faults, peak RSS, physical
   reads and writes and paired uncertainty. Preserve ×1, h06, text,
   random, records, runs, pattern and onebyte guards. The earlier
   records ratio 1.0127 was near 1.015. Do not spend that margin twice.
4. Document the exact gate, runner, independent score validation,
   guard thresholds and spend before registration. A missing control,
   fallback mismatch, learner/holdout leak or missing measurement means
   no qualification. Require independent approval, exact-head readiness
   and separate registered authority before any hardware action.

The final [stock receipt](raw/lines-stock.txt) was completed and
[reduced](raw/lines-stock-price.txt) through the frozen models. For a
restart with the same intermediate, the local scratch name was
`/workspace/scratch/lines-stock.zst`. Check its **decompressed**
[SHA-256](raw/lines-stock.sha256) and use command
`python3 "$D/line_price.py" - "$D/raw" stock` for the archived
aggregate alone. If using the other three traces in a fresh output
directory, copy the completed stock CSV to that directory and use
the scorer's dash mode on all four after reducing the new three. Never
run a replay into the archive. [SHA256SUMS](SHA256SUMS) covers every
raw receipt, including the setup failures.
