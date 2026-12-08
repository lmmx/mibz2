# Fused Segmented post-walk: rebase and local re-price after #1703 (exploratory)

*2 December 2026, claim `segmented-fused-postwalk-powered`. Exploratory pricing only: not evidence for adoption, not a registered run, and not to be reused as the claim's primary data.*

## Rebase

df4f0bbd's commit diff (`src/bwt.rs`, `src/rle.rs`, `src/lib.rs`) applies onto master `b7f148af` with offsets only in `src/rle.rs`. The rebased tree is `origin/build/segmented-fused-postwalk-powered` at `36539bf22bf57c0ca323f2a0eab2825ef946a40b`. Locally on it: `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings` (default, and `trace,moonshot,ideal-parts`); `cargo test --release`, 312 passed, 0 failed. Miri, fuzz-smoke, the 21-cell libbzip2 parity sweep and the independent B5 review have **not** been run on this head.

## Why re-price

The 30 November consolidation asked whether #1703's raw-AVX2 `unrle` left any 1T gain for fusion. At 1T, `decode_block` → `finish` still materialises `s.ll` and runs a second full-block CRC pass; the fused path streams RLE1 out of a 4 KiB reversal buffer and computes the CRC while the bytes are L2-hot.

## Run

Cloud VM: Intel Xeon @ 2.10 GHz, 4 cores, 1 thread per core, 48 KiB L1d and 2 MiB L2 per core. Harness `examples/ab.rs` built at each tree (`ab-cand` from the rebased head, sha256 prefix `d977bea5c5ffb8d2`; `ab-base` from `b7f148af`, `5c47d9ae5d204975`), arms `mibz2,mibz2@ab-base`, threads 1, 2 and 4 (1T pinned to CPU 1), 12 interleaved rounds, settle 0.5 s. Corpora from `ab gen DIR 4` (text.bz2 sha256 prefix `dfdb0c7c4c1fc17e`, runs `af3be4d130faf312`, random `10d444e6204289af`). Raw records: `reprice.jsonl.gz`; analysis: `pair.py` (paired log-ratio mean, t-interval with t = 2.2).

    random   1T n=12 wall ratio 1.0068 t-CI [0.9216,1.0999] base_med 0.1513 hash_eq {True}
    random   2T n=12 wall ratio 0.9314 t-CI [0.8659,1.0019] base_med 0.0741 hash_eq {True}
    random   4T n=12 wall ratio 1.0252 t-CI [0.9026,1.1644] base_med 0.0556 hash_eq {True}
    runs     1T n=12 wall ratio 0.9482 t-CI [0.8974,1.0018] base_med 0.0140 hash_eq {True}
    runs     2T n=12 wall ratio 0.8164 t-CI [0.7190,0.9271] base_med 0.0186 hash_eq {True}
    runs     4T n=12 wall ratio 0.7895 t-CI [0.7077,0.8808] base_med 0.0190 hash_eq {True}
    text     1T n=12 wall ratio 0.9227 t-CI [0.8411,1.0122] base_med 0.0882 hash_eq {True}
    text     2T n=12 wall ratio 0.9285 t-CI [0.8700,0.9910] base_med 0.0466 hash_eq {True}
    text     4T n=12 wall ratio 0.8151 t-CI [0.7396,0.8984] base_med 0.0462 hash_eq {True}

Output hashes match base on every pair. Peak RSS: text 1T 0.956x [0.951, 0.961]; other cells within ±2.5%.

## Reading

- The 1T residual has not disappeared after #1703. Text 1T is about −8% here (point estimate), larger than the −3.7..−4.4% that three pre-#1703 CI runs measured; the interval is wide, and the machine differs.
- The multi-thread text gain (`decode_owned` → `unrle_in_place`, untouched by #1703) is visible: 2T −7%, 4T −18%. runs is −5..−21%. random, where the fused path is not taken (Column), is neutral within noise.
- Text 1T noise on this VM is large: the standard deviation of the paired log ratio is 0.146 for an 88 ms decode. The 95% half-width is then about 2.9% at 100 rounds, 2.0% at 200 and 1.7% at 300. A primary text 1T instrument with an interval narrower than 4% needs about 200 paired rounds on this class of machine. CI's bench, at 10 rounds, cannot give that.

## Proposed instrument (not frozen)

For the taker to freeze before data, on the head that is actually rebased then: a dedicated whole-decoder paired run of text 1T alone, `ab run --threads 1 --rounds 200` with three arms (candidate, base, and an identical copy of base as an A/A control), with the A/A interval required to contain 1.000 for the run to count. Pass on text 1T if the candidate/base 95% interval lies wholly below 1.000. Alongside it, the PR's ordinary CI bench, judged on the claim's other clauses: no wikidata or text cell slower beyond noise, the secondary bar and the RSS clause. This is a better instrument rather than a retry of run 46111341668 because it fixes the one thing that failed, precision, with a stated power: at sd 0.146, a −4% effect gives z ≈ 3.9 at 200 rounds.
