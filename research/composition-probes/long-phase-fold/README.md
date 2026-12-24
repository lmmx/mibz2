# Folding repeated LONG interiors in place

The [protocol](PROTOCOL.md) was frozen in e3a36880e. [First census](core.tsv)
at 24a518036, [whole-call ceiling](ceiling.txt). **STOP** under the frozen
1% rule. No timing, paid implementation or i9 run.

## Post-STOP cost audit

Keep the counts and rule unchanged. For a bounded tag-lookup charge, replay
the same input once with a shadow table, check every original column against
the first census. Use 4,096 slots, 32-bit tags (16-bit code and six phase
bits), high 12 bits of a golden-ratio multiplication, linear probing.
Report probe counts and peaks. A miss after 32 probes would use the normal
route. Check whether that cap binds. Price the fully populated layout, hits
included, only as sensitivity. Give a free-overhead sensitivity too.
Count literal table-tail bytes and zero-gap cuts. This audit cannot reverse
the original verdict.

## Where reuse disappears

Of the 870,331 unedited LONG visits in the 116 held-out blocks, 836,814
reuse an earlier code (79,988,613 bytes). Only 56,662 can use an earlier
aligned interior. Building the 107,564 different summaries at first use
requires folding **25,411,904 bytes** to avoid reading **11,516,736**.
There is no need to estimate a cache penalty to see the problem.

| Program counters | First 117 | Held 116 | All 233 |
|---|---:|---:|---:|
| Unedited LONG visits | 833,487 | 870,331 | 1,703,818 |
| Length 17–63 | 504,993 | 534,417 | 1,039,410 |
| 64–127 | 126,013 | 141,972 | 267,985 |
| 128–191 | 60,981 | 71,583 | 132,564 |
| 192–255 | 56,803 | 53,994 | 110,797 |
| 256 or more | 84,697 | 68,365 | 153,062 |
| Edited rows excluded (original LONG) | 6,370 (2,202) | 5,095 (2,113) | 11,465 (4,315) |
| Eligible after alignment and seed guard | 172,066 | 164,226 | 336,292 |
| Repeated code and phase | 58,608 | 56,662 | 115,270 |
| Also requiring exact entry state | 15,447 | 15,815 | 31,262 |
| Fold groups inside repeats | 211,178 | 179,949 | 391,127 |
| Aligned hits ignoring the seed | 58,642 | 56,694 | 115,336 |
| Tiles closed on page ends, including final partial tile | 3,161 | 3,130 | 6,291 |

Held-out gaps in output between consecutive unedited LONGs within a
block were empty 261,993 times, 1–15 bytes 245,144 times, 16–63 bytes
314,514 times and longer 48,564 times. This includes any edits between
them. The apparent adjacency did not survive selection. Only 37 pairs
of successive hits in the same tile had touching interiors. 5,392
(including those 37) were separated by less than 128 bytes. The loop
keeps those gaps in the normal vector fold, without scalar finalisations.

On entry the carried run length 0, 1, 2, 3 or 4 occurred 386, 824,012,
42,779, 3,154 and 0 times. Counting the carried letter too gives 147,647
distinct (code, state) pairs summed over blocks. No count byte can be
the first byte of an unedited visit. RLE1 is left to `edited_length`,
so *even when the exit state differs*, equal original codes reaching the
speller identify the same bytes. The probe checks the statement against
every visit. Entries with a consumed count always use their edited
suffix codes and earn no credit.

## Exact operation and limits

Use the successful `try_program` only. The pre-edit dictionary length
separates untouched codes from the appended edits. Record a jump while
copying the chosen word, with position relative to the last CRC cut.
The cut resets after the first completed page reaching 32 KiB. For an
eligible hit copy the head, aligned interior and tail exactly. Within
the tile leave the initial 64 bytes with the incoming register and
the last partial group alone. The four lanes of `src/crc.rs` process
16-byte big-endian pieces. Let X be one lane, Y its next piece, P the
MSB-first IEEE polynomial. One step is congruent to X x^512 XOR Y mod P.
For g complete groups the jump is therefore

    (hi64(X) * (x^(512g+64) mod P)) XOR
    (lo64(X) * (x^(512g) mod P)) XOR summary[g]

where multiplication is carryless and the lane summary folds exactly
those g pieces from zero. This identity follows by composition. Only
congruence is needed because the four lanes are reduced together by
the final table. The phase fixes the skipped prefix and hence g for
a code. Offset zero is excluded, never allowed to put the seed into
a summary. A full tag match is required, with no cross-block reuse.

