# Recovery of #3475

**Scoped stop for the overlapping suffix.** It removed 20.51% of the
serial root lookups on held Wikidata, but the development scan took
1.140× stock CPU. A complete contiguous x4 result was byte-exact, with
inconclusive API wall at 0.940 [0.830, 1.216]. The one-store alternative
missed the depth screen. No target-machine or adoption request.

The original results remain at `8a1da853a4bd057fa55f8cad2f37080796a9653b`
with the historical 0.5.28 base. Use that tree for the historical machine
code. This recovery updates the branch to 0.5.31 and adds the separate
question in [section 8](PROTOCOL.md).

The original head `3ad476d6154e599949e57eb6d2db51d6202daafa` failed
[ab-recipe-validation](https://github.com/lmmx/mibz2/actions/runs/49572723885/job/152642345979)
in the project step “Validate the workstation recipe plans”. Python
returned exit 2 for missing `bench/ab_recipe_ci.py`. The workflow checks
the exact PR head. That script arrived after this branch forked, and the
branch did not delete it. Merging current master supplies the missing
script. The decisive line was
`python3: can't open file '/home/runner/work/mibz2/mibz2/bench/ab_recipe_ci.py': [Errno 2] No such file or directory`.
Class A applies because the failed step ran a project command.
At that head, Python 3.10–3.15, get-python-versions, typing, fuzz-smoke,
moonshot, rust, submit, Windows x64, macOS x86_64 and aarch64,
Linux x86_64 and aarch64, sdist, changelog-policy, pre-commit (all
files), no-ai-attribution, check, scope and check-commit passed.
Release, Publish crate and mirror were skipped. The failed check passed
on recovered head `69f1d190ec60d0c598c2864d8bddcf82bf0cb860`.
No CI changes, bypasses or blind reruns.

## Historical replay boundary

The original probe contained feature-specific unchecked calls and a
clock FFI. Its safety wording in the original report should be read
narrowly. The recovery uses ordinary safe Rust leaves, the safe Linux
`rustix` clock and a scalar semantic equivalent of bit deposit for the
retired PDEP experiment. The AVX finder is the same existing #3196 module
via a path reference, including its own runtime dispatch. The old copy's
SHA-256 was `26ed6c29efb67ed6d9399e735b1735352b2250f67ec13cc6dda343eb0201e962`.
The finder and the shipped library retain their existing internal unsafe
code. No new unsafe code is needed. This replay checks semantics only.
The archived PDEP prices and generated code describe the historical pin.

From the repository root on an x86-64 BMI2 host, first make the
[fixtures](overlap/README.md). Run the following to replay the old
checks at the recovered head.

```sh
r=research/composition-probes/speculative-offset-huff-and-gated-build
RUSTFLAGS=-Ctarget-feature=+bmi2 cargo build --locked --manifest-path "$r/Cargo.toml" --target-dir target/replay --profile release-fat
for op in verify verify-r2 verify-r3 verify-r4; do
    "target/replay/release-fat/${r##*/}" "$op" target/fixtures
done
```

## Decision before implementing attempt 5

The rule for the [development census](overlap/dev.csv) was frozen at
`69f1d190ec60d0c598c2864d8bddcf82bf0cb860`. The census, recorded
before the constructor at `78cb58f7adb07d8acbf865d2920b8cd14e699728`,
covers the first 215 blocks only. It checks the single-symbol walk against the
compact production scanner down to every symbol, patch and final bit.
That walk supplied the next ordinary symbol and length for free. A real
constructor must recover them.

| Walk | Serial roots | Change from stock |
|---|---:|---:|
| Stock | 5,935,109 | — |
| Add one short ordinary successor | 4,693,676 | −20.92% |
| Greedily add all that fit through bit 15 | 4,265,685 | −28.13% |

The narrow walk earned implementation. It extends 2,638,996 of 4,291,540
joint steps. Counting one suffix read per probe gives 8,985,216 reads
against 5,935,109 stock before 696 extra table constructions. The
compiler subsequently suppressed 72,410 of those suffix loads on
special cases. This trades serial depth for more parallel work. Counts include EOB. The last row is a
greedy capacity diagnostic subject to selector budget and the same batch
entry rule, with unlimited symbol delivery. It is not a proved optimum.

Before timing or inspecting held data, the prediction was a reduction
of 18–24% in serial roots on blocks [215,431). The extra root bandwidth and variable shift were expected to slow
the paid scan unless branch and refill savings covered them. No projected x4 API speedup is booked.

## Replay and representation

The [historical replay](overlap/results/replay.txt) passed all four
suites at the recovered source. The R4 status line still names three
arms, though its two single-lane passes (D7 and D11g) and two two-lane
passes account for the 1,960 block-arm checks. The separate full-output
R4 checks cover D7 and D10. These are semantic checks only.

The [new replay](overlap/README.md) builds a copy of the actual scanner,
then compiles 256 right-hand words from the ordinary roots and recodes
their fast left neighbours. Given root length d, let the right byte be x
at offset 7. For d in 7 through 10, field d−7 uses the low 15−d bits of
x. Pad on the right, look up the first ordinary symbol, and accept it
only if its length fits **before** padding and its rank is below 16.
All completions then have that first symbol. The field holds the new
absolute advance, an extra count bit and its rank. Otherwise it holds d.
Four 11-bit fields occupy bits 0–43.

The remaining twenty bits pack identities for every earlier boundary.
Place 4 at bit 44, 6 at 52 and 5 at 60. Shifting by 44, 45 or 46
extracts 4, 2 or 1. Shifting by 52 or 53 extracts 6 or 3. Shifting by
60 extracts 5 with zero fill. All six have an unset extra count bit.
The discarded rank field can contain anything. Low six bits of the
fast left word encode the shift selector. Those selectors are disjoint
from ordinary depths 1–10 so a single table reverses them in the tail.
Special roots never change. A fresh refill admits 56 live bits, enough
for three 15-bit joint steps, with at most twelve symbols consumed.
An ordinary slow case uses at most ten bits or replenishes the reader.
No symbol can cross a selector run and EOB always takes the stock path.

The [debug audit](overlap/results/audit.csv) verified all 2,521 active
table instances including 1,024 deliberately irregular books. For each
of the 256 suffix words it checked six identities and 4 + 8 + 16 + 32
possible root completions, 42,594,816 checks in all. The independent
reference was bitwise canonical decoding. It also verified that the
recoding round-trips and that disabling the gate after a build does not
leave it active.

## Exactness, held prediction and physical cost

For attempt 5 the
[byte comparisons](overlap/results/check-join.csv) covered Wikidata x1,
x4, six guards and both synthetic streams with symbol 256. EOB is implicit
in the serialized byte count, so x1 has 24,978,868 bytes plus 431 EOBs.
Every [malformed or mutated public result](overlap/results/errors-join.csv)
matched on all error fields (69/69). These cases include both CRCs, a
failure in a second stream, selector overrun, bad lengths, an
oversubscribed table and truncation. The x4 comparison delivered
838,800,784 identical bytes with SHA-256
`02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`.
Both calls selected the direct path with ten workers and a destination
budget of 962,315,200 bytes. The resulting Vec capacity equalled the
output length. The only store instrumentation records the selected
capacity and worker count on successful direct return. Four guard cases
exercised fallback.

On [held blocks](overlap/results/held.csv) the depth reduction was
20.51%, within the preregistered 18–24%. Stock took 6,078,644 steps,
the join 4,832,214. Of the latter 4,412,411 attempt a joint step, and
4,329,698 were ordinary roots. [Assembly](overlap/results/assembly.txt)
shows the suffix read in a memory-operand `shrx` after the ordinary-root
test. It depends on the reservoir for its address and the first root for
the shift count. There is no branch guessing d. A second store writes
the extra rank or a disposable byte. Both hot paths emit three stack
references per batch and no `vzeroupper` in the compact BMI2 function.

The root-entry bytes **requested by these operations** grow from
6,078,644 × 4 = 24,314,576 to 4,832,214 × 4 + 4,329,698 × 8 =
53,966,440. This is logical access volume, excluding construction,
subtables, tails' length accesses, speculation and cache effects.
Cache misses and DRAM traffic were unmeasured. The six 4 KiB roots plus
six suffixes occupy 36 KiB before subtables, exceeding a 32 KiB L1d if
all are hot. The measured table size grew from 7,112 to 9,160 bytes.
Six per scan scratch cost 12 KiB extra, 120 KiB across ten such scratch
areas. The builder also uses a transient 512-byte action array. Nothing
is memoised across blocks or streams.

The first straight-line loops have 80 instructions per four stock
steps and 95 per three joint steps. Under an instruction-throughput-only
model, joint steps would need to fall by 36.8% just to break even.
Even the greedy all-successors-through-bit-15 diagnostic cut only 27.74%
on held blocks. This estimate applies only to these generated
loops. The physical premise to check is whether a cheaper
one-store representation retains the depth gain.

## Paid 0.5.31 screen

[Raw pairs](overlap/results/paired-join.csv) ·
[scored rows](overlap/results/score-join.csv) ·
[host and pressure](overlap/results/timed-conditions.log) ·
[binary digests](overlap/results/verified-join.json).

| Measurement | Stock median | Join median | Paired join/stock [interval] | Wins |
|---|---:|---:|---:|---:|
| Development scan CPU | 45.42 ms | 68.88 ms | 1.140 [1.017, 2.000] | 1/11 |
| Held scan CPU | 41.18 ms | 53.11 ms | 1.290 [0.886, 2.008] | 2/11 |
| Text scan CPU | 19.38 ms | 22.44 ms | 1.068 [0.916, 1.918] | 3/11 |
| Random scan CPU | 44.42 ms | 44.20 ms | 0.907 [0.625, 1.303] | 7/11 |
| x4 API wall | 10.865 s | 10.155 s | 0.940 [0.830, 1.216] | 4/7 |
| x4 process CPU | 7.904 s | 7.043 s | 0.963 [0.760, 1.144] | 5/7 |

The paired column is the median of within-pair ratios. Each scan row
charges acquisition from the first header through the last selected
block, including construction. No inversion is included in a scan.
The x4 pair times the public ten-thread API to return, including
discovery, allocation, worker execution, CRC, shrink and any fallback.
Both binaries returned the same length, capacity and checksum in
every pair. The stock and join median process high-water marks were
932,952 and 931,760 KiB. The median minor-fault counts were 221,364
and 221,050. There were no major faults. No full allocator trace was
available.

The developmental scan lost. That stops this representation under
section 8. The point estimate for API wall favours the join, but the
interval admits a substantial loss as well. The VM was a shared
Xeon Platinum 8573C, CPUs 0–4 visible under a four-CPU quota, 16 GiB
RAM, unpinned. A shared advisory timing lock serialised participating
experiments. Builds and other workloads continued. One-minute load
was 31.01 at entry and 39.46 at exit. The cgroup was throttled in
2,957 of 3,004 periods. As a sensitivity check only, the median API
ratio was 1.031 when stock ran first and 0.887 in the opposite order.
There are only four and three pairs in those subsets. No physical i9
performance or memory-traffic conclusion follows from these times.

## Rescue and stop

The [predeclared rescue](PROTOCOL.md) changes the representation. Keep
the stock single 32-bit command and add one correction word for the
whole right key. Unused byte positions, the count and length can be
incremented together without carry when the result fits three bytes
and fifteen bits. A single right key can only serve compatible left
words. Its five overlap bits classify the left roots. Choose the most
common (count, depth) pair by occupied root slots within each class and
let the oracle supply admission and correction for free. The
[development oracle](overlap/results/correction.csv) took 5,197,509
steps against 5,935,109 stock, a **12.43%** reduction. Allowing a
different command for every left word would remove 19.86%. The common
command misses the 15% gate even before charging membership, lookup,
arithmetic or construction. The two development and held census outputs
were reproduced byte for byte after adding this diagnostic.

The [D11g control audit](overlap/results/routes.csv) derives dispatch
from the frozen code. The per-group pair, triple and subtable thresholds
were 16, 128 and **8**. The last differs from 4 in the original
registration. All 110 groups with 4–7 selectors were in the 198 tiny
blocks, which together cover 8,295 symbols including EOB. No result
for the threshold 4 variant is inferred. D11g selects stock multi-symbol
execution for all 233 large blocks, 99.967% of symbols, with triples
enabled for 1,273 of their 1,398 groups. Its uniform-block win therefore
does not substitute for the actual 0.5.31 direct control. No new timing
of D11g is claimed.

**Disposition.** Keep stock for this purpose. The portable result is the
six overlapping identities and the exact differential test. A successor
would need a way to obtain the corrected width and bytes for several
(count, depth) classes with one ordinary store at close to stock issue
cost, or independent evidence of comparable work removal. Neither
attempt tested here earns a production port or a workstation run. The
historical uniform-input result remains separate.

**Budget record.** The paid source and decision were frozen at
`89b19600819a05458f0ec7762c128a410e3d5f1f`. [Local accounting](overlap/results/compute.csv)
charges 600.672 CPU seconds for checks, fixtures, builds, replay,
comparisons and both censuses, including a 25 s allowance for the initial
check. Allow another 25 s for manual smoke commands and disassembly.
Even charging the entire previous 71m31s elapsed interval as active
compute gives under 82 minutes combined. Wall waiting for CPUs on the
shared host is distinct. No workstation seconds or queue entries.
