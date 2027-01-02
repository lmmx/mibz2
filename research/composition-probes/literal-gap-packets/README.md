# Literal gap packets: one dispatch per word instead of one per code (STOP)

The tour visits 26.57 M codes on the 233 Open Wikidata blocks. 81.6% of them spell one byte. The shipped
kernel dispatches on every code. Here the chase also records where the non-literal words are, as it writes
the tape, so the spell can emit a word and all the literals after it in one step. Both forms decode
correctly and make the spell 13-21% cheaper. Neither pays for its own construction in a whole decode.

| arm | where the gap lives | spell | chase + spell | verdict |
|---|---|---:|---:|---|
| `O` | supplied free | 0.79-0.81 | n/a | passes gate 1 (at most 0.90) |
| `C` | a `u8` position stream beside each page | 0.79-0.81 | 0.954-0.964 spelled at once; 1.06-1.10 after 8 blocks | passes gate 2 as registered, fails gate 3 |
| `E` | the top four bits of the stop's own code | 0.83-0.87 | 0.988-1.005 at once; 0.978-0.983 after 8 blocks | fails gate 2 (at most 0.97) |

Whole decode with `C` through the direct route: 4 workers **1.029 [1.003, 1.045]** and, with 32-byte branch
alignment, **1.021 [1.006, 1.041]**; 1 worker 1.004 and 1.015, both consistent with no change. `E` was not
run whole, because gate 2 stops it. Rules, amendments and predictions are in [REGISTER.md](REGISTER.md);
every run, including the discarded ones, is in [results.txt](results.txt).

## What it teaches

1. **The literal dispatch really is removable.** Stops are 21% of codes, and spelling per stop has no
   literal/word branch, no mask loop and no scan. That is where LLP16 (a serial compare-movemask-tzcnt
   cursor), SWAR4 (a near 50/50 branch) and P3-P5 (mask loops) lost.
2. **The information costs about half of what it saves, even warm.** Classifying a flush adds 6% to the chase
   and writing the positions another 10%: about 4 ms against 7 ms saved.
3. **A side stream loses once the tape is cold.** The direct route spells a block after others were decoded.
   Chasing eight blocks first turns `C` from a gain into a 6-10% loss, while `E`, which adds no memory, keeps
   its small gain. This matches the 4-worker loss: 8 ms more user CPU with only about 600 more page faults. The
   link is an inference; no cache counters were read.
4. **A chase or spell probe that spells straight after the chase flatters extra tape.** Use the `k` argument.

## Why there is no fourth variant

`E`'s net saving with cold tapes is 2.9-3.8 ms of about 416 ms CPU a decode, 0.7-0.9%, already under
gate 3's 1%. With the same spell and a *free* producer it would be about 9 ms, 2.2%. The registered byte lane
(`L`) would shrink the tape by about a quarter but adds a compress step to the producer, which is the part
that is already too dear. A cheaper route would need the literal/word class before the chase, not a better
encoding after it.

## Corrections and limits

- The first paid runs copied the 8-lane chase; the default build runs the 12-lane constant-shift one. Those
  ratios (1.08-1.11) are void and kept only in `results.txt`.
- `C`'s gate 2 pass is fragile: in the three-arm harness, which keeps more tapes in cache, the same
  comparison gave 0.994 and 0.984.
- Gate 3 used the direct route's own entry; `decode_parallel` does not admit that route on 4 vCPUs. 232 of
  233 blocks took packets, not the 233 the amendment asked for: one block's row index is not 17 or 18 bits.
- One corpus, one VM with 2 MB of L2 a core. The i9 has 256 KB, where tapes are colder; not measured there.
- The probe's unsafe code is research only and had no B5 review. Its guards were byte-exact output on every
  Open block with a filled canary past the end, not malformed input.

## Reproduce

```sh
bash bench/corpus.sh                                   # needs lbzip2
git archive 89bf5174 | tar -x -C "$WT"                 # an empty scratch directory
D=$PWD/research/composition-probes/literal-gap-packets
(cd "$WT" && patch -p1 < $D/hooks.patch)
cp $D/lgp.rs "$WT/src/open/out_tail_tour/"; cp $D/lgp_*.rs "$WT/examples/"
cp research/explorations/long-visit-residual/lv_capture.rs "$WT/examples/"
cd "$WT" && cargo build --release --example lgp_probe --example lgp_whole --example lv_capture
LGP_DUMP=lgp.dump target/release/examples/lv_capture $OLDPWD/corpora/wikidata.bz2
taskset -c 2 target/release/examples/lgp_probe lgp.dump 15 ablate   # or 1, or 8
target/release/examples/lgp_whole $OLDPWD/corpora/wikidata.bz2 4 40 2   # last argument: 2 = C, 4 = E
```

The 32-byte-aligned build adds `RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries"`.
