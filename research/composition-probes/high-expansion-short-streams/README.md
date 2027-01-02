# High-Expansion and Short-Stream Investigation

Diagnostic separation, pricing, implementation, and matched-layout A/B validation
starting from published `mibz2 0.5.42` (`origin/master` commit `f08bbb9ce5a356815563b69ca782af39efb44417`,
zero diff vs tag `v0.5.42` in `src/`, `Cargo.toml`, `Cargo.lock`).

## Scope and Exclusions

- No named-file triggers: the structural gate is `expanded_len > raw_len.saturating_mul(2) && expanded_len >= 256 KiB` (`src/rle.rs::is_high_expansion`), and the single-block fast path checks stream bit length and EOF (`src/lib.rs::decode_single_block_if_exact`).
- Does not repeat StreamPool v1/v2 (`#4218`, `#4229`).
- Does not modify `#4233`'s chunk index (`src/stream_composed.rs`).
- Does not overlap C4 whole-output optimization (`src/placed/contiguous.rs`, `src/open/out_tail_tour*`).
- Does not modify `bench/workstation-queue.txt` or submit an unreviewed i9 run.

## Environment

- CPU: Intel(R) Xeon(R) CPU @ 2.00GHz (4 vCPUs, 1 thread/core, AVX2, BMI1, SSE4.1, PCLMULQDQ)
- Rust: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`
- Competitors: pinned `bench/alternatives` (`pbz2 0.2.0`, `bz2ngrs 6a92590`)

## Files

- `PRICING.md` — pre-implementation cost breakdown and benefit pricing.
- `diag/` — standalone stage-breakdown diagnostic crate (no `target/` committed).
- `diag-baseline.txt` — intrinsic decode vs RLE1 expansion, CRC, and run-merge rates across 14 corpora.
- `baseline-stream.jsonl`, `baseline-whole.jsonl` — matched-contract stock `0.5.42` vs `pbz2` / `bz2ngrs`.
- `ab-stream-D.jsonl`, `ab-stream-J.jsonl` — 6-round paired A/B (default `D` and `JCC32` layouts), `mibz2` streaming, `T=1,2,4`.
- `ab-whole-D.jsonl`, `ab-whole-J.jsonl` — 6-round paired A/B (`D` and `JCC32`), `mibz2-whole` (`T=1,2,4`) + `mibz2-oneshot` (`T=1`).
- `ab-lent-D.jsonl` — 6-round paired A/B (`D`), `mibz2-mem-lent` (`T=1,4`) on 4 corpora.
- `cand-vs-alts-stream.jsonl`, `cand-vs-alts-whole.jsonl` — 5-round matched-contract candidate vs `pbz2` and `bz2ngrs`.
- `analyze.py` — hash-parity validator and paired geometric-mean / Student-t 95% CI analyzer.
- `analysis.md` — generated full tables from `analyze.py`.
- `RESULTS.md` — executive summary, mechanisms, before/after tables, verification record, and handoff notes.

## Reproduction

```bash
# 1. Build stock 0.5.42 (D and JCC32), candidate (D and JCC32), and alternatives
cargo build --release --example ab
cp target/release/examples/ab /tmp/ab-cand-D

RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
  cargo build --release --example ab --target-dir /tmp/target-cand-J
cp /tmp/target-cand-J/release/examples/ab /tmp/ab-cand-J
rm -rf /tmp/target-cand-J

git worktree add --detach /tmp/wt-stock origin/master
cargo build --manifest-path /tmp/wt-stock/Cargo.toml --release --example ab --target-dir /tmp/target-stock-D
cp /tmp/target-stock-D/release/examples/ab /tmp/ab-stock-D
RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
  cargo build --manifest-path /tmp/wt-stock/Cargo.toml --release --example ab --target-dir /tmp/target-stock-J
cp /tmp/target-stock-J/release/examples/ab /tmp/ab-stock-J
git worktree remove --force /tmp/wt-stock
rm -rf /tmp/target-stock-D /tmp/target-stock-J

# 2. Generate corpora into /tmp/mibz2-high-exp-corpora (scale 4 + wikidata + varied high-exp/short)
/tmp/ab-stock-D gen /tmp/mibz2-high-exp-corpora 4

# 3. Re-run analysis on recorded JSONL evidence
python3 research/composition-probes/high-expansion-short-streams/analyze.py \
  research/composition-probes/high-expansion-short-streams
```

All benchmark runs used `AB_SAMPLE_MS=0`, `--settle 0 --spread --pin 1`, and strict output byte-length + hash equality enforced by `analyze.py`.
