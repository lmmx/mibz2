# MTF/RLE2 front critical-path screen (`runs::front_avx2_u8`)

Claim `hot-loop-chain-mtf-front` (research only; no `src/` change). Write-up:
[docs/journal/2026-12-19-hot-loop-chain-mtf-front.md](../../../docs/journal/2026-12-19-hot-loop-chain-mtf-front.md).
Rule frozen in [PLAN.md](PLAN.md) at `e0892a96` before any timing (addenda at `6218ec48` and
the V1f commit, each before that arm's timing).

**Verdict: zero keepers.** Ten exact arms of eight mechanisms; none beats the verbatim copy on
this host. The audit finds no spill, partial store-forwarding stall or reloaded loop state on
the hot path.

## Contents

| Path | What it is |
|---|---|
| `dump.rs` | appended to the crate root at the pin: dumps every records-route, pos256-free block (the blocks `front_compact` hands to `front_avx2_u8`) |
| `extract.sh` | regenerates `front-screen/src/a.rs` (arm A) verbatim from `src/runs.rs` at the pin |
| `gen_variants.py` | generates `src/v.rs`: A as `front::<F>`, each change under a const flag (V1, V1f, V2, V3, V3b, V4 and the diagnostic flags) |
| `gen_v5.py` | generates `src/v5.rs` / `src/v5w.rs`: A with only its literal walk replaced |
| `front-screen/` | the harness: `census`, `check` (exact against A from a dirty scratch), `fuzz` (synthetic blocks, refusals included), `time` (paired, rotated), `diag` (attribution arms, not exact) |
| `audit.sh`, `hotpath.py` | spill audit of every distinct arm body; the straight-line hot path as `llvm-mca` input |
| `results/census-*.txt` | literal ranks, word crossings, run lengths, gaps |
| `results/time-*.txt` | raw rounds and paired medians, both builds, both corpora |
| `results/diag-default-*.txt` | the attribution diagnostics |
| `results/spill-audit-*.tsv`, `results/asm-*/` | static audit and disassembly per distinct arm body, both builds |
| `results/mca/` | hot paths, `llvm-mca` outputs (Skylake, `-noalias` true and false; Alder Lake) and `summary.tsv` |

## Reproduce

```sh
# corpora: corpora/wikidata.bz2 (bench/wikidata.py build, SHA-256 82f65ace...) and
# corpora/gen/text.bz2 (examples/ab gen DIR 16, SHA-256 2329ab0e...)
pin=a3dff72abe127c436fc76ea98800d30b4261ccb4; d=$(mktemp -d)
git archive $pin src | tar -xC $d && cat dump.rs >> $d/src/lib.rs
rustc --edition 2021 -Copt-level=3 -Ccodegen-units=1 --cfg 'feature="out-scratch-flat"' -A warnings $d/src/lib.rs -o $d/dumper
$d/dumper ../../../corpora/wikidata.bz2 /tmp/wikidata.dump   # 383 blocks, SHA-256 4eda6014...
$d/dumper ../../../corpora/gen/text.bz2 /tmp/text.dump        # 52 blocks, SHA-256 0bb87658...
./extract.sh && python3 gen_variants.py && python3 gen_v5.py 16 v5 && python3 gen_v5.py 64 v5w
cd front-screen && cargo build --release &&
  CARGO_TARGET_DIR=target-jcc RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --release
./target/release/front-screen fuzz 1 V0,V1,V1f,V3,V3b,V4,V13,V1234,V5,V5w 3000
taskset -c 2 ./target/release/front-screen time /tmp/wikidata.dump 15 A2,V0,V1,V2,V3,V3b,V4,V12,V13,V123,V1234
taskset -c 2 ./target/release/front-screen diag /tmp/wikidata.dump 15 Dnocnt,Dnorec,Dnorec_nocnt,Dnomove,Dnomove_norec_nocnt,Dp1only
```

Host: 4-vCPU Intel Xeon @ 2.30 GHz (family 6 model 207, Emerald Rapids: Golden Cove-class
cores, about 3.0 GHz sustained), rustc 1.99.1, llvm-mca 18.1.3. Not the i9's Skylake core;
`llvm-mca -mcpu=skylake` carries the i9 reading and is a model, not a measurement.