The diagnostic calls the shipped speller and checks every byte against
a separate dense inverse BWT plus a stateful RLE1 transducer. It checks
the jump fold and shipped CRC against each stored CRC. It never replaces
the production path. All 431 blocks passed, including 233 real Program
captures. Each rejected a wrong destination length too. The lane oracle
also passed 1,024 seeded cases (2–17 groups and every tail length)
against the bytewise CRC. All 256 count bytes and a terminal quartet
were checked at a seam. The non-Open blocks use only the dense reference
and stored CRC in this probe. There is no new malformed-stream path or
performance claim. Any native version would leave every capture refusal,
the 2 n ceiling, destination checks, original retry, block and combined
stream error handling unchanged, and ignore new jumps on capacity
exhaustion. No native error differential was needed to reject the idea.

## Whole call, then costs

[score.py](score.py) reads release 0.5.35 of the shared cost map. For
each split scale the counts by 838,800,784 / split output bytes. This
slightly favours reuse by assigning tiny fallback bytes the same rate.
The planner's default 10t_direct reference is 146.8071 ms, with 0.104066
wall ms per worker CPU ms. A repeat gets **all** 9.43055 ns for LONG,
2.03281 ns for a row and 0.06081 ns per interior byte, while first
touch, construction, admission, RLE1, other copies and delivery stay.
This even gives away the dispatch that found the hit. The combined
projection applies the planner's 0.1641 overlap factor. This is a
conditional screen. Spelling predates the current inline copy in parts
of the profile. The stale ideal-parts matrix provides no speed estimate.

| Free replacement, projected whole-call reduction | First 117 | Held 116 | All |
|---|---:|---:|---:|
| CRC alone | 0.4641% | 0.3989% | 0.4316% |
| CRC and spelling, before overlap | 0.8435% | **0.7688%** | 0.8063% |
| Combined with overlap | 0.7051% | **0.6427%** | 0.6740% |
| Even ignoring seed guard, adjusted | 0.7055% | 0.6431% | 0.6744% |

[Audit](audit.txt) preserved every original count. Held-out lookup needs
183,647 tag probes for 164,226 queries, at most nine. Hits occur in 2,950
of 3,130 tiles. The assumed layout uses 4,096 four-byte tags reset per
block, 4,096 64-byte lane summaries and eight-byte jump records (u32
start, u16 groups, u16 slot). At most 71 records were live in a tile.
A fixed arena for floor(1,800,000 / 128) records would use 391,024 extra
bytes per worker including tags and summaries. A static table for all
group lengths through floor(900,000 / 64) costs 225,008 bytes shared
once, with no runtime generation. Without that table the powers need
explicit construction. No expanded dictionary or retained output copy.

[audit.py](audit.py) prices first-use summary construction as a second
CRC over its input and each hit as one 64-byte fold. The miss path
still pays the ordinary tile fold. At 0.017 ns/B for a hot copy charge
the whole hit word, both edges included. Tags (zero, probe, insert)
cost 3,065,388 logical bytes. Writing each summary once, reading it
and a 16-byte power per hit and writing and reading each jump add
12,323,648 bytes. Use half the copy price per one-way metadata byte.
For illustrative control overhead use one cycle each at 4.881 GHz for
LONG screening, each edit check, key formation, probe, jump and tile.
Each tile retains its original final reduction and remainder (298,882
table bytes), already in the unchanged CRC share. All unselected work
remains in the baseline.

On held-out blocks the gross credit is 1.350 core-ms. Construction
alone costs 1.545. Copies add 0.254, jumps 0.221, metadata 0.131 and
control 0.263, for a modeled **0.606% whole-call loss**. This sensitivity
assumes reused scratch, no allocator latency, hot metadata and power
loads, no extra branch misses and no cold-start faults. The STOP needs
none of those assumptions. An escape would have to share across phases
or change which copy work is eliminated. A faster tag lookup cannot
recover the missing opportunities.

## Reproduction

Run from the repository root with the pinned sources above, Rust 1.99.1,
Python 3.11+ with NumPy, x86-64 with AVX2 and PCLMUL. The script only
instruments a scratch copy, taking the default features from Cargo.toml.
The sweep includes no time measurements. The rerun should reproduce
the augmented table and the scorer checks all original fields.

```sh
set -eu
p=research/composition-probes/long-phase-fold
mkdir -p target
git fetch -q origin refs/heads/bench-data refs/pull/3919/head
git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows/wikidata-20261019 | tar xf - -C target
git show 5d5a747342062a36fe0f22e49852347bd7ac873c:research/permutation-product-probes/diagonal-settlement/extract.py >target/extract.py
python3 target/extract.py target/windows/wikidata-20261019 >target/input
echo "16c9871f7ccb7d59f3dc90e6b0218b1864bf4c949a7eb3196d6b45c0d0cc250d  target/input" | sha256sum -c -
python3 "$p/build.py"
target/long-phase-fold/probe target/input >target/audit.tsv
cmp target/audit.tsv "$p/audit.tsv"
python3 "$p/score.py" >target/ceiling.txt
cmp target/ceiling.txt "$p/ceiling.txt"
python3 "$p/audit.py" >target/audit.txt
cmp target/audit.txt "$p/audit.txt"
```
