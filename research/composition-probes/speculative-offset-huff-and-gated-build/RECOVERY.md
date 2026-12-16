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
