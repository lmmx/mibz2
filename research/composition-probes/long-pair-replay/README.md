# Replaying LONG pairs with short gaps

**STOP** on the safe page scanner and pair cache in [replay.rs](replay.rs).
The pair opportunities are real. The paid implementation lost eight of
nine fresh Wikidata ×4 comparisons. No i9 request or decoder change.

## How much could a hit replace?

The [frozen screen](PLAN.md) at 659fa4a01 uses the actual Open/BM8
Program on b48edda38. The [observer](observe.rs) undoes dictionary
edits for counting only, using the row-specific originals already in
`revert`. It transduces the original words in page order, verifies each
against the edited spelling, rejects a dangling quartet, checks the
output and compares a replay CRC with the production register. Only
unedited words and gaps qualify. The 233 captured blocks cover
209,691,304 of 209,700,196 final bytes. The remaining blocks get no credit.

| Unedited LONG length | Visits | After first sighting of code in block |
|---|---:|---:|
| 17–32 | 465,938 | 448,423 |
| 33–64 | 580,219 | 562,154 |
| 65–128 | 262,433 | 249,928 |
| 129–256 | 243,377 | 233,699 |
| 257+ | 151,851 | 145,500 |

Of 1,708,133 original LONG visits, 707 entered fresh, 1,614,368 after
one identical literal, 87,447 after two, 5,611 after three and none at
a pending count. The tuple key need not assume the same state. Only
1,413,569 of 1,639,704 repeated unedited visits also repeated the
full (code, incoming letter, run length) key. The existing interval
pass already establishes which occurrences are unedited. We continue
to pay for that pass and all its checks. Edited codes occupy a suffix
and are excluded by the original dictionary length.

Among consecutive unedited LONGs, 526,916 have no output gap,
478,129 have 1–16 bytes between them, 604,781 have 17–63, and 93,759
have more. 112,530 cross a page and 6,058 cross a CRC tile. A page
has at most 256 codes. A CRC tile closes on the first page boundary
after reaching 32 KiB or at block end. Pairs stay within a page and
contain at most two unedited short codes between the LONGs.

| Per ×1 copy | Adjacent | One short | Two shorts | Output bytes |
|---|---:|---:|---:|---:|
| Free repeats, overlaps allowed | 483,908 | 124,584 | 52,481 | 139,605,089 |
| Non-overlapping simulated hits | 365,545 | 83,942 | 31,676 | 106,502,159 |

The free, overlapping ceiling is 5.725% of the historical 143.6 ms
fresh ×4 call under the model's uniform prices and ten-way scaling.
The model then charges the 1,024-entry cache. Its 583,423 probes
produce 102,260 builds covering 20,562,599 bytes. Ordinary CRC work
breaks into 462,451 spans from 6,291 tiles. At least 169,697 of the
spans are shorter than 64 bytes. [Raw counts](pairs.tsv) and
[prices](price.py) give the following conditional estimates.

| Fresh ×4 whole-call share | First 117 | Last 116 | All |
|---|---:|---:|---:|
| Free repeats | 5.705% | 5.744% | 5.725% |
| Simulated hits before charges | 4.262% | 4.232% | 4.247% |
| After model charges | 2.289% | 2.174% | 2.232% |

Both splits cleared 1%, contrary to prediction. The remaining margin
above 1% amounts to just 4.42 core-ms per copy, or 0.166 ns per code
if the extra scan touches all 26,567,581 codes. A successful method
has little budget to rediscover boundaries.

## Paid whole calls

[Registration](PAID.md) at 61ab79400, implementation and raw readings
at 2ef0e3e2e. Same release binary and kernels. On a miss the paid loop
spells the entire pair immediately, so a later source is always
committed, and the second LONG cannot start another pair. This differs
from the simulation, which skips both only on a hit. The simulation
counts above are predictions, not counters from the timed binary.

An exact key includes code count and all 16-bit codes. A collision
replaces the entry. A match copies an in-bounds slice of the already
committed prefix. For zero-seeded residue Z and length n the register
becomes `shift(sum, n) XOR Z` by linearity, with the original all-ones
initial state and final complement. The nibble table advances eight
bits per byte modulo 0x04c11db7, in steps of at most 1,024 bytes.
At each hit, fold the outstanding ordinary span first. Remaining
ordinary spans close at the same tiles and block end. Every miss
pays the extra fold to build Z. Both arms retain the original capture
and refusal paths including all 2n caps. The candidate uses a 24,576-byte
stack table per active worker plus 524,800 shared static bytes and a
machine word per Program for the pre-edit dictionary size. That field
and the switch are common harness overhead in this one-binary test.

| Fresh ×4, four workers | Result |
|---|---:|
| Median control | 891.10 ms |
| Median replay | 1,064.94 ms |
| Median paired replay / control | 1.2030 |
| Paired range | 0.9281–1.7800 |
| Replay faster | 1/9 |

Both tests failed (required ≤0.99 and ≥7/9). This noisy local Xeon
Platinum 8573C VM had a four-CPU quota. The harness pins CPUs 0–3 and
forces the direct route since public dispatch can decline under quota.
It measures from direct entry through freshly allocated, verified
output, retaining construction, lookup, copying and all settlement.
Comparisons to Python bz2 happen outside timing on every result.
No stage attribution or i9 effect follows. The implementation pays a
second code inspection and cuts the bulk CRC into small spans. An
alternative should show how it removes both costs before another trial.

[Disassembly](disassembly.txt) shows both loops calling the same
`spell_program_page` at 113fe0 (AVX2 leaf b5b80) and the same
`clmul_update` at b74a0 and short `update` at b6b30. Replay alone
has the multiplicative hash at 111d7b and the shift table at 111dc1.
All 838,800,784 output bytes agreed on both arms, including every
timed call. Five flips and four truncations gave identical error
diagnostics after fallback. The unchanged placement tests passed 25/25.
There is no new unsafe code.

## Reproduction

Run from the repository root on x86-64 Linux with Rust 1.99.1, lbzip2,
Python and GNU objdump. The scripts unpack the base under target.
Use the existing readings to reproduce the verdict without retiming.

```sh
d=research/composition-probes/long-pair-replay
bash bench/corpus.sh
CARGO_PROFILE_RELEASE_LTO=false python3 "$d/run.py" > target/pair.tsv
cmp target/pair.tsv "$d/pairs.tsv"
python3 "$d/price.py"
cargo test --locked --lib placed::contiguous
python3 "$d/paid.py" build
python3 "$d/audit.py" > target/disassembly.txt
python3 "$d/judge.py"
```

The original measurement command after auditing was
`python3 "$d/paid.py" time > target/times.tsv`. [times.tsv](times.tsv)
contains round, control ns, replay ns. Round zero is excluded. The
first census build lacked Cargo's test source files and was repaired
before any readings. The disassembly selector was adjusted for
objdump's angle brackets before timing.
