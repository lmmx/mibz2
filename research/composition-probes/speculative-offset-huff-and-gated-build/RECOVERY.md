# Recovery of #3475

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
script. No CI changes, bypasses or blind reruns.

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

From repository root, on an x86-64 BMI2 host with the fixtures below,
run the following to replay the old checks at the recovered head.

```sh
r=research/composition-probes/speculative-offset-huff-and-gated-build
RUSTFLAGS=-Ctarget-feature=+bmi2 cargo build --locked --manifest-path "$r/Cargo.toml" --target-dir target/replay --profile release-fat
for op in verify verify-r2 verify-r3 verify-r4; do
    "target/replay/release-fat/${r##*/}" "$op" target/fixtures
done
```

## Decision before implementing attempt 5

The [development census](overlap/dev.csv) at the section 8 pin covers the
first 215 blocks only. It checks the single-symbol walk against the
compact production scanner down to every symbol, patch and final bit.
That walk supplied the next ordinary symbol and length for free. A real
constructor must recover them.

| Walk | Serial roots | Change from stock |
|---|---:|---:|
| Stock | 5,935,109 | — |
| Add one short ordinary successor | 4,693,676 | −20.92% |
| Greedily add all that fit through bit 15 | 4,265,685 | −28.13% |

The narrow walk earns implementation. It extends 2,638,996 of 4,291,540
joint steps. It also **increases** total root and suffix reads from
5,935,109 to 8,985,216, before 696 table constructions. The trade is
dependent depth for parallel work. Counts include EOB. The last row is a
greedy capacity diagnostic subject to selector budget and the same batch
entry rule, with unlimited symbol delivery. It is not a proved optimum.

Prediction before held data or timing: narrow will remove 18–24% of
serial roots on blocks [215,431). The extra root bandwidth and variable
shift will make the paid scan slower unless the branch and refill savings
cover them. No projected x4 API speedup is booked.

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
