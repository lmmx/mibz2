# hot-loop-chain-pass1: critical-path screen of Open's construction pass 1

Claim `hot-loop-chain-pass1`, 19 December 2026. Research only: no `src/` change. Write-up:
[docs/journal/2026-12-19-hot-loop-chain-pass1.md](../../../docs/journal/2026-12-19-hot-loop-chain-pass1.md).
Result: zero keepers. The shipped thin-run loop is issue-bound with none of the elimination
step's hazards, and the best of ten exact variants misses the frozen bar in one build.

Pin: master `a3dff72abe`. Corpus: `corpora/wikidata.bz2` (SHA-256 82f65ace…, built with
`bench/wikidata.py build`, which needs `lbzip2`). VM: 4-vCPU Intel Xeon @ 2.30 GHz, `rustc
1.99.1`, `llvm-mca 18.1.3`, every timing pinned with `taskset -c 2`.

| Path | What it is |
|---|---|
| [`FROZEN.md`](FROZEN.md) | Question, exactness contract, timing protocol and keep rule, written before any variant was timed |
| [`dump.patch`](dump.patch), [`p1dump.rs`](p1dump.rs) | Throwaway hook (never pushed into `src/`) that appends every slot8 pass-1 input (`n, p, cap, out.len(), avx2, records`) to `$P1_DUMP`; the driver decodes one file |
| [`p1-screen/src/verbatim.rs`](p1-screen/src/verbatim.rs) | Verbatim copy of `construct_first_slot8`, `process_chunk_slot8(_avx2)`, `take_thick`, `StripState`, `Slot8`/`OutQMeta`/`push_slow` (mechanical path and visibility edits only); its `<true, true>` kernel compiles to the same instructions as the shipped binary |
| [`p1-screen/src/variants.rs`](p1-screen/src/variants.rs) | Arms `C` (control), `V1` `TBL`, `V2` `TBL+BYT`, `V3` `INL`, `V4` `TBL+BYT+INL`, `V6` `+UN2`, `V11` `INL+DLT`, `V12` `TBL+BYT+INL+DLT`, `V13` `DLT`, `V14` `PTR` (`INL+DLT`, register-only signature), `V16` `PTR+TBL`; pilot-only `V5`, `V15`, diagnostic `D16`; hint arms `V7`–`V10` compile identically to `V3`/`V4` |
| [`p1-screen/src/main.rs`](p1-screen/src/main.rs) | Loader, exactness check of every arm against `A` (all pass-1 state and every `out` byte; zeroed and dirty buffers; fresh and warm scratch), interleaved rotated timing |
| [`mca/`](mca/) | The compiled thin paths of `A` and `V14` as `llvm-mca` input |
| [`record_stats.py`](record_stats.py), [`results/record-stats.txt`](results/record-stats.txt) | Record census: thin width histogram, thick share, `take_thick` calls, same-byte recurrence distance |
| [`results/llvm-mca-*.txt`](results/) | `llvm-mca -mcpu=skylake -iterations=100 -bottleneck-analysis`, `-noalias=true` and `false` |
| [`results/screen-default.txt`](results/screen-default.txt), [`results/screen-jcc32.txt`](results/screen-jcc32.txt) | The frozen 15-round screens; `screen-env.txt` the environment |
| [`results/spill-audit-*.txt`](results/), [`results/thin-audit-*.txt`](results/) | Static instructions, frame, `rsp` references, calls and `vzeroupper` per kernel; `rsp` references on the thin path |

## Reproduce

```sh
python3 bench/wikidata.py build bench/wikidata.json WINDOWS target/release/examples/windows corpora/wikidata.bz2
git worktree add --detach /tmp/wt a3dff72abe && git -C /tmp/wt apply $PWD/research/explorations/hot-loop-chain-pass1/dump.patch
cp research/explorations/hot-loop-chain-pass1/p1dump.rs /tmp/wt/examples/
(cd /tmp/wt && cargo build --release --example p1dump && P1_DUMP=/tmp/wiki.p1 ./target/release/examples/p1dump $OLDPWD/corpora/wikidata.bz2)
cd research/explorations/hot-loop-chain-pass1/p1-screen
cargo build --release && taskset -c 2 ./target/release/p1-screen /tmp/wiki.p1 15 A,C,V1,V2,V3,V4,V6,V11,V12,V13,V14,V16
CARGO_TARGET_DIR=target-jcc RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --release &&
  taskset -c 2 ./target-jcc/release/p1-screen /tmp/wiki.p1 15 A,C,V1,V2,V3,V4,V6,V11,V12,V13,V14,V16
cd .. && ./spill_audit.sh p1-screen/target/release/p1-screen && ./thin_audit.sh p1-screen/target/release/p1-screen
```

The dump (32.7 MB) is not committed; it is reproducible from the pin.
